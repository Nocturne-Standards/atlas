// SPDX-License-Identifier: Apache-2.0
pragma solidity 0.8.28;

import {AccountLib} from "./AccountLib.sol";
import {IEvmAtlas} from "./IEvmAtlas.sol";
import {LocatorLib} from "./LocatorLib.sol";

/// Delaying guardian in front of EvmAtlas. Service repoints, removals and
/// directory guardian changes wait here, then wait again inside the directory
/// (guardian changes only). This contract does not answer resolve.
///
/// A queued entry lives in the window `[executeAt, expiresAt]`, with
/// `expiresAt = executeAt + expiryBlocks`. It also dies with the guardian
/// epoch it was queued in: the epoch counts how often this warden has taken the
/// directory's guardian slot, so entries queued before a handover do not
/// revive when the warden is named guardian again.
contract EvmWarden {
    /// Warden admin change. Not the directory's pending changeKind.
    /// 1 is a new delay. 2 is a new scheduler. 3 is the directory's next guardian.
    uint8 public constant ADMIN_DELAY = 1;
    uint8 public constant ADMIN_SCHEDULER = 2;
    uint8 public constant ADMIN_ATLAS_GUARDIAN = 3;
    /// EvmAtlas.CHANGE_TIMELOCK: the directory's pending change is a timelock.
    uint8 internal constant CHANGE_DIRECTORY_TIMELOCK = 2;
    /// EvmAtlas.CHANGE_GUARDIAN.
    uint8 internal constant CHANGE_DIRECTORY_GUARDIAN = 1;

    /// 90 days of ~2-second DuskEVM blocks. Same cap as EvmAtlas.
    uint64 public constant MAX_TIMELOCK_BLOCKS = 3_888_000;

    error WrongChain(uint256 expected, uint256 actual);
    error ZeroAddress();
    error NotContract(address atlas);
    error NotScheduler(address caller);
    error NotDirectoryGuardian(address guardian);
    error DirectoryChangePending();
    error GuardianChangeQueued();
    error Unchanged();
    error PendingExists();
    error NoPending();
    error NotASchedulerChange();
    error NotIncomingScheduler(address caller);
    error NotAccepted();
    error TooEarly(uint64 executeAt, uint256 blockNumber);
    /// The entry's window closed at `expiresAt`.
    error Expired(uint64 expiresAt, uint256 blockNumber);
    /// The entry was queued in an earlier guardian epoch.
    error StaleEpoch(uint64 entryEpoch, uint64 currentEpoch);
    error BadExpiry(uint64 blocks, uint64 max);
    error TimelockOverflow();
    error TimelockTooLong(uint64 blocks, uint64 max);
    error TimelockBelowDelay(uint64 blocks, uint64 delay);
    error DelayAboveTimelock(uint64 blocks, uint64 timelock);

    event SchedulerSet(address scheduler);
    /// The incoming scheduler of the pending scheduler change called
    /// `acceptScheduler`. `SchedulerSet` follows when the change applies.
    event SchedulerAccepted(address scheduler);
    event DelaySet(uint64 blocks);
    event ServiceScheduled(bytes32 name, uint8 kind, bytes32 data, uint64 executeAt);
    event ServiceExecuted(bytes32 name, uint8 kind, bytes32 data);
    event ServiceCancelled(bytes32 name, uint8 kind, bytes32 data, uint64 executeAt);
    event AdminScheduled(uint8 changeKind, address nextScheduler, uint64 newDelay, uint64 executeAt);
    /// The queued directory guardian change reached the directory, which now
    /// waits its own timelock before `GuardianSet`.
    event AtlasGuardianForwarded(address nextGuardian);
    /// The warden called the directory's `acceptGuardian`. `epoch` is the new
    /// guardian epoch; entries queued under an earlier one can no longer execute.
    event AtlasGuardianAccepted(uint64 epoch);
    event AdminCancelled(uint8 changeKind, address nextScheduler, uint64 newDelay, uint64 executeAt);

    struct PendingService {
        bool exists;
        uint8 kind;
        bytes32 data;
        uint64 executeAt;
        uint64 expiresAt;
        uint64 epoch;
    }

    /// `nextScheduler` holds the next scheduler, or the directory's next
    /// guardian when `changeKind` is `ADMIN_ATLAS_GUARDIAN`.
    struct PendingAdmin {
        uint8 changeKind;
        address nextScheduler;
        uint64 newDelay;
        uint64 executeAt;
        uint64 expiresAt;
        uint64 epoch;
    }

    uint256 public immutable chainId;
    address public immutable atlas;
    /// How long a queued entry stays executable after `executeAt`. Fixed at
    /// construction: a longer window is a redeploy, not a scheduler call.
    uint64 public immutable expiryBlocks;

    address public scheduler;
    uint64 public delayBlocks;
    /// Counts how often the warden has taken the directory guardian slot
    /// through `acceptAtlasGuardian`.
    uint64 public guardianEpoch;

    mapping(bytes32 => PendingService) private _pendingServices;
    PendingAdmin private _pendingAdmin;
    /// The incoming scheduler of the pending scheduler change has accepted it.
    bool public pendingAdminAccepted;

    constructor(
        uint256 expectedChainId,
        address atlas_,
        address scheduler_,
        uint64 delayBlocks_,
        uint64 expiryBlocks_
    ) {
        if (block.chainid != expectedChainId) revert WrongChain(expectedChainId, block.chainid);
        if (atlas_.code.length == 0) revert NotContract(atlas_);
        uint256 atlasChain = IEvmAtlas(atlas_).chainId();
        if (atlasChain != block.chainid) revert WrongChain(block.chainid, atlasChain);
        if (scheduler_ == address(0)) revert ZeroAddress();
        _checkAccount(scheduler_, atlas_);
        if (delayBlocks_ > MAX_TIMELOCK_BLOCKS) revert TimelockTooLong(delayBlocks_, MAX_TIMELOCK_BLOCKS);
        if (expiryBlocks_ == 0 || expiryBlocks_ > MAX_TIMELOCK_BLOCKS) {
            revert BadExpiry(expiryBlocks_, MAX_TIMELOCK_BLOCKS);
        }
        chainId = expectedChainId;
        atlas = atlas_;
        expiryBlocks = expiryBlocks_;
        scheduler = scheduler_;
        delayBlocks = delayBlocks_;
        emit SchedulerSet(scheduler_);
        emit DelaySet(delayBlocks_);
    }

    function pendingService(bytes32 name)
        external
        view
        returns (bool exists, uint8 kind, bytes32 data, uint64 executeAt, uint64 expiresAt)
    {
        PendingService memory p = _pendingServices[name];
        return (p.exists, p.kind, p.data, p.executeAt, p.expiresAt);
    }

    /// The guardian epoch the entry was queued in. The entry can execute only
    /// while it equals `guardianEpoch`.
    function pendingServiceEpoch(bytes32 name) external view returns (uint64) {
        return _pendingServices[name].epoch;
    }

    /// Same for the admin entry. Only a directory guardian forward goes stale.
    function pendingAdminEpoch() external view returns (uint64) {
        return _pendingAdmin.epoch;
    }

    function pendingAdmin()
        external
        view
        returns (uint8 changeKind, address nextScheduler, uint64 newDelay, uint64 executeAt, uint64 expiresAt)
    {
        PendingAdmin memory p = _pendingAdmin;
        return (p.changeKind, p.nextScheduler, p.newDelay, p.executeAt, p.expiresAt);
    }

    /// Queue a repoint, or a removal when `kind` and `data` are both zero (the
    /// directory's removal locator; the name must be set). A live entry for the
    /// name blocks a second one. An entry that has expired, or was queued in an
    /// earlier guardian epoch, can never execute and is replaced: its
    /// `ServiceCancelled` is emitted first.
    function scheduleService(bytes32 name, uint8 kind, bytes32 data) external {
        _onlyScheduler();
        // After a handover the directory refuses this warden, so an entry could
        // never execute. Do not queue one, or emit ServiceScheduled for it.
        address current = IEvmAtlas(atlas).guardian();
        if (current != address(this)) revert NotDirectoryGuardian(current);
        LocatorLib.check(name, kind, data);
        (uint8 currentKind, bytes32 currentData) = IEvmAtlas(atlas).resolve(name);
        if (currentKind == kind && currentData == data) revert Unchanged();
        PendingService memory old = _pendingServices[name];
        if (old.exists) {
            if (!_serviceDead(old)) revert PendingExists();
            emit ServiceCancelled(name, old.kind, old.data, old.executeAt);
        }
        uint64 executeAt = _executeAt(delayBlocks);
        _pendingServices[name] = PendingService({
            exists: true,
            kind: kind,
            data: data,
            executeAt: executeAt,
            expiresAt: _expiresAt(executeAt),
            epoch: guardianEpoch
        });
        emit ServiceScheduled(name, kind, data, executeAt);
        if (delayBlocks == 0) executeService(name);
    }

    /// Anyone may call, from `executeAt` to `expiresAt`. Clears the entry before the directory write, so a
    /// reentering directory sees no pending repoint. A reverting directory
    /// rolls the clear back with the transaction.
    function executeService(bytes32 name) public {
        PendingService memory p = _pendingServices[name];
        if (!p.exists) revert NoPending();
        if (p.epoch != guardianEpoch) revert StaleEpoch(p.epoch, guardianEpoch);
        if (block.number < p.executeAt) revert TooEarly(p.executeAt, block.number);
        if (block.number > p.expiresAt) revert Expired(p.expiresAt, block.number);
        delete _pendingServices[name];
        emit ServiceExecuted(name, p.kind, p.data);
        IEvmAtlas(atlas).setService(name, p.kind, p.data);
    }

    function cancelService(bytes32 name) external {
        _onlyScheduler();
        PendingService memory p = _pendingServices[name];
        if (!p.exists) revert NoPending();
        delete _pendingServices[name];
        emit ServiceCancelled(name, p.kind, p.data, p.executeAt);
    }

    /// While this warden is the directory's guardian, or is about to be (the
    /// directory has a guardian change pending that names it), the new delay
    /// may not exceed the directory timelock (nor a timelock change the
    /// directory has pending): `T >= D` holds from both sides. Raise the
    /// timelock first. `acceptAtlasGuardian` rechecks the pair on a return.
    function setDelay(uint64 blocks) external {
        _onlyScheduler();
        if (blocks > MAX_TIMELOCK_BLOCKS) revert TimelockTooLong(blocks, MAX_TIMELOCK_BLOCKS);
        if (blocks == delayBlocks) revert Unchanged();
        if (_guardianOrIncoming()) {
            uint64 timelock = _directoryTimelockFloor();
            if (blocks > timelock) revert DelayAboveTimelock(blocks, timelock);
        }
        _scheduleAdmin(ADMIN_DELAY, address(0), blocks);
    }

    function setScheduler(address next) external {
        _onlyScheduler();
        if (next == address(0)) revert ZeroAddress();
        _checkAccount(next, atlas);
        if (next == scheduler) revert Unchanged();
        _scheduleAdmin(ADMIN_SCHEDULER, next, 0);
    }

    /// Called by the incoming scheduler of a pending scheduler change. It proves
    /// the new address can act before it takes the role; a mistyped address
    /// cannot accept and is never applied. The current scheduler cancels the
    /// stuck change. If the delay has already passed the change applies in this
    /// call.
    function acceptScheduler() external {
        PendingAdmin memory p = _pendingAdmin;
        if (p.changeKind == 0) revert NoPending();
        if (p.changeKind != ADMIN_SCHEDULER) revert NotASchedulerChange();
        if (msg.sender != p.nextScheduler) revert NotIncomingScheduler(msg.sender);
        pendingAdminAccepted = true;
        emit SchedulerAccepted(msg.sender);
        if (block.number >= p.executeAt) executeAdmin();
    }

    /// Called by the scheduler when this warden is the incoming guardian of a
    /// directory guardian change: the warden calls the directory's
    /// `acceptGuardian`, so the directory sees the call from this contract.
    ///
    /// Two things happen here that `setDelay` cannot do while the warden is not
    /// the guardian. The `T >= D` floor is rechecked, against the directory
    /// timelock in force or pending and the warden delay in force or queued, and
    /// `DelayAboveTimelock` reverts when the return would break it. And the
    /// guardian epoch advances, so entries queued before the warden last lost
    /// the slot stay dead (`StaleEpoch`) instead of becoming executable again.
    function acceptAtlasGuardian() external {
        _onlyScheduler();
        uint64 timelock = _directoryTimelockFloor();
        uint64 delay = _delayCeiling();
        if (delay > timelock) revert DelayAboveTimelock(delay, timelock);
        uint64 epoch = guardianEpoch + 1;
        guardianEpoch = epoch;
        emit AtlasGuardianAccepted(epoch);
        IEvmAtlas(atlas).acceptGuardian();
    }

    /// Anyone may call, from `executeAt` to `expiresAt`.
    function executeAdmin() public {
        PendingAdmin memory p = _pendingAdmin;
        if (p.changeKind == 0) revert NoPending();
        // Only a directory forward depends on the guardian slot. Delay and
        // scheduler changes are the warden's own and do not go stale.
        if (p.changeKind == ADMIN_ATLAS_GUARDIAN && p.epoch != guardianEpoch) {
            revert StaleEpoch(p.epoch, guardianEpoch);
        }
        if (block.number < p.executeAt) revert TooEarly(p.executeAt, block.number);
        if (block.number > p.expiresAt) revert Expired(p.expiresAt, block.number);
        if (p.changeKind == ADMIN_SCHEDULER && !pendingAdminAccepted) revert NotAccepted();
        delete _pendingAdmin;
        pendingAdminAccepted = false;
        if (p.changeKind == ADMIN_DELAY) {
            delayBlocks = p.newDelay;
            emit DelaySet(p.newDelay);
        } else if (p.changeKind == ADMIN_SCHEDULER) {
            scheduler = p.nextScheduler;
            emit SchedulerSet(p.nextScheduler);
        } else if (p.changeKind == ADMIN_ATLAS_GUARDIAN) {
            emit AtlasGuardianForwarded(p.nextScheduler);
            IEvmAtlas(atlas).setGuardian(p.nextScheduler);
        }
    }

    function cancelAdmin() external {
        _onlyScheduler();
        PendingAdmin memory p = _pendingAdmin;
        if (p.changeKind == 0) revert NoPending();
        delete _pendingAdmin;
        pendingAdminAccepted = false;
        emit AdminCancelled(p.changeKind, p.nextScheduler, p.newDelay, p.executeAt);
    }

    /// Queue a directory guardian change for `delayBlocks`. `executeAdmin`
    /// then calls the directory, which waits its own timelock on top.
    ///
    /// The forward in `executeAdmin` reverts, and so leaves the single admin
    /// slot occupied, if the warden is not the directory's guardian or the
    /// directory already holds a pending change. Both are checked here, and
    /// `setTimelock` cannot open a directory change while this one is queued,
    /// so the forward has no other way to fail.
    function setGuardian(address next) external {
        _onlyScheduler();
        if (next == address(0)) revert ZeroAddress();
        // The directory refuses its own address and the reserved range, so the
        // forward would fail on them. Refuse here instead.
        AccountLib.check(next, atlas);
        address current = IEvmAtlas(atlas).guardian();
        if (current != address(this)) revert NotDirectoryGuardian(current);
        if (next == current) revert Unchanged();
        (uint8 directoryKind,,,) = IEvmAtlas(atlas).pending();
        if (directoryKind != 0) revert DirectoryChangePending();
        _scheduleAdmin(ADMIN_ATLAS_GUARDIAN, next, 0);
    }

    /// The directory timelock may not drop below the warden delay, nor below
    /// a delay change queued here: `T >= D` holds from both sides.
    function setTimelock(uint64 blocks) external {
        _onlyScheduler();
        PendingAdmin memory p = _liveAdmin();
        if (p.changeKind == ADMIN_ATLAS_GUARDIAN) revert GuardianChangeQueued();
        uint64 delay = _delayCeiling();
        if (blocks < delay) revert TimelockBelowDelay(blocks, delay);
        IEvmAtlas(atlas).setTimelock(blocks);
    }

    function cancelAtlasPending() external {
        _onlyScheduler();
        IEvmAtlas(atlas).cancelPending();
    }

    /// The lowest directory timelock in force now or after its pending
    /// timelock change applies.
    function _directoryTimelockFloor() internal view returns (uint64 timelock) {
        timelock = IEvmAtlas(atlas).timelockBlocks();
        (uint8 kind,, uint64 newBlocks,) = IEvmAtlas(atlas).pending();
        if (kind == CHANGE_DIRECTORY_TIMELOCK && newBlocks < timelock) timelock = newBlocks;
    }

    /// The highest warden delay in force now or after a queued raise applies.
    /// An expired entry never applies and does not count.
    function _delayCeiling() internal view returns (uint64 delay) {
        delay = delayBlocks;
        PendingAdmin memory p = _liveAdmin();
        if (p.changeKind == ADMIN_DELAY && p.newDelay > delay) delay = p.newDelay;
    }

    /// The admin entry, or an empty one when it can never execute.
    function _liveAdmin() internal view returns (PendingAdmin memory p) {
        p = _pendingAdmin;
        if (p.changeKind != 0 && _adminDead(p)) delete p;
    }

    /// Expired, or a directory forward queued in an earlier guardian epoch.
    function _adminDead(PendingAdmin memory p) internal view returns (bool) {
        return block.number > p.expiresAt || (p.changeKind == ADMIN_ATLAS_GUARDIAN && p.epoch != guardianEpoch);
    }

    function _guardianOrIncoming() internal view returns (bool) {
        if (IEvmAtlas(atlas).guardian() == address(this)) return true;
        (uint8 kind, address next,,) = IEvmAtlas(atlas).pending();
        return kind == CHANGE_DIRECTORY_GUARDIAN && next == address(this);
    }

    /// An entry that can never execute: its window closed, or the guardian
    /// epoch moved on.
    function _serviceDead(PendingService memory p) internal view returns (bool) {
        return block.number > p.expiresAt || p.epoch != guardianEpoch;
    }

    /// A scheduler or guardian must be able to sign: not zero, not a precompile,
    /// not this warden, not the directory (which never calls the warden).
    function _checkAccount(address account, address atlas_) internal view {
        AccountLib.check(account, address(this));
        AccountLib.check(account, atlas_);
    }

    function _onlyScheduler() internal view {
        if (msg.sender != scheduler) revert NotScheduler(msg.sender);
    }

    function _scheduleAdmin(uint8 changeKind, address nextScheduler, uint64 newDelay) internal {
        PendingAdmin memory old = _pendingAdmin;
        if (old.changeKind != 0) {
            // An entry that can never execute must not hold the slot.
            if (!_adminDead(old)) revert PendingExists();
            emit AdminCancelled(old.changeKind, old.nextScheduler, old.newDelay, old.executeAt);
        }
        uint64 executeAt = _executeAt(delayBlocks);
        _pendingAdmin = PendingAdmin({
            changeKind: changeKind,
            nextScheduler: nextScheduler,
            newDelay: newDelay,
            executeAt: executeAt,
            expiresAt: _expiresAt(executeAt),
            epoch: guardianEpoch
        });
        pendingAdminAccepted = false;
        emit AdminScheduled(changeKind, nextScheduler, newDelay, executeAt);
        // Delay zero applies a delay change and the directory forward at once.
        // A scheduler change still waits for the incoming scheduler to accept.
        if (delayBlocks == 0 && changeKind != ADMIN_SCHEDULER) executeAdmin();
    }

    function _expiresAt(uint64 executeAt) internal view returns (uint64) {
        uint256 at = uint256(executeAt) + uint256(expiryBlocks);
        if (at > type(uint64).max) revert TimelockOverflow();
        return uint64(at);
    }

    function _executeAt(uint64 delay) internal view returns (uint64) {
        uint256 at = block.number + uint256(delay);
        if (at > type(uint64).max) revert TimelockOverflow();
        return uint64(at);
    }
}

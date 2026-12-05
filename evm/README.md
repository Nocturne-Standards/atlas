# EvmAtlas

Per-chain directory for DuskEVM. One deployment per chain id. The default chain id is
745 (DuskEVM). The warden is the directory's guardian. Not audited yet.

Piecrust books call native `resolve`. This contract is not a mirror of the
native map. It stores locators.

**Versions.** The source in this tree is EvmAtlas and EvmWarden 1.0.0. All versions
are in [`docs/versioning.md`](../docs/versioning.md); how to deploy is in
[`docs/deploy.md`](../docs/deploy.md).

## Locator

| Kind | Value | `data` |
|---|---|---|
| `KIND_EVM_ADDRESS` | 1 | address in the low 20 bytes, high 12 bytes zero, not `address(0)` |
| `KIND_NATIVE_ID` | 2 | full 32-byte Piecrust id, not zero |
| none | 0 | `data` zero: the removal locator, see below |

`resolve` returns the stored pair. A missing name returns kind 0 and data 0.
`resolveAddress` and `resolveNativeId` revert `NotFound` or `KindMismatch`.
`unaliasedSender` loads a native id and returns the last 20 bytes of
`keccak256` of the raw 32-byte id. That is the unaliased cross-domain sender,
and it is the mapping Dusk's SDK uses (`duskContractIdToEvmAddress` in
`dusk-network/duskevm-sdk`). Compare it with `xDomainMessageSender()` on a
cross-domain message; `msg.sender` there is the `L2CrossDomainMessenger`.
The view recomputes it. The directory does not store a second address.

A name is a `bytes32`: 1 to 32 bytes of `[a-z0-9._:-]` (no upper case, no
space, nothing outside ASCII), left-aligned and zero-padded. Empty is
`EmptyName`; any other byte, or a non-zero byte after the first zero byte, is
`BadName`. `deploy.sh` enforces the same set. There is no `keccak`. The prefix
(`evm.example.`, `evm.duskevm.`, `native.`) is a convention. The kind field is the
check. A repoint may change kind.

`setService(name, 0, 0)` removes a name. Kind 0 is the value `resolve` returns
for a name that is not set, so `{0, 0}` is the removal locator: `resolve`
returns it afterwards, `ServiceSet` is emitted with it, and removing a name
that is not set reverts `NotFound`. Kind 0 with non-zero data is `BadKind`.

## Authority

The guardian is one `address`. `msg.sender == guardian` is the check. The
contract never calls its guardian.

| Method | Authority | Timing |
|---|---|---|
| `initGuardian` | deploy owner (`immutable` deployer). Rejects `address(0)`, a precompile, the directory and an OP predeploy address. Sets the timelock and schedules the first guardian; it does not set the guardian | until a guardian accepts. A second call replaces the unaccepted guardian (`PendingCancelled` first) |
| `setService` | guardian, checked before the locator. Reverts `Unchanged` when kind and data already match; `{0, 0}` removes the name | immediate |
| `setGuardian`, `setTimelock` | guardian. `setGuardian` rejects `address(0)`, a precompile address, an OP predeploy address (`0x4200...0000` to `0x4200...07ff`, `PredeployAddress`) and the directory itself | one shared slot |
| `acceptGuardian` | the incoming guardian of the pending guardian change (`GuardianAccepted`). A second call for the same change reverts `AlreadyAccepted` | applies the change if `executeAt` has passed |
| `cancelPending` | guardian | immediate |
| `executePending` | anyone | after `executeAt` |

`initGuardian` schedules the first guardian with `executeAt = block.number`, so
it takes the slot when it calls `acceptGuardian`. Until then there is no
guardian and every guardian-only call reverts `NotGuardian`.
`executeAt = block.number + timelockBlocks` for later changes. `executePending` clears the slot
before it applies. Delay 0 emits `PendingScheduled` and applies a delay change
in the same transaction. A guardian change never applies at once: the incoming
guardian must `acceptGuardian` first (`executePending` reverts `NotAccepted`), so
a mistyped address can never take the slot and the current guardian cancels a
change that is never accepted. Raising and lowering the delay both wait out the current value.

`MAX_TIMELOCK_BLOCKS` is 3,888,000 (90 days at about 2 seconds per block).
`initGuardian` and `setTimelock` revert `TimelockTooLong` above it.

The constructor stores `chainId` and reverts `WrongChain` when
`block.chainid` does not match. A bytecode replay on another chain fails
closed.

## EvmWarden

Delaying guardian. Deploy the directory first, then the warden, then
`initGuardian(warden, timelock)`, then the scheduler calls
`acceptAtlasGuardian()` on the warden. The constructor takes
`(expectedChainId, atlas, scheduler, delayBlocks, expiryBlocks)`. `chainId`,
`atlas` and `expiryBlocks` are immutable. It reverts on the wrong chain, an
account with no code, a directory whose `chainId()` is not this chain, a zero
scheduler, a delay above the cap, or an expiry of 0 or above the cap
(`BadExpiry`). The scheduler and any guardian also refuse the OP predeploy
range.

Every queued entry has a window `[executeAt, executeAt + expiryBlocks]`:
`executeService` and `executeAdmin` revert `Expired` after it. An expired entry
does not block its name or the admin slot: scheduling over it is allowed (the
cancel event for the old entry comes first) and the scheduler can still cancel
it. `pendingService` and `pendingAdmin` return `expiresAt`. `deploy.sh` takes
the value as `ATLAS_WARDEN_EXPIRY`; the default is 1,296,000 blocks, 30 days at
DuskEVM's 2-second blocks.

`guardianEpoch` counts the times the warden took the directory's guardian slot
(`acceptAtlasGuardian`, event `AtlasGuardianAccepted`). Entries remember the
epoch they were queued in. After a handover and a return they revert
`StaleEpoch` instead of becoming executable again with no reaction window; the
scheduler cancels them or schedules over them.

`scheduleService(name, 0, 0)` queues a removal of a name that is set, with the
same delay, epoch and expiry rules.

| Call | Wait |
|---|---|
| `scheduleService` | `delayBlocks`, then the directory `setService` |
| `setDelay` | `delayBlocks`. While the warden is the directory guardian, or the directory has a guardian change pending that names it, reverts `DelayAboveTimelock` above the directory timelock (or a lower pending one) |
| `setScheduler` | `delayBlocks`, then the incoming scheduler must `acceptScheduler` (`SchedulerAccepted`); `executeAdmin` reverts `NotAccepted` until it has, even at delay 0 |
| `acceptAtlasGuardian` | scheduler only; the warden calls the directory's `acceptGuardian` when it is the incoming guardian of a directory change. Rechecks `T >= D` (`DelayAboveTimelock`, counting a pending directory timelock and a queued delay raise) and advances `guardianEpoch` |
| `setGuardian` | `delayBlocks` here, then the directory timelock. Reverts `NotDirectoryGuardian` if the warden is not the directory guardian, `DirectoryChangePending` if the directory has a pending change |
| `setTimelock`, `cancelAtlasPending` | forwarded immediately. `setTimelock` reverts `GuardianChangeQueued` while a directory guardian change is queued, and `TimelockBelowDelay` below the warden delay (or a queued delay raise) |
| `cancelService`, `cancelAdmin` | immediate, scheduler only |
| `executeService`, `executeAdmin` | anyone, from `executeAt` to `expiresAt`. `StaleEpoch` for an entry from a previous guardian epoch |

A repoint waits at least the warden delay. A guardian change waits the warden
delay plus the directory timelock. The warden keeps the directory timelock at
or above its own delay (`T >= D`); to raise both, raise the timelock first.
`deploy.sh` checks the pair at deploy time. Admin kind 3 is `ADMIN_ATLAS_GUARDIAN`; `executeAdmin` emits
`AtlasGuardianForwarded` before it calls the directory `setGuardian`.

For example, 150 blocks for both the warden delay and the directory
timelock is about 5 minutes on DuskEVM. Each project chooses its own delays.

## Security model

What EvmAtlas and EvmWarden trust and what they leave to the guardian. The
native model, which these contracts follow, is in
[`docs/security-model.md`](../docs/security-model.md).

### Authority and reads

Authority is `msg.sender == guardian` (EvmAtlas) or `msg.sender == scheduler`
(EvmWarden). There is no direct-call test as on native, so an EOA and a
contract both work. Neither contract holds funds, and EvmAtlas never calls its
guardian.

`resolve` returns kind 0 for an unknown name; the typed reads revert
`NotFound`. `setService` checks the guardian first, then name, kind and
locator (bad name, zero locator, dirty address bits and bad kind revert).
`setService` reverts `Unchanged` when the name already stores that kind and
data, and does not emit `ServiceSet`; native `set_service` rejects the same
case. EvmWarden `scheduleService` reverts `Unchanged` before it
queues. `GuardianAccepted` carries `executeAt`, the height native
`guardian_accepted` carries.

EvmAtlas records the `msg.sender` of its constructor as the only account that
can call `initGuardian`. Deployed through a factory or any contract that cannot
make that call, it stays uninitialised for good.

### EvmWarden checks

The constructor checks the chain id, that the directory has code and reports
the same chain, a non-zero scheduler, the delay cap, and an expiry of 1 to the
cap. It does not check that the warden is the directory's guardian, so verify
both directions before trusting a pair: `atlas.guardian() == warden` and
`warden.atlas() == atlas`. `warden.atlas()` alone proves nothing, because the
warden accepts any contract that has code and reports the right chain id.

The warden has one admin slot (delay, scheduler, directory guardian). The
directory forward in `executeAdmin` would revert, and leave that slot occupied,
if the warden were not the directory's guardian or the directory held a pending
change. So `setGuardian` reverts `NotDirectoryGuardian` or
`DirectoryChangePending` up front, and `setTimelock` reverts
`GuardianChangeQueued` while a directory guardian change is queued. Cancelling
the queued entry (`cancelAdmin`) reopens `setTimelock`.

The warden refuses what the directory would refuse (zero, the precompile range
below `0x100`, itself and the directory: `ReservedAddress`), so a queued change
cannot fail when forwarded. It also refuses the OP-stack predeploy range
`0x4200...0000` to `0x4200...07ff` (`PredeployAddress`). That range holds
`L2CrossDomainMessenger` (`0x4200...0007`), through which any L1 sender can
relay a call that arrives with the messenger as `msg.sender`; a guardian or
scheduler there would be controlled by whoever can send that message, not by a
key.

`scheduleService` requires the warden to be the directory's guardian, so no
repoint is queued, or announced, that could never execute after a handover. A
guardian change and a scheduler change both wait for the incoming account to
accept, so a mistyped address can never take the slot.

On a first deployment, `initGuardian` names the warden, the scheduler calls
`acceptAtlasGuardian`, and `deploy.sh` reads the guardian back. See
[`docs/deploy.md`](../docs/deploy.md).

### Stale entries

`guardianEpoch` advances when the scheduler calls `acceptAtlasGuardian`, which
precedes the slot change. No entry can be queued between the two, because
`scheduleService` requires the warden to be the guardian. Entries queued before
a handover are not inert: they sit in the warden, and without the epoch check
they would become executable by anyone the moment the warden was named
guardian again, with no reaction window. `executeService`, and `executeAdmin`
for a directory guardian forward, revert `StaleEpoch` for such an entry. A
stale entry does not hold its name; the scheduler can schedule over it (cancel
event first) or cancel it. Delay and scheduler changes never touch the
directory, so they do not go stale; they expire like the rest.

An expired entry no longer counts toward the `T >= D` checks.

### What holds and what does not

- The fastest a repoint can land is the warden delay `D` in force when it was
  queued. The fastest a guardian change can land is `D` plus the directory
  timelock `T`. A queued entry keeps the `executeAt` it was given; raising the
  delay later does not move it.
- `deploy.sh` checks `T >= D` for the first pair. EvmWarden keeps it afterwards:
  `setTimelock` reverts `TimelockBelowDelay`, and `setDelay` and
  `acceptAtlasGuardian` revert `DelayAboveTimelock`, as the table above says.
  The directory itself does not check it, because it never calls its guardian.
- A compromised scheduler can still lower `D` to `0`, wait out the current `D`,
  and then repoint at once. That is the same power a guardian takeover gives in
  `D + T`. The directory timelock does not stop a compromised scheduler. The
  delay is a reaction window, not a veto.
- `deploy.sh` compares the code at an deployer-supplied `ATLAS_WARDEN` with
  forge's build of EvmWarden before it sends `initGuardian`, besides checking
  its getters. The immutables (`chainId`, `atlas`, `expiryBlocks`) are masked in
  that comparison and checked by getter.
- No event parameter is `indexed`, so logs cannot be filtered by service name.
  `AdminScheduled` reuses `nextScheduler` for the directory's next guardian
  when `changeKind` is 3.
- Blocks are counted, not timed. The 5-minute and 90-day figures assume 2-second
  blocks. A change to the chain's block time changes every delay in wall-clock
  terms; `script/chain-check.sh` measures the block time and fails when it
  differs from the expected 2 seconds by more than 10 percent.
- The contracts build for `paris` and need none of the opcodes added by later
  forks, so they run on any fork. `script/chain-check.sh` reports which opcodes
  the target chain accepts.
- The end-to-end bridge path for `unaliasedSender` was not exercised. For a
  cross-domain message the EVM receiver sees the `L2CrossDomainMessenger` as
  `msg.sender` and reads the Dusk sender from `xDomainMessageSender()`. Direct
  contract-originated deposits instead apply OP address aliasing to
  `tx.origin`, which is a different value.

## Scripts

`script/deploy.sh` deploys the directory, deploys the warden, checks the
warden (code against forge's `EvmWarden` build with the immutable slots
masked, then `atlas()`, `chainId()`, `scheduler()`, `delayBlocks()`,
`expiryBlocks()`), calls `initGuardian`, has the scheduler call
`acceptAtlasGuardian` on the warden and reads the guardian back, writes the cache, then schedules each manifest row that
`resolve` does not already match. A matching row is recorded and is not scheduled again.
A row already pending with the same locator is not scheduled again;
it is executed only after `delayBlocks`. If any row is still waiting,
the script exits 1 and the cache does not list that row.
Re-run with `ATLAS_ADDRESS` set to the directory after the delay. If
`initGuardian` or the acceptance never landed, also set `ATLAS_WARDEN`; the
script checks that warden against this run's values, and its code against the
build, before it sends `initGuardian` (skipped when the directory already has
that warden pending, then only the acceptance is sent). A pending row whose
window has closed is scheduled again.

Required env: `ATLAS_RPC_URL`, `ATLAS_SCHEDULER`, `ATLAS_WARDEN_DELAY`,
`ATLAS_TIMELOCK_BLOCKS` (above 0, at most 3,888,000, not below the warden
delay), `ATLAS_MANIFEST`, and a keystore or account (`PRIVATE_KEY` is ignored).
Optional: `ATLAS_WARDEN_EXPIRY` (1 to 3,888,000, default 1,296,000, immutable on
the warden).
`ATLAS_CHAIN_ID` defaults to 745. The cache defaults to `evm/deployments/cache.json`.
A scheduler that is not the deployer needs `ATLAS_SCHEDULER_UNLOCKED`,
`ATLAS_SCHEDULER_KEYSTORE`, or `ATLAS_SCHEDULER_ACCOUNT`.

`script/drift.sh` (read-only; `ATLAS_RPC_URL`, `ATLAS_EXPORT`) compares the
cache to the directory. With `DUSK_ATLAS_ID` set it also compares kind 2 rows to
native `resolve` (needs `cargo` and `curl`). `script/chain-check.sh` (read-only; `ATLAS_RPC_URL`) checks the RPC chain id, measures
the block time that every delay is counted in, and reports which opcodes the
chain accepts, by simulating contract creations with `eth_call`. Run it against
the target network before deploying. `script/manifest.example.json` uses fake values. Replace them before
broadcast.

Needs Foundry, `jq`, and `python3`. `git submodule update --init` for
`forge-std`.

```bash
make evm-test
make evm-fmt
make evm-script-test # stubbed deploy.sh resume paths and drift.sh checks
```

# Security model

What Atlas trusts, what it checks itself, and what it leaves to the guardian.
Read this before pinning an Atlas id into a consumer contract.

## What Atlas is

A per-project registry: names to `ContractId`s, plus one guardian and the
delay on replacing that guardian. It holds no funds and verifies no
signatures. Consumers bake its id in at build time. The contracts behind the
names stay movable through `set_service`.

## Trust model

| State | Trusted party | Check performed by Atlas |
|---|---|---|
| Uninitialized | Deploy owner | Direct account call and `public_sender == self_owner()`, used **only** by `init_guardian` |
| `Account::External(pk)` | Holder of that BLS key | Direct account call and `public_sender == pk` |
| `Account::Contract(id)` | That contract | `caller == Some(id)`. `public_sender` is ignored |

A direct account call has an empty call stack below Atlas (a bare session
call) or exactly one frame, the genesis transfer contract: every Moonlight
transaction arrives through that contract's `spend_and_execute`. Any other
caller, or a deeper stack, is another contract using the key (see "A key that
signs anything else" below).

Atlas does not call the guardian. A contract guardian is trusted entirely for
whatever policy it implements before it calls in: quorum, allowlists, its own
delay on `set_service`. If that contract is wrong, Atlas follows it.

The deploy owner has exactly one power: calling `init_guardian`, which sets
the delay and schedules the first guardian. That guardian takes the
slot only when it calls `accept_guardian`. Until then the owner may call
`init_guardian` again to replace it, for example after a typo. Once a guardian
has accepted, the owner key has no special standing. The method is not named `init`
because Piecrust reserves that export for the deploy constructor. Deploy with
the owner set to the BLS public key that will call `init_guardian`: Atlas reads
it with `self_owner()`, which panics when the owner bytes are not a valid key,
so an instance deployed with any other owner can never be initialised.

Until a pending guardian change applies, the previous guardian remains the
only writer. The change applies in `execute_pending`, or inside the incoming
guardian's own `accept_guardian` when the delay has already passed. Before
that, the scheduled account cannot `set_service`, cancel, or schedule
something else.

## Authority matrix

| Method | Authority | Timing |
|---|---|---|
| `init_guardian` | Deploy owner, until a guardian has accepted | Immediate. Sets the initial delay and schedules the first guardian, executable at once |
| `set_service` | Guardian | Immediate. The zero id removes the name |
| `set_guardian`, `set_timelock` | Guardian | Timelocked (`schedule`) |
| `accept_guardian` | Incoming guardian of a pending guardian change | Applies the change in that call once the delay has passed |
| `cancel_pending` | Guardian | Immediate |
| `execute_pending` | Anyone | After `execute_at` |
| `resolve`, `guardian`, `timelock_blocks`, `pending`, `pending_accepted` | Anyone | Read |

## Timelock

`set_guardian` and `set_timelock` store one `PendingChange` with
`execute_at = block_height() + timelock_blocks` and emit `pending_scheduled`.

- At most one pending change. A second `schedule` panics until the first is
  cancelled or executed.
- `execute_pending` panics before `execute_at`, then clears `pending` before
  applying. Anyone may call it.
- `cancel_pending` requires the current guardian. It works at any time until
  the change is applied, also after `execute_at`. At `execute_at` a cancel and
  a permissionless `execute_pending` race, and transaction order decides.
- `set_timelock` is itself timelocked. Lowering or raising the delay waits out
  the current delay. The value passed to `init_guardian` is the only immediate
  write.
- With delay `0`, a delay change emits `pending_scheduled` and applies in the
  same call. A guardian change does not: it waits for `accept_guardian`.
- A guardian change applies only when the delay has passed AND the incoming
  guardian has called `accept_guardian`, authenticated like a guardian call.
  `execute_pending` refuses an unaccepted one (`incoming guardian has not
  accepted`). Accepting after the delay applies the change in that call.
  Accepting twice panics (`guardian change already accepted`).
  Cancelling clears the acceptance. `pending_accepted()` is a read-only view.
- Scheduling the current guardian, or the current delay, panics and does not
  take the slot.
- `set_service` does not read or write `pending`.
- `init_guardian` and `set_timelock` reject a delay above 777,600 blocks
  (90 days at 10 seconds per block). The panic is `timelock above maximum`.
  The overflow check on `block_height + delay` stays as a second guard.
- A pending change has no expiry. Anyone may execute it at any height from
  `execute_at` on.
- `set_service` accepts names of 1 to 64 bytes from `[a-z0-9._:-]`.
  No upper case, space or non-ASCII byte, so two names that look
  alike are the same name.
- `set_service` with the all-zero id removes the name, and `resolve` returns
  `None` afterwards. `service_updated` carries the zero id. Removing a name
  that is not set panics (`service not set`). `init_guardian` and `set_guardian` reject
  `Account::Contract` with the zero id, which could never match `caller`.
- `set_service` rejects an id already stored under that name
  (`service unchanged`) and does not emit. A different id under
  the same name still updates and emits `service_updated`.

### One guardian slot

Atlas stores one guardian. That account is either a key or a contract that
calls Atlas itself, or it is a warden. Those two are not stacked.

- Guardian calls Atlas. `set_service` is immediate. There is no warden delay.
- Scheduler calls the warden, the warden waits `delay_blocks`, then the warden
  calls Atlas. In that setup the warden contract is the guardian. The
  scheduler is not a second guardian in front of it.

A repoint through the warden waits `delay_blocks`, then Atlas applies it at
once. A guardian change waits `delay_blocks` in the warden, then the Atlas
timelock, and the incoming guardian must call `accept_guardian`.
`set_timelock` and `cancel_pending` are forwarded in the same transaction.
Atlas then waits its own timelock on a delay change. Cancel is immediate.
Lowering the directory delay grants no `set_service` power.

### Who enforces `T >= D`

The Atlas timelock `T` should be at least the warden delay `D`, so handing
the guardian slot to someone else does not become a shorter wait than a
repoint. Only the warden enforces that. It is the contract that can read
both numbers: its own `delay_blocks`, and Atlas `timelock_blocks`.

Atlas does not enforce it. Atlas never calls its guardian, so it cannot
read a warden delay, and a plain guardian has no delay to compare. A check
inside Atlas would have to call the guardian. The directory does not do that.

`EvmWarden` in this repo refuses a timelock below the warden delay and a
delay raise above the directory timelock. `knot-warden` 1.0.0 does the same. Raise the Atlas timelock first when
both must go up. The first pair is still chosen at `init_guardian`,
`init_warden`, or `deploy.sh`,
because the warden is initialised before Atlas names it. How long the two
numbers are is a product choice, up to the directory cap (777,600 blocks
on native, 3,888,000 on DuskEVM).

### Threat model

A compromised external key, or a compromised guardian contract, can:

- repoint any service immediately (`set_service`);
- schedule a guardian replacement or a delay change, visible as
  `pending_scheduled`, which applies after `timelock_blocks`.

The delay is a reaction window on **who the guardian is**, not a veto. Cancel
needs the same guardian that scheduled. If that guardian is the attacker,
Atlas cannot stop the change. Observers use the window at the layer that
still has a lever: leave the service, pause a vault, rotate a committee
inside the guardian contract.

A guardian contract can add its own delay before it calls `set_service`.
Atlas will not.

A guardian change applies only after the incoming guardian calls
`accept_guardian`. A mistyped key, or a contract id that never calls Atlas,
never accepts, so it never takes the slot, and the current guardian cancels the
change.

Policy: a key guardian (`Account::External`) is for tests and development only. A
product's Atlas names a warden, or another contract that adds its own delay,
as guardian. Atlas keeps no rule for this, to keep its surface minimal; the
warden exists for it, and consumers check it (`docs/consumers.md`, check 3).
The reason is that a leaked guardian key cannot be recovered from:
`set_service` is immediate, and the holder of the leaked key can cancel every
rotation the rightful holder schedules, so the timelock does not help.

Production `init_guardian` should pass a non-zero delay, or pass the long-term contract
guardian directly. An external key initialized at delay `0` can rotate until a
`set_timelock` has been executed: schedule and accept can follow one another
at once. The incoming key must send its own `accept_guardian`, so
the rotation is two transactions, not one, but nothing waits between them.
The steps to bring up an instance are in [`deploy.md`](deploy.md).

## Events as the observation surface

`init_guardian` emits `timelock_set` and `pending_scheduled` (preceded
by `pending_cancelled` when it replaces an unaccepted first guardian), and the
first guardian's `accept_guardian` emits `guardian_accepted` and `guardian_set`.
Other mutations emit the event for the write they performed. A zero-delay
schedule emits `pending_scheduled` and then the applied event.
`accept_guardian` emits `guardian_accepted` with the accepting account and
`execute_at`, followed by `guardian_set` when the change applies in the same
call. Payloads carry the full new value. Monitoring
`pending_scheduled` is the alerting hook for guardian changes, and
`pending_cancelled` closes one. Without a warden, `service_updated` fires
only after the repoint has landed. With one, EvmWarden's `ServiceScheduled`
is the early signal. The tree's EvmWarden also emits `AtlasGuardianForwarded`
when a queued directory guardian change reaches the directory.

## What Atlas does not protect

- **Funds.** Atlas has none.
- **Service-level policy.** Fees, roles, and allowlists belong to the logic
  contract `resolve` returns, or to the guardian.
- **Quorum.** A contract guardian is trusted at `caller`. M-of-N, if any,
  happens inside that contract (knot, when knot is the guardian).
- **Stale reads.** A cached `resolve` result goes stale when `set_service`
  runs. Read through.
- **A retired name that stays.** A name keeps its last id until the guardian
  repoints it or removes it with the zero id.
- **A wrong or stale pin.** A consumer trusts the instance it baked in. A
  redeploy is a new id; the old instance stays under its old guardian.
  Read `guardian` and `timelock_blocks` on the pinned id before relying on it,
  and read its version: this page describes Atlas 1.0.0.
- **A guardian that cannot act.** Atlas rejects accounts that can never act:
  the zero id, genesis-style contract ids `[n, 0, ..., 0]` (the transfer
  contract is the `caller` of every Moonlight transaction, so naming it makes
  every account the guardian), its own id, and an `External` key that does not
  decode or fails `is_valid` (off the curve, outside the prime-order
  subgroup, or the identity point, which decodes but can never sign). A valid key you mistyped, or a contract that never
  calls Atlas, passes those checks but can never call `accept_guardian`, so
  the change never applies and the current guardian cancels it. The first
  guardian also has to accept, and until it does the deploy owner
  can replace it with another `init_guardian`. Acceptance proves the new
  account can act, not that it is the account you meant: a key that someone
  else controls and who accepts is a valid takeover, which is why the delay and
  `pending_scheduled` stay the window to react.
- **The delay is not a veto.** A compromised guardian, or a compromised warden
  scheduler, can schedule a repoint and a replacement of itself in the same
  window; the replacement lands one delay after the repoint is executable.
  Only the compromised party can cancel. Observers must act on
  `pending_scheduled` and the warden's `service_scheduled`.
- **A key that signs anything else.** The genesis transfer contract can call
  other contracts on behalf of a Moonlight sender (`contract_to_contract`),
  and `public_sender` stays the original signer for the whole transaction. At
  the callee, `caller` is the transfer contract, as on a direct call.
  - An `External` account (guardian, incoming guardian, deploy owner) is
    accepted only when the call stack below Atlas is empty or is exactly the
    transfer contract. The relay path has three frames (transfer, the relaying
    contract, transfer) and is refused. Contract accounts are matched on
    `caller` and are not affected.
  - Without that test a malicious contract that an `External` guardian key is
    tricked into calling could reach Atlas as that key. The arguments must
    still decode as the method's type, which leaves the calls that take no
    argument (`cancel_pending`, `accept_guardian`) and `set_timelock`, whose
    forged `u64` is always above 777,600 and is refused only by the timelock
    cap. `set_service` and `set_guardian` are out of practical reach.

  Keep guardian and scheduler keys dedicated to that role, or use a contract
  account.
- **An orphaned warden.** After Atlas applies a new guardian, the old
  warden's queued entries can never execute while it is not the guardian. No
  event says the warden stopped being the guardian. Watch Atlas
  `guardian_set`. Both wardens keep a guardian epoch and an entry expiry (knot-warden 1.0.0,
  EvmWarden 1.0.0). Entries queued before a handover are refused once the
  warden returns, and every entry expires. For EvmWarden see "Stale entries" in [`evm/README.md`](../evm/README.md#stale-entries).
- **Pending changes never expire** in Atlas. A queued change can be executed
  by anyone at any later height, so a stale entry that was not cancelled lands
  when a bystander chooses. Cancel what you do not intend to apply. Warden
  entries (knot-warden 1.0.0, EvmWarden 1.0.0) do expire.

## DuskEVM

EvmAtlas and EvmWarden follow this model on DuskEVM, with differences:
authority is `msg.sender` and not a direct-call test, locators replace
`ContractId`s, names are at most 32 bytes, and EvmWarden adds entry
expiry and a guardian epoch. The EVM-specific model is in
[`evm/README.md`](../evm/README.md#security-model). The source is EvmAtlas and
EvmWarden 1.0.0 (see [`versioning.md`](versioning.md)).

## Why `execute_pending` is permissionless

Authorization happened at scheduling time. Applying the change after the delay
must not depend on the old key still being online. The new guardian cannot act
until the call runs.

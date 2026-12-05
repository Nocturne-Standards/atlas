# Design notes

Rationale for choices that look like oversights but are deliberate.

## 1. The kernel is a registry plus one guardian

Atlas is the address consumers bake in. Service logic moves through `resolve` /
`set_service`. Who may write is one `Account`: a BLS key or a contract id.
Committees, per-action delays, and "what this user may do" live in the
guardian contract. That contract calls Atlas. Atlas does not call it.

`Account` is the shape the VM already has (`public_sender` versus `caller`), so
a new kind of guardian contract needs no new Atlas.

## 2. Only guardian replacement and the delay itself wait

`set_guardian` and `set_timelock` share one pending slot and the current
delay. `set_service` is immediate. A guardian that wants a delay on a service
repoint enforces it before calling `set_service`. That contract is warden.
Its spec is knot `docs/warden.md`. `knot-warden` 1.0.0 queues `set_guardian` in the admin slot for
`delay_blocks`, then Atlas waits its timelock. `set_timelock` and
`cancel_pending` forward immediately. It also keeps a guardian epoch and
entry expiry, rechecks `T >= D` when it returns as guardian, and has
`accept_atlas_guardian` for the first-guardian acceptance.

The delay stays in the kernel for the guardian because an external contract
that can both authorize and replace itself can delete its own delay. A kernel
delay on that replacement cannot.

`set_timelock` waits for the same reason. An immediate `set_timelock(0)` would
let the guardian rotate itself in the same transaction. Raising and lowering
both wait out the current value. `init_guardian` is the one immediate write of
the delay, because no guardian exists yet. Production `init_guardian` passes
the delay it means to keep. A deployment left at `0` has no kernel delay until
a `set_timelock` is executed.

The bootstrap method is not named `init`. Piecrust treats an exported `init`
as the deploy constructor, calls it during deploy, and rejects every later
call. Guardian and delay are chosen by the deploy owner in a transaction
after deploy.

## 3. One pending change at a time

`schedule` panics if a change is already stored. A queue would let a guardian
stack several replacements whose combined effect is hard to read, and it would
make `cancel_pending` ambiguous. One slot means one event, one cancel, one
delay. A stored change never expires; execution is permissionless. Service writes do not use the slot, so a pending rotation does not
freeze the directory.

## 4. An external guardian must be a direct account call

`Account::External` requires `public_sender == key` and a direct account call.
A Moonlight transaction always enters through the genesis transfer contract
(`spend_and_execute`, id `reserved(0x1)`), so the call stack below Atlas is
exactly that one contract. A bare session call has an empty stack. Both are
direct. Anything else is a contract using the key, and the call panics.
Checking only `public_sender` would let that contract act as the guardian.

Checking only `caller` is not enough either. The transfer contract can call
another contract on behalf of a Moonlight sender (`contract_to_contract`), and
`public_sender` stays the original signer for the whole transaction. A
malicious contract that a key is tricked into calling could make the transfer
contract call Atlas, which would see `caller == transfer contract`, a direct
call from the key. Argument decoding would narrow the reach to the
argument-free calls (`cancel_pending`, `accept_guardian`) and to
`set_timelock`, where only the cap stops the forged value (section 8). So
Atlas reads the whole stack with `abi::callstack()`: the relay path is
transfer → relaying contract → transfer, three frames, and is refused. The same rule covers the deploy owner in
`init_guardian`. It costs one host query per authenticated call.

Naming the transfer contract itself as a `Contract` guardian is rejected
(`guardian contract id reserved`), along with the zero id, any other
genesis-style id, and Atlas's own id: the transfer contract is the `caller` of
every Moonlight transaction, so as a guardian it would make every account the
guardian.

`Account::Contract` checks `caller` and ignores `public_sender`.
The contract decides which users may reach it.

### Handover is two steps

A guardian change waits for the incoming guardian to call `accept_guardian`,
authenticated like a guardian call. Atlas never calls its guardian, so the
acceptance has to be an explicit call by the incoming account. Without it, a
guardian that was mistyped or that never calls Atlas (a valid key nobody holds,
a contract with no code path to Atlas) would take the slot and lock every
guardian method, and at delay `0` there would be no window to cancel. With it, an account that
cannot act never takes the slot, and the outgoing guardian stays in force and
cancels the stuck change. Acceptance applies the change at once if the delay has
passed, so a delay-zero rotation is two calls: schedule, accept. The acceptance emits `guardian_accepted`
(`GuardianAccepted { guardian, execute_at }`), so the log alone shows who
accepted and from when the change can apply. `pending_accepted()` gives the
same answer as a read. EvmAtlas `GuardianAccepted` carries the same height as
`executeAt`. `pending_cancelled` carries `execute_at` too.

## 5. Constants and roles are not in the kernel

A `BTreeMap<String, u64>` cannot hold a `bool` or a `ContractId`, and a value
enum would freeze the next closed set. Parameters and membership belong to the
logic contract `resolve` returns, or to the guardian. Advisory role lists that
Atlas itself never checks are a second product.

## 6. Events carry full payloads

`init_guardian` sets the delay and schedules the first guardian, so
it emits `timelock_set` and `pending_scheduled`; the first guardian's acceptance
emits `guardian_accepted` and `guardian_set`.
Every other mutation emits the event for what it wrote. A zero-delay delay
change emits `pending_scheduled` and then the applied event. A guardian change
emits `pending_scheduled`, then `guardian_accepted` when the incoming guardian
accepts, then `guardian_set` once it has accepted and the
delay has passed. Payloads carry the whole
new value so an indexer does not need a follow-up state read.
`set_service` rejects an id already stored under that name, so a repeat does
not emit. Types live in
`atlas-encoding` with layout goldens.

Events do not name the actor. This is a design choice for Atlas. Every write but `execute_pending` has exactly
one possible actor: the current guardian, or the incoming guardian for
`guardian_accepted`, which does carry it. Who that is follows from the last
`guardian_set`, so an indexer that replays Atlas's events knows the actor of
each one. `execute_pending` is permissionless and applies only a change the
guardian already authorised, so who triggered it carries no authority.
Adding an actor field would change every event layout, the decoder versions,
the goldens and atlas-js, for information an indexer already has.

## 7. Never upgraded; consumers bake the id in

Consumers read the Atlas id from a build-time constant (`ATLAS_PIN_HEX`
through `build.rs`). A new deployment is a new trust anchor.
`PINNED-DIFFERENT-REDEPLOYED` in the changelog marks when that happens.

## 8. Cap the timelock, and cap native names

A huge `timelock_blocks` makes every later schedule fail the overflow check.
Guardian rotation and delay changes are then frozen. The likely way there is
a units mistake, such as passing seconds where blocks are expected.

Atlas rejects a delay above 777,600 blocks in `init_guardian` and in
`set_timelock`, with panic `timelock above maximum`. The overflow check
stays. EvmAtlas and EvmWarden use 3,888,000 blocks, which is the same 90 days
at DuskEVM's shorter block time, and revert `TimelockTooLong`. The warden
delay on both chains uses the same cap as the directory on that chain.

`set_service` on native Atlas rejects an empty name and a name longer than
64 bytes. Every name in use fits. It also rejects a zero `Account::Contract`
guardian, as EvmAtlas does for its zero guardian.

Five more rules need no byte layout of their own:

- Names use `[a-z0-9._:-]` only, so a trailing space, an upper-case letter
  or a Unicode lookalike cannot sit next to the real name. Every name in use
  fits.
- The zero id removes a name. It reuses `set_service` and `service_updated`,
  so a warden forwards a removal like any repoint and decoders need no new
  arm. `resolve` returns `None`, and consumers abort on `None`.
- The first guardian accepts, like every later one. A mistyped first
  guardian does not lock the instance: the deploy owner calls
  `init_guardian` again until someone accepts.
- A key guardian must pass `is_valid`. The identity point decodes but can
  never sign. The key is stored as decoded from its bytes, so it compares
  equal to `public_sender`.
- A second `accept_guardian` for the same change panics, so `guardian_accepted`
  is emitted once per change.

The call-depth test (section 4) refuses a relay before argument decoding
matters, so the cap guards against unit mistakes. It is also a second line:
a `u64` that `set_timelock` decodes from a relay's own argument is a pointer
and length, always above 2^31, so `timelock above maximum` refuses it.

## 9. `execute_pending` is permissionless

The guardian authorized the change when it scheduled it. Applying it after the
delay is mechanical. Anyone may pay for it, including after the old key is
gone. The new guardian is not authority until this call. `cancel_pending`
stays with the current guardian so an honest guardian can abort a rotation.
The delay slows a hostile apply. It does not stop an attacker who still holds
the current guardian.

## 10. EVM: acceptance, expiry and epochs

`execute_pending` being permissionless (section 9) is what makes a stale
queued entry dangerous: it lands when any bystander chooses. EvmWarden
bounds that two ways.

Expiry. An entry is executable from `executeAt` to `executeAt + expiryBlocks`
and then dead. The window is an immutable constructor value, not a scheduler
setting: a compromised scheduler could otherwise stretch it, and a window that
can move gives monitors no fixed horizon. The shape follows knot-proposals'
deadline (an absolute height, past which the call reverts). An expired entry
is replaceable, so it cannot hold a name or the admin slot forever; the cancel
event of the replaced entry keeps the log complete. Default 1,296,000 blocks,
30 days at DuskEVM's 2-second blocks, far above the 90-day-capped delays'
usual use (for example 150 blocks) and well below the cap.

Guardian epoch. An entry queued before a handover is dormant, not inert: a
rollback that named the warden guardian again would wake it with no reaction
window. So the warden counts the times it takes the slot (`acceptAtlasGuardian`) and stamps each
entry. The epoch is bumped at the accept call rather than when the slot
actually changes, because that call comes before the change and the warden can
queue nothing in between. Delay and scheduler changes do not call the
directory and are not stamped for staleness.

`T >= D` on return. `setDelay` checks the floor only while the warden is the
guardian, since before that the directory timelock is another party's. Without
a recheck there is a window: queue a larger delay while away, come back with
`D > T`. `acceptAtlasGuardian` runs the same check, and `setDelay` also applies it
once the directory has a guardian change pending that names the warden, so the
delay cannot be raised in the gap between accept and the slot change.

EvmAtlas follows the native rules: the first guardian is a pending change that
must accept (so `initGuardian` cannot lock the instance on a typo), a repeat
accept reverts, `{0, 0}` removes a name, and names are `[a-z0-9._:-]`. Kind 0
is already "not set" in `resolve`, so the removal locator needs no new
encoding. Predeploy addresses (`0x4200...0000` to `0x4200...07ff`) are refused
as guardian or scheduler because the cross-domain messenger lives there and
relays arbitrary L1 senders.

## 11. Exports and data driver

Atlas's exports and its data driver are written out by hand:
`crates/atlas/src/exports.rs` has one `extern "C"` function per public method,
each a `dusk_core::abi::wrap_call` over the static state, and
`crates/atlas/src/data_driver.rs` has the JSON to rkyv arms and the schema.

Why: the build has no proc macro that runs at compile time and generates the
ABI glue, and every export is a line a reviewer can read.

Arguments are validated with `check_archived_root`, and a malformed argument
panics. Atlas has no refusal codes and no `refused` event: its only writers are
the guardian and the deploy owner, so a panic costs only the account that sent
a bad argument.

What a contributor must remember: a `pub fn` on `AtlasState` is not exported
until `exports.rs` declares it, and it needs a data-driver arm and a review of
who may call it.

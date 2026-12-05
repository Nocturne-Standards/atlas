# Using Atlas from a consumer contract

Atlas is never upgraded. A consumer bakes the `ContractId` of one Atlas
deployment into its own build and calls `resolve(name)` at runtime. This page
is what to do, and what to check, before trusting an id.

## Deploy your own

The workspace ships a minimal pair you can copy:

- **`crates/atlas-example-counter`** — a `u64` counter (`increment` /
  `value`). It does not call Atlas.
- **`crates/atlas-example-front`** — bakes an Atlas id with `ATLAS_PIN_HEX`
  (see `build.rs`), resolves the name `"counter"`, and cross-calls the logic
  contract on every `increment` and `value`.
- **`crates/atlas/tests/e2e_example_consumer.rs`** — deploys Atlas under a fixed
  test id, registers counter A, runs the front door, repoints `"counter"` to
  counter B, and checks that the front door asked Atlas again (B is 1, A stays
  1). Build the WASM with `make wasm` (front needs `ATLAS_PIN_HEX` matching the
  test’s Atlas id).

Those crates are `publish = false` (not on crates.io); CI builds their WASM via
the root `Makefile` and the host test `include_bytes!` the artifacts.

## Bake the id

Set `ATLAS_PIN_HEX` to the 64 hex digits of the Atlas `ContractId` and let a
`build.rs` write the constant. The template below fails the build when the id
is missing, the wrong length, not hex, or all zero, accepts a `0x` prefix and
either case, and rebuilds when the variable changes (without
`rerun-if-env-changed` Cargo keeps a stale id baked in).

```rust
//! Bakes the Atlas ContractId into the build. Fails the build, loudly, when the
//! id is missing or malformed. Rebuilds when ATLAS_PIN_HEX changes.
use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-env-changed=ATLAS_PIN_HEX");
    let raw = env::var("ATLAS_PIN_HEX")
        .expect("set ATLAS_PIN_HEX to the 64-hex-digit ContractId of the Atlas you pin");
    let hex = raw.trim();
    let hex = hex.strip_prefix("0x").or_else(|| hex.strip_prefix("0X")).unwrap_or(hex);
    assert!(
        hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()),
        "ATLAS_PIN_HEX must be exactly 64 hex digits (32 bytes), got {} characters",
        hex.len()
    );
    let mut bytes = [0u8; 32];
    for (i, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).expect("hex digit");
    }
    assert!(bytes != [0u8; 32], "ATLAS_PIN_HEX is the all-zero id");

    let out = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR")).join("atlas_id.rs");
    fs::write(out, format!("pub const ATLAS_ID_BYTES: [u8; 32] = {bytes:?};\n")).expect("write atlas_id.rs");
}
```

Use it with:

```rust
mod pin {
    include!(concat!(env!("OUT_DIR"), "/atlas_id.rs"));
}
// pin::ATLAS_ID_BYTES is the [u8; 32] to build a ContractId from.
```

Read service ids with `resolve(name)` at runtime. Do not hardcode the
downstream logic ids, and do not cache them across calls: a cached id keeps
pointing at a contract the guardian has already replaced or removed.

When `resolve` returns `None`, abort the call (panic). Never fall back to a
cached, hardcoded or default id. `None` means the name was never set or
that the guardian removed it on purpose, for example because the
contract behind it is compromised. To run your own Atlas, see
[`deploy.md`](deploy.md).

## Verify an id before you pin it

An id is a trust anchor: whoever is Atlas's guardian can repoint every name.
A lookalike contract can be deployed with someone else as guardian. Check all
of these, on the network you will run on:

1. **The id comes from whoever deployed that Atlas.** Atlas is per project:
   this repository releases code, not an instance to share. Your own Atlas is
   the one you deployed ([`deploy.md`](deploy.md)). Another project's Atlas is
   the id that project publishes, for the network it runs on. An id from one network
   means nothing on another.
2. **Read the state on the pinned id**: `guardian()`, `timelock_blocks()` and
   `pending()`. The guardian should be the warden contract that project names,
   the timelock the value it names, and `pending()` empty.
3. **Check the warden both ways.** The warden's `atlas()` must return the
   pinned id, and Atlas's `guardian()` must return the warden. One direction
   alone does not tell you the two are paired: a warden can be deployed
   against any Atlas, and a fake Atlas can name any warden.
4. **Check the code.** The Atlas release you expect carries `wasm_sha256` (the
   pin in `crates/atlas/release/atlas.wasm.sha256` at its tag), the hash of the
   WASM a deploy of that release submits. Hash the deployed contract's bytecode from your node and
   compare. What a node returns for a contract depends on its API, so confirm
   the comparison method once against a deployment you know before relying on
   it.
5. **Know whether the hash is reproducible.** The WASM is built by
   `make release-wasm` on Linux; the CI `atlas-wasm` artifact and
   `scripts/release-wasm-docker.sh` give the same bytes (a macOS build does
   not: see [`versioning.md`](versioning.md)). The hash is pinned in
   `crates/atlas/release/atlas.wasm.sha256` and CI fails when a build differs
   from it, so you can rebuild the release commit and compare.

### Where the delay on a repoint comes from

Atlas's own timelock covers only guardian changes and delay changes.
`set_service` applies in the same transaction: Atlas gives a repoint, or a
removal, no delay at all. The only delay on a repoint is the warden's
`delay_blocks`, and only when the warden contract is Atlas's guardian.

- **Guardian is a warden** (check 3): a repoint is queued for `delay_blocks`
  and announced by the warden's `service_scheduled`. That is your window.
- **Guardian is a key, or a contract with no delay of its own**: whoever
  holds it repoints every name at once. `resolve` returns the new id in the
  same block, and there is no event to react to before it lands.

Treat an Atlas whose guardian is not a warden as a test or development setup, and do
not pin one in a product. Without a warden there is no delay on a repoint; the
bootstrap order that puts a warden in the slot is in [`deploy.md`](deploy.md).

Even with a warden, the delay is a reaction window, not a veto: a
compromised warden scheduler can repoint a name after the delay and nothing
inside Atlas stops it. Watch `service_scheduled` (warden) and
`pending_scheduled` (Atlas) for the instance you pin, and be ready to repin.

## Depend on `atlas-encoding`

Use the crates.io release:

```toml
atlas-encoding = { package = "nocturne-atlas-encoding", version = "0.5" }
```

`atlas-encoding` pins exact versions of `dusk-core`, `rkyv` and `bytecheck`,
because the archived layouts depend on them. Check the pins of the version you
choose: 0.5.x needs `dusk-core =1.7.0`. Knot's encoding crate,
`nocturne-knot-encoding`, also takes `dusk-core` from the registry, so no
`[patch]` is needed when you use both.

## Keys

An `External` guardian or scheduler is a key. A key guardian is for tests and
development only; a product's Atlas has a warden (or another contract that adds a
delay) as its guardian. Atlas does not enforce this, to keep its own surface
minimal: it is policy, and check 3 above is how a consumer verifies it. A
leaked guardian key can repoint every name at once, and can cancel every
rotation the rightful holder schedules, so the timelock gives no recovery.
Where a key is used anyway (a warden's scheduler, a test guardian), use a
dedicated key that signs nothing else, or a contract account, which is
preferred. The genesis transfer
contract can call other contracts for a Moonlight sender
(`contract_to_contract`), and the signer stays `public_sender`. Atlas
accepts a key only when the transfer contract is the one frame below
it (or the stack is empty), so that relay is refused. A check on `caller`
alone would let a malicious contract the key is tricked into calling reach
argument-free calls (`cancel_pending`, `accept_guardian`, and the warden's
`cancel_admin`, `cancel_atlas_pending`, `accept_*`). A forged `set_timelock` or `set_delay`
value is always above the cap and is refused.

# Atlas

A per-project service registry for native [Dusk](https://dusk.network)
(Piecrust) contracts. Atlas maps names to contract ids and has one guardian
that may change them. Other contracts look a service up with
`resolve(name) -> Option<ContractId>` instead of hardcoding its id.

One Atlas per project, usually deployed by that project itself, and it is never upgraded: consumer contracts bake
the Atlas `ContractId` in at build time. There is also **EvmAtlas**, the same
kernel for DuskEVM.

> **Testnet only. Not audited.** Do not put value behind it.

## Use it from Rust

Add the call types and event payloads:

```toml
atlas-encoding = { package = "nocturne-atlas-encoding", version = "0.5" }
```

Then:

1. Get the Atlas id. Atlas is per project, and this repository releases the
   code, not an instance. For your own project, deploy your own Atlas
   ([`docs/deploy.md`](docs/deploy.md)) and pin that id. To integrate with
   another project, take the id that project publishes for the network you
   target, from its own docs or repository, not from a blog post or a chat.
2. Check it on chain: read `guardian()`, `timelock_blocks()` and `pending()` on
   that id, and `atlas()` on the warden.
3. Bake the id into your contract at build time. Set `ATLAS_PIN_HEX` (64 hex
   characters) and let a `build.rs` write it to a constant
   (`const ATLAS_ID_BYTES`).
4. Call `resolve(name)` at runtime. Do not hardcode the ids of downstream
   contracts.

A crate version is not a contract id: the id from step 1 is what you trust.
The full guide, with a tested `build.rs` and the checks to run before trusting
an id, is [`docs/consumers.md`](docs/consumers.md). To deploy your own Atlas,
see [`docs/deploy.md`](docs/deploy.md). Releases are listed in [`CHANGELOG.md`](CHANGELOG.md).

## What Atlas exposes

| Method | Who can call | When it applies |
|---|---|---|
| `init_guardian` | deploy owner, until a guardian has accepted | immediately; sets the initial delay and schedules the first guardian, which takes the slot when it calls `accept_guardian` |
| `set_service` | guardian | immediately; the zero id removes the name |
| `set_guardian`, `set_timelock` | guardian | after the timelock, queued as one pending change |
| `accept_guardian` | the incoming guardian | completes a pending guardian change, including the first one |
| `cancel_pending` | guardian | immediately |
| `execute_pending` | anyone | after `execute_at` |
| `resolve`, `guardian`, `timelock_blocks`, `pending`, `pending_accepted` | anyone | read only |

Limits: names are 1 to 64 bytes from `[a-z0-9._:-]`, the zero id removes a
name that is set, and `set_service` rejects an id already stored under that
name. Delays are capped at 777,600 blocks.
`set_guardian` rejects accounts that cannot act and an unchanged guardian. The
exact rules are in [`docs/security-model.md`](docs/security-model.md).

## Guardian and timelock

The guardian is an `Account`: either an external key (`Account::External(pk)`)
or a contract (`Account::Contract(id)`). Atlas never calls its guardian.

For a service change that has to wait, put a **warden** in the guardian slot.
knot-warden queues the change and applies it after the delay, so signers can
see and cancel it. Quorum stays in [knot](https://github.com/Nocturne-Standards/knot):
knot-proposals `call_raw`s the warden, and the warden calls Atlas. Pointing the
guardian straight at the proposals contract also works; then `set_service`
lands in the `finalize` transaction.

## Layout

| Path | What |
|---|---|
| `crates/atlas` | the contract (WASM) |
| `crates/atlas-encoding` | call types and event payloads, rkyv layout pinned by golden tests |
| `crates/atlas-event-decoder` | host library that decodes event payloads to JSON |
| `crates/atlas-test-proxy` | test fixture, never deployed |
| `crates/atlas-example-counter` | example logic contract: a `u64` counter |
| `crates/atlas-example-front` | example consumer: bakes an Atlas id and resolves `"counter"` |
| `evm/` | EvmAtlas and EvmWarden (Foundry). See [`evm/README.md`](evm/README.md) |
| `tools/atlas-js` | read-only JS reader |
| `docs/` | consumers guide, deploy guide, security model, versioning, design notes |

## Build and test

Toolchain **1.94.0** is a wire-format pin: do not bump it without re-running
the layout goldens.

```bash
make test        # atlas.wasm, test proxy, knot WASM, then cargo test --workspace --release
make clippy
make fmt
make evm-test    # Foundry; run `git submodule update --init` first for forge-std
make evm-fmt
make release-wasm-check   # deploy build: fails unless the hash equals the committed pin
```

`make release-wasm` builds the contract the way a deploy does (Linux, `wasm-opt`
116) and prints its sha256. `crates/atlas/release/atlas.wasm.sha256` holds the
committed hash and CI runs `make release-wasm-check` against it. See
[`docs/deploy.md`](docs/deploy.md) and [`docs/versioning.md`](docs/versioning.md).

`make knot-wasm` clones [Nocturne-Standards/knot](https://github.com/Nocturne-Standards/knot)
at the commit named by `KNOT_REV` in the `Makefile` and builds the registry, proposals and
data contracts for the end-to-end tests. It needs network on a cold
`target/knot-src`.

## Versions and docs

Each crate has its own semver. The current versions are in [`docs/versioning.md`](docs/versioning.md). A release that changes
bytecode or wire layout is marked `PINNED-DIFFERENT-REDEPLOYED` in the
changelog, meaning it needs a new contract id.

- [`docs/versioning.md`](docs/versioning.md): versions and versioning rules
- [`docs/deploy.md`](docs/deploy.md): deploying an Atlas
- [`docs/consumers.md`](docs/consumers.md): using Atlas from a contract
- [`docs/security-model.md`](docs/security-model.md): trust model
- [`docs/design-notes.md`](docs/design-notes.md): rationale
- [Atlas on docs.nocturne-standards.org](https://docs.nocturne-standards.org/v1/atlas/): architecture

## License

Apache-2.0 (see `LICENSE`). Copyright 2026 Nocturne Standards contributors.

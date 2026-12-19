# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [1.0.1] — 2026-12-19

| Package | Version | Note |
|---|---|---|
| `nocturne-atlas` | 1.0.1 | contract; release `atlas.wasm` sha256 `559115c504f8b5fd311d053f2b440a103d69600407cf599d7e3d7e0d2c892338` (114,428 bytes) |
| `nocturne-atlas-encoding` | 0.5.1 | unchanged |
| `nocturne-atlas-event-decoder` | 1.1.0 | crate version 1.1.0: `SUPPORTED_VERSIONS` adds `1_000_001` (see below); decodes the six events of Atlas 1.0.0 and 1.0.1 |
| EvmAtlas, EvmWarden | 1.0.0 | unchanged |

### Contract (`nocturne-atlas` 1.0.1)

- Toolchain: Rust 1.94.0 to 1.96.1 (`rust-toolchain.toml`, CI, the audit workflow, the `make release-wasm` check and the docker release script). The contract source and behaviour do not change. The rkyv layout goldens (27) pass unchanged on 1.96.1; they ran before the version moved.
- rustc 1.93 and later no longer pass `--allow-undefined` for `wasm32-unknown-unknown`, so the host imports would not link. The Atlas, test-proxy and example Makefiles pass `-C link-arg=--allow-undefined`. The import set (`env.caller`, `callstack`, `emit`, `hd`, `owner`, `panic`, `self_id`) and the export set of `atlas.wasm` equal the 1.0.0 build.
- The release `atlas.wasm` changes (a4b734dc...97ce79ec, 115,550 bytes, to the hash above, 114,428 bytes) because the compiler changed (the crate version also moves bytes), so a 1.0.1 deploy submits different bytecode from a 1.0.0 deploy. `crates/atlas/release/atlas.wasm.sha256` pins the new hash. A 1.0.0 deployment keeps working and needs no action.
- Atlas no longer depends on Knot. The `nocturne-knot-encoding` dev-dependency of `nocturne-atlas` is removed, together with the `knot-wasm` Makefile target, `KNOT_REV` and the CI step that cloned Knot. `make test` and `make clippy` need no other repository. The guardian-rotation and `call_raw` end-to-end test (`crates/atlas/tests/e2e_multisig.rs`) moves to Knot, which already builds a real Atlas; Atlas keeps `e2e_example_consumer.rs` and the guardian and timelock tests in `contract.rs`. Dependency now runs one way: Knot depends on Atlas.
- Event decoder: `SUPPORTED_VERSIONS` of `nocturne-atlas-event-decoder` is now `[1_000_000, 1_000_001]`. Atlas 1.0.1 emits the same six event payloads as 1.0.0 (no layout change: the layout goldens pass on 1.96.1), so `decode` serves both versions with one arm per topic; `1_000_002` and later still give `UnsupportedVersion`. A new accepted value is a backward-compatible addition, so the decoder goes from 1.0.0 to 1.1.0 (the 1.0.0 on crates.io no longer matches the source).
- `make wasm` is idempotent: `wasm-opt` writes to a new file that is moved over `release/atlas.wasm`, so it no longer rewrites the hard-linked cargo output and re-optimises it on the next run. Before, a second run changed the hash (binaryen 116 on v1.0.0: 115,550 to 115,411 bytes). `make check-wasm-idempotent` builds twice and compares. The `make release-wasm` build (clean build) is unchanged.

## [1.0.0] — 2026-12-05

| Package | Version | Note |
|---|---|---|
| `nocturne-atlas` | 1.0.0 | contract; release `atlas.wasm` sha256 `a4b734dc29dc9998d3d1bc6a951e9cdfea03281c981efdae8d015d9c97ce79ec` (115,550 bytes) |
| `nocturne-atlas-encoding` | 0.5.1 | call types and event payloads; exact `dusk-forge` pin for its `contract-events` feature |
| `nocturne-atlas-event-decoder` | 1.0.0 | decodes the six Atlas 1.0.0 events (`1_000_000`); the caller passes the version |
| EvmAtlas, EvmWarden | 1.0.0 | source in `evm/` |

### Contract (`nocturne-atlas` 1.0.0)

- One guardian (`Account::External` key or `Account::Contract`), one pending slot for guardian and delay changes, and immediate `set_service`. `execute_pending` is permissionless; `cancel_pending` is the current guardian's. See `docs/security-model.md` and `docs/design-notes.md`.
- `init_guardian` sets the timelock and schedules the first guardian. The guardian takes the slot when it calls `accept_guardian`; until then the deploy owner may call `init_guardian` again to replace it. Events: `timelock_set` and `pending_scheduled` (after `pending_cancelled` on a replacement); acceptance emits `guardian_accepted` and `guardian_set`. Every later guardian change also needs the incoming guardian to accept, and a second `accept_guardian` for the same change panics (`guardian change already accepted`).
- An `External` account is accepted only when the call stack below Atlas is empty or is exactly the genesis transfer contract, so a contract the key is tricked into calling cannot relay as the key.
- Guardians that can never act are refused: the zero `Account::Contract` id, genesis-style contract ids, Atlas's own id, and an `External` key that does not decode or fails `is_valid` (the identity point). The key is stored as decoded from its bytes.
- `set_service` names are 1 to 64 bytes from `[a-z0-9._:-]`. The zero id removes a name: `resolve` returns `None`, `service_updated` carries the zero id, and removing a name that is not set panics (`service not set`). An id already stored under the name is rejected (`service unchanged`) and does not emit.
- The timelock is at most 777,600 blocks (`timelock above maximum`) in `init_guardian` and `set_timelock`. `pending_cancelled` carries `execute_at`.
- The exports are written by hand in `crates/atlas/src/exports.rs` (one `wrap_call` per public method) and the data driver in `crates/atlas/src/data_driver.rs`. See `docs/design-notes.md` section 11.
- Release: `crates/atlas/release/atlas.wasm.sha256` pins the Linux release build. `make release-wasm` reports whether the build matches it; `make release-wasm-check` fails when it does not, and CI runs that. A contract change updates the pin in the same pull request.
- Build: every `cargo build`, `test` and `clippy` in the Makefiles runs with `--locked`. `dusk-forge` is pinned `=0.3.0` where it is used and `dusk-data-driver` `=0.3.1`.
- Tests: `crates/atlas/tests/moonlight.rs` runs Atlas on the real chain path: Dusk's genesis transfer contract (`tests/fixtures/transfer_contract.wasm`, MPL-2.0, notice and licence text beside it, sha256 pinned by the suite) and signed Moonlight transactions through `dusk_vm::execute`. It covers key and contract guardians, other keys being refused, a `contract_to_contract` relay being refused, and the timelock driven by chain height. `tests/contract.rs` covers the Phoenix shape (no public sender), simulated.
- `atlas-encoding`'s layout goldens cover the call types, the six event payloads, and the `resolve`, `guardian`, `pending`, `u64` and `String` replies and arguments. `tools/atlas-js` checks its rkyv fixtures against them, so the JS reader cannot drift from the contract's encoding unnoticed.

### Event decoder (`nocturne-atlas-event-decoder` 1.0.0)

`SUPPORTED_VERSIONS` is `[1_000_000]`. `decode(contract, topic, version, bytes)` decodes `guardian_set`, `guardian_accepted`, `service_updated`, `timelock_set`, `pending_scheduled` and `pending_cancelled`. The version is the Atlas the caller decodes; an unsupported version is `UnsupportedVersion`.

### EvmAtlas 1.0.0 and EvmWarden 1.0.0

- EvmAtlas: `initGuardian` sets the timelock and schedules the first guardian as a pending change that can apply at once; the guardian takes the slot on `acceptGuardian`. Until then the deployer may call it again and the new call replaces the unaccepted guardian (`PendingCancelled` first). A second `acceptGuardian` for the same change reverts `AlreadyAccepted`. `setService(name, 0, 0)` removes a name (`ServiceSet` with the zero locator; `NotFound` if it is not set; kind 0 with data is `BadKind`). Names are 1 to 32 bytes of `[a-z0-9._:-]`, zero-padded, else `BadName`.
- AccountLib refuses the OP-stack predeploy range `0x4200...0000` to `0x4200...07ff` as guardian or scheduler (`PredeployAddress`). It holds `L2CrossDomainMessenger` (`0x4200...0007`), through which any L1 sender can relay a call.
- EvmWarden: the constructor takes `(expectedChainId, atlas, scheduler, delayBlocks, expiryBlocks)`. Entries expire: `expiryBlocks` is immutable (1 to 3,888,000, `BadExpiry` otherwise), `expiresAt = executeAt + expiryBlocks`, and `executeService` and `executeAdmin` revert `Expired` after it. `pendingService` and `pendingAdmin` return `expiresAt`. An expired entry can be scheduled over (cancel event first) and cancelled, and no longer counts in the `T >= D` checks.
- EvmWarden: a `guardianEpoch` advances on every `acceptAtlasGuardian` (event `AtlasGuardianAccepted`). Entries queued before a handover revert `StaleEpoch` once the warden is guardian again.
- EvmWarden: `acceptAtlasGuardian` rechecks `T >= D` and reverts `DelayAboveTimelock`; `setDelay` applies the same check when the directory has a guardian change pending that names the warden. `scheduleService(name, 0, 0)` queues a removal of a set name.
- `deploy.sh` takes `ATLAS_WARDEN_EXPIRY` (default 1,296,000 blocks, 30 days at 2-second blocks); the warden is built with it and checked by getter. Before `initGuardian` the code at `ATLAS_WARDEN` is compared with forge's `EvmWarden` deployedBytecode, immutable slots masked, and a mismatch aborts. After `initGuardian` the scheduler sends `acceptAtlasGuardian` and the guardian is read back.

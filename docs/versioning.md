# Versioning policy

Atlas is **testnet software**, not audited. This repo makes no mainnet claim.

## Versions in this tree

This is the one table of versions. Other pages link here instead of repeating
them. Each workspace crate carries its own `version` in `Cargo.toml`:

| Package | Rust path / WASM | Version | Published |
|---|---|---|---|
| `nocturne-atlas` | `atlas`, `atlas.wasm` | 1.0.1 | never (`publish = false`, deployed as WASM) |
| `nocturne-atlas-encoding` | `atlas_encoding` | 0.5.1 | crates.io with the Atlas 1.0.0 release |
| `nocturne-atlas-event-decoder` | `atlas_event_decoder` | 1.1.0 | crates.io (host library); 1.0.0 shipped with the Atlas 1.0.0 release, 1.1.0 adds Atlas 1.0.1 events |
| `nocturne-atlas-test-proxy` | `atlas_test_proxy`, `atlas_test_proxy.wasm` | 0.3.0 | never (test fixture) |
| `nocturne-atlas-example-counter` | `atlas_example_counter` | 0.1.0 | never (example) |
| `nocturne-atlas-example-front` | `atlas_example_front` | 0.1.0 | never (example) |

The DuskEVM contracts in `evm/` are versioned with the same numbers in this
changelog, not by a package:

| Contract | Source in this tree |
|---|---|
| EvmAtlas | 1.0.0 |
| EvmWarden | 1.0.0 |

knot-warden is in the [knot](https://github.com/Nocturne-Standards/knot)
repository, not here. Each project deploys its own Atlas and publishes its id.
An Atlas reports its version: read it and check it is the one this tree
documents. [`CHANGELOG.md`](../CHANGELOG.md) lists what 1.0.0 and 1.0.1 are.

Packages are named `nocturne-atlas-*` (the same pattern as Knot's
`nocturne-knot-*`). Each sets `[lib] name`, so the Rust path and the built
WASM file keep the short name: depend on it as
`atlas-encoding = { package = "nocturne-atlas-encoding", ... }` and write
`use atlas_encoding::...`. Use `-p nocturne-atlas-encoding` (and so on) with
cargo.

The crate version is the source of truth for that crate's API and, for
`atlas`, for the WASM artifact. Crates version independently; an
`atlas-encoding` bump does not force an `atlas` bump unless the contract
actually changed.

## Depending on `atlas-encoding`

`nocturne-atlas-encoding` is on crates.io:

```toml
atlas-encoding = { package = "nocturne-atlas-encoding", version = "0.5" }
```

`atlas-encoding` 0.5.x requires `dusk-core =1.7.0`.
A crate version is not a contract id: see [`docs/consumers.md`](consumers.md)
for what to verify before pinning an id. A repo tag is a maintainer-chosen
bundle of crate versions at a point in time; check the tag's `Cargo.toml`
files for the exact versions. Sign release tags (`git tag -s`) and protect
`v*` tags.

## Toolchain pin

`rust-toolchain.toml` pins Rust 1.96.1. This is part of the wire format, not
only a build convenience: the rkyv layout goldens in
`crates/atlas-encoding/tests/layout_goldens.rs` were produced with it.
Bumping the toolchain requires re-running the goldens before any deploy that
follows. The goldens passed unchanged on 1.96.1 (Atlas 1.0.1); 1.0.0 was built
on 1.94.0.

The `[profile.release]` in the root `Cargo.toml` (`opt-level = "z"`, LTO, one
codegen unit) is pinned the same way. It decides the deployed WASM, so a change
there is a bytecode change and needs a redeploy. The deployed WASM is also
run through `wasm-opt -Oz --strip-debug` from binaryen **version 116**.
`make release-wasm` does a clean build with that step required and the version
checked; it prints the `sha256` to record as `wasm_sha256`. A plain `make wasm`
without `wasm-opt` still builds for tests but warns that the result must not be
deployed.

`crates/atlas/release/atlas.wasm.sha256` pins the hash of the Linux release
build. `make release-wasm-check` runs the release build and fails unless the
hash equals the pin; CI runs it. A contract change updates the pin in the same
pull request. Panic messages carry source line numbers, so even a comment-only
edit under `crates/atlas/src` changes the hash. Editing a Makefile or a doc
does not. The steps to deploy are in [`deploy.md`](deploy.md).

**The deploy artifact is the Linux amd64 build.** The compiler orders functions
differently on a macOS host, so a Mac build of the same commit has a different
hash. Linux builds agree across
environments: the CI `release-wasm` job and `scripts/release-wasm-docker.sh`
(a `rust` container, Cargo home outside `$HOME`, different checkout path)
produced the same hash. Deploy the `atlas-wasm` artifact from the CI
`release-wasm` job, or run the script on the release commit, and record that
hash. Source paths in the binary are remapped (Cargo home, sysroot, workspace
root) so the path of the build does not matter.

## PINNED-DIFFERENT-REDEPLOYED

A release that changes **bytecode or on-wire layout** (rkyv `repr(C)` pins,
call-type field layout, event payloads, authority rules) is labeled
**PINNED-DIFFERENT-REDEPLOYED** in `CHANGELOG.md`:

- **PINNED** — the layout is fixed intentionally (goldens, explicit constants).
- **DIFFERENT** — bytecode or byte layout differs from the previous release.
- **REDEPLOYED** — deployers must deploy new WASM under a new `ContractId`,
  and every consumer that baked the old id in via `ATLAS_PIN_HEX` must be
  rebuilt against the new one.

Atlas is never upgraded in place. A new deploy is a new trust anchor: confirm
the id before pinning it: the project that deployed the Atlas publishes its id,
and a consumer reads `guardian()`,
`timelock_blocks()` and `pending()` on the id first (see
[`consumers.md`](consumers.md)).

## Changelog

`CHANGELOG.md` follows Keep a Changelog.

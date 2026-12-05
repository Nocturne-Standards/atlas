# Contributing

Thanks for your interest in Atlas. This repo is **testnet software**, not audited
yet: a small registry contract, its host-visible types, and the DuskEVM
contracts in `evm/`.

## Before you start

1. Read [`docs/security-model.md`](docs/security-model.md) and
   [`docs/versioning.md`](docs/versioning.md).
2. Open an issue or draft PR describing the change — especially for anything
   that touches the contract ABI, a call-type or event-payload layout, or the
   authority rules. Those require a coordinated redeploy.

## Development setup

```bash
rustc --version   # 1.94.0 (rust-toolchain.toml installs it)
make test
```

`make test` builds `atlas.wasm`, `atlas_test_proxy.wasm` and the two example
contracts' WASM, then runs
`make knot-wasm`, which clones
[Nocturne-Standards/knot](https://github.com/Nocturne-Standards/knot) at the
commit named by `KNOT_REV` in the `Makefile` under `target/knot-src` and builds
`knot_registry.wasm`, `knot_proposals.wasm` and their two data contracts for the end-to-end test.
Deploy builds use `make release-wasm` (needs `wasm-opt` from binaryen version
116; prints the `wasm_sha256`) on Linux. `crates/atlas/release/atlas.wasm.sha256`
pins the hash of that build and CI runs `make release-wasm-check`, so a contract
change updates the pin in the same pull request. Panic messages carry source
line numbers, so even a comment-only edit under `crates/atlas/src` changes the
hash. See [`docs/deploy.md`](docs/deploy.md). On a Mac run
`scripts/release-wasm-docker.sh` (Docker, builds HEAD): a macOS build is not
byte-identical to the CI one. `make knot-wasm` needs network access on first run. `jq` is required by the
contract Makefiles. `cargo audit` needs `cargo-audit`
(`cargo install cargo-audit --locked --version 0.22.2`, the CI version); accepted advisories live in
`.cargo/audit.toml`.

EVM (`evm/`): Foundry (this repo's CI pins `v1.7.1`), `python3`, `jq`, and
`git submodule update --init` so `forge-std` is present.

```bash
git submodule update --init
make evm-test
```

Other targets: `make clippy`, `make fmt`, `make wasm`, `make evm-fmt`,
`make evm-script-test` (stubbed runs of the `evm/script/deploy.sh` resume paths
and of `evm/script/drift.sh`, through `drift_test.sh`),
`make clean`, `make help`.

## Layout goldens are a contract

`crates/atlas-encoding/tests/layout_goldens.rs` pins the rkyv archived bytes
of every call type and event payload. A failing golden is a **finding**, not a
test to update: it means the wire format moved. If the change is intended,
bump the crate version, add a `PINNED-DIFFERENT-REDEPLOYED` entry to
`CHANGELOG.md`, and regenerate the constants in the same PR with the reason
stated.

The toolchain pin (1.94.0) is part of that contract. Do not bump it without
re-running the goldens. The workspace `[profile.release]` (`opt-level = "z"`,
LTO, one codegen unit) is pinned for the same reason: changing it changes the
contract WASM and its deployed hash.

## Pull requests

- Keep diffs focused; separate mechanical refactors from behaviour changes.
- Run `cargo fmt --all --check`, `make clippy`, and `make test` before
  pushing. CI runs the same plus `cargo audit`
  and `make evm-script-test`.
- Update `CHANGELOG.md` when user-visible behaviour changes. ABI or
  event-payload changes need a `PINNED-DIFFERENT-REDEPLOYED` entry and a
  coordinated redeploy of Atlas and every consumer pinned to it.
- A new Atlas export needs four things: a declaration in
  `crates/atlas/src/exports.rs`, an arm in `crates/atlas/src/data_driver.rs`, an
  entry in its `SCHEMA_JSON`, and a line in the pull request stating who may
  call it. A `pub fn` on the state struct is not exported until `exports.rs`
  declares it. Review checks who may call each export; CI does not.
- Do not commit secrets, `.env` files, or absolute local paths.
  The `public-ci` workflow runs gitleaks and `scripts/check-public-ci.sh` on
  every pull request.
- Do not use the `*_insecure` BLS helpers. Code uses `sign`, `verify`,
  `sign_multisig`, and `aggregate` only.

## Licensing

Contributions are accepted under Apache-2.0 (see `LICENSE`).

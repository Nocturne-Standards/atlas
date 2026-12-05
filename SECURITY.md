# Security

## Reporting a vulnerability

Email **security@nocturne-standards.org** with:

- Affected crate or contract (`atlas`, `atlas-encoding`, `atlas-event-decoder`, `atlas-test-proxy`, `evm/src/*.sol`, `evm/script/*`) or document
- Steps to reproduce (host-side test, VM session transcript, or transaction)
- Impact assessment (which authority check or timelock rule is bypassed)

We aim to acknowledge within **72 hours** and share a remediation timeline for
confirmed issues.

Please do **not** open public GitHub issues for undisclosed vulnerabilities.

## Scope

In scope: this repository's Rust crates, the `atlas` WASM contract, and the
DuskEVM contracts and scripts (`evm/src/*.sol`, `evm/script/*`). That covers
authority checks (`init_guardian`, external and contract guardians, and
`msg.sender == guardian` on EvmAtlas), the timelock lifecycle (`set_guardian`,
`set_timelock`, `cancel_pending`, `execute_pending`, and the warden delay in
front of a repoint), event emission, and the rkyv layout of `atlas-encoding`
types.

Out of scope: knot (quorum verification, proposals execution), Dusk
node software and network infrastructure, third-party deployments, and social-engineering attacks. Report knot issues to the knot
repository's security contact.

## Safe use

- **Testnet only** — no mainnet deployment claim; do not use production keys.
- **Atlas holds no funds.** It resolves names. A compromised guardian can
  repoint a service immediately (behind a warden, after its delay), and can
  replace itself after `timelock_blocks` (plus the warden delay). It cannot
  move assets by itself.
- **Leave `timelock_blocks` at zero only in tests or development.** Pass the production
  delay to `init_guardian`. After that, `set_timelock` waits out the current delay, and
  `pending_scheduled` is the window on a guardian change. The bootstrap
  steps are in [`docs/deploy.md`](docs/deploy.md).
- **Pin `atlas-encoding` by crates.io version** (`version = "0.5"`). Use a git
  `rev`, a full commit and not a tag, only for a commit that is not published:
  tags are unsigned and movable. Verify the Atlas id before baking it
  into a consumer (see [`docs/consumers.md`](docs/consumers.md)): read its
  `guardian`, `timelock_blocks` and `pending`, and check the pairing with the
  warden in both directions.
- **Dedicated keys.** An `External` guardian or scheduler key must sign
  nothing else. Atlas checks the call depth, so a contract the key is tricked
  into calling cannot relay no-argument calls such as `cancel_pending`.
  Prefer a contract account anyway. A key guardian is for tests and development only.
- **Read the version of any Atlas you pin.** Atlas 1.0.0 is the version this
  tree documents. If the Atlas you meet reports another version, it was not
  built from this tree: do not assume its rules match these pages.
- **Read the first guardian back after deploying.** `init_guardian` only
  schedules the first guardian, and the guardian must call `accept_guardian`;
  until then the deploy owner may call `init_guardian` again. Later guardian
  changes also need the incoming guardian to accept, so a mistyped address
  cannot take the slot. See [`docs/deploy.md`](docs/deploy.md).

See [`docs/security-model.md`](docs/security-model.md) for the full trust model.

# Deploying an Atlas

How to bring up a new Atlas, native or on DuskEVM, and how to check it before
anyone pins it. An Atlas is never upgraded, so a deploy creates a new trust
anchor: consumers bake its id into their own builds. Versions are in
[`versioning.md`](versioning.md); the trust model is in
[`security-model.md`](security-model.md).

The steps are the same on both chains. Names differ: native uses snake case
(`init_guardian`), EvmAtlas uses camel case (`initGuardian`).

## Steps

1. **Build and deploy the contract.** On native, deploy `atlas.wasm` with the
   deploy owner set to the BLS public key that will call `init_guardian`.
   Atlas reads the owner with `self_owner()`, so an instance deployed with any
   other owner can never be initialised. On DuskEVM, EvmAtlas records the
   `msg.sender` of its constructor as the deploy owner; deploy it from an
   account that can send the later `initGuardian`, not through a factory.
2. **Deploy the warden, if there is one.** Initialise it before Atlas names it:
   - Native: knot-warden `init_warden` with `atlas`, `scheduler`,
     `delay_blocks` (the delay `D`) and
     `expiry_blocks` (1 to 777,600; knot's deploy scripts default to 259,200,
     30 days of 10-second blocks).
   - DuskEVM: the EvmWarden constructor takes
     `(expectedChainId, atlas, scheduler, delayBlocks, expiryBlocks)`.
3. **Call `init_guardian`.** Pass the warden as an `Account::Contract` guardian
   and a timelock `T` that is not below the warden delay `D`. This call sets the
   timelock and only schedules the first guardian. The deploy owner may call it
   again, replacing the unaccepted guardian, until someone accepts.
4. **The guardian accepts.**
   - A key guardian calls `accept_guardian` itself.
   - A warden guardian: its scheduler calls `accept_atlas_guardian` on the
     warden (knot-warden 1.0.0), which makes the warden call
     `accept_guardian`. When knot-proposals is the scheduler, this is a
     governance proposal.
   - EvmAtlas: the scheduler calls `acceptAtlasGuardian` on the warden.
     `evm/script/deploy.sh` does this step and reads the guardian back.
5. **Verify on chain**, before anything is pinned: read `guardian()`,
   `timelock_blocks()` and `pending()` on the Atlas id, and `atlas()` on the
   warden. The guardian must be the warden, the warden's `atlas()` must be this
   Atlas, the timelock must be the value you chose, and `pending()` must be
   empty. See check 3 in [`consumers.md`](consumers.md).
6. **Publish the ids.** Your project publishes its own Atlas id, the warden id
   and the Atlas release they run, with the `wasm_sha256` of the deployed
   contract, where its consumers look for them (its docs or repository). This
   repository does not list them: it releases code, and every project deploys
   its own instance.

A key guardian (`Account::External`) is for tests and development only. A product's Atlas
names a warden, or another contract that adds its own delay. Atlas does not
enforce this; consumers check it. See [`consumers.md`](consumers.md).

## Release build and hash pin

The deployed WASM must be the one CI builds on Linux.

```bash
make release-wasm         # clean build with wasm-opt 116; prints size and sha256
make release-wasm-check   # the same, then fails unless the hash equals the pin
```

`crates/atlas/release/atlas.wasm.sha256` holds the committed hash of the
release build. CI runs `make release-wasm-check`. A change to the contract
updates the pin in the same pull request. The pin covers more than logic: panic
messages carry source line numbers, so even a comment-only edit under
`crates/atlas/src` changes the hash. On a Mac use
`scripts/release-wasm-docker.sh`; a macOS build is not byte-identical. Details
are in [`versioning.md`](versioning.md#toolchain-pin).

Record the hash as `wasm_sha256` with the deployed ids.

## DuskEVM

`evm/script/deploy.sh` runs steps 1 to 5 in order: it deploys EvmAtlas and the
warden, checks the warden (code against forge's `EvmWarden` build with the
immutable slots masked, then its getters), calls `initGuardian`, has the
scheduler call `acceptAtlasGuardian`, and reads the guardian back. It refuses a
timelock below the warden delay. Its environment and resume rules are in
[`evm/README.md`](../evm/README.md).

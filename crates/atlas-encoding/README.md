# atlas-encoding

Host-visible Atlas types: call args and views (`Account`, `InitArgs`,
`SetServiceArgs`, `PendingChange`, `PendingView`) and event payloads
(`atlas_encoding::events`). rkyv layout is pinned by `tests/layout_goldens.rs`.

`no_std` + `alloc`. Builds on host and `wasm32-unknown-unknown`. Feature
`data-driver` turns on serde derives. Feature `contract-events` (off by
default) carries the `ContractEvent` topic impls for the contract macro;
host consumers decoding events do not need it.

atlas-encoding 0.5.1 is the version Atlas 1.0.0 uses. Its event payloads are
`GuardianSet`, `GuardianAccepted`, `ServiceUpdated`, `TimelockSet`,
`PendingScheduled` and `PendingCancelled` (`change` and `execute_at`). A
`ServiceUpdated` with the zero id means the name was removed; names are
`[a-z0-9._:-]`. It pins `dusk-forge` exactly for `contract-events`.

```toml
atlas-encoding = { package = "nocturne-atlas-encoding", version = "0.5" }
```

A crate version is not a contract id. Atlas is per project: pin your own
Atlas, or the id the project you integrate with publishes, and check
`guardian()` and `timelock_blocks()` on it first.

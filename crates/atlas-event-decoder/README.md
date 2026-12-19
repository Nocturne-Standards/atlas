# atlas-event-decoder

Host library that decodes Atlas contract events to JSON, for indexers and
explorers. It turns the rkyv payload of a named event from
[`nocturne-atlas-encoding`](https://crates.io/crates/nocturne-atlas-encoding)
into a `serde_json::Value`.

```toml
atlas-event-decoder = { package = "nocturne-atlas-event-decoder", version = "1.0" }
```

```rust
use atlas_event_decoder::decode;

// `bytes` is the event payload; 1_000_000 is the version of the Atlas
// that emitted it (1.0.0; 1.0.1 is 1_000_001), which the caller supplies.
let json = decode("atlas", "guardian_set", 1_000_000, &bytes)?;
```

## What it decodes

Atlas 1.0.0 (`1_000_000`) and 1.0.1 (`1_000_001`) records (`SUPPORTED_VERSIONS`).
Both versions emit the same event layouts (1.0.1 only moved the toolchain to
Rust 1.96.1; the layout goldens pass unchanged), so one decoder arm serves
both. A `service_updated` with the zero
id means the name was removed. Topics:

| Topic | Payload |
|---|---|
| `guardian_set` | the guardian that took the slot |
| `guardian_accepted` | the incoming guardian and `execute_at` |
| `service_updated` | the name and its new id (zero id: removed) |
| `timelock_set` | the directory timelock in blocks |
| `pending_scheduled` | the scheduled change and `execute_at` |
| `pending_cancelled` | the cancelled change and its `execute_at` |

Errors are `DecodeError`: unknown contract, unsupported version, unknown topic,
or a payload that does not match the topic.

## Things to know

- `contract` is the contract name (`"atlas"`), not a `ContractId`, and the
  version is the Atlas version the caller passes, packed as
  `major * 1_000_000 + minor * 1_000 + patch`. Neither is read from the bytes.
- The bytes carry no emitter. Check that the event came from the Atlas
  contract you pinned (the event's source) before you trust the decoded value.
- The payload must be exactly one archived value. Do not hash or compare the
  raw bytes as canonical.
- A release that changes a layout needs its own decoder arm, and its version
  stays out of `SUPPORTED_VERSIONS` until it has one.

Source and docs: <https://github.com/Nocturne-Standards/atlas>. Apache-2.0.

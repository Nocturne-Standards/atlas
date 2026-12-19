//! Host decoder for the named Atlas events in `atlas-encoding`.
//!
//! Dispatch is the contract name (`"atlas"`) plus the topic. `version` is the
//! Atlas version the caller passes, packed
//! `major * 1_000_000 + minor * 1_000 + patch`. It is not read from `bytes`. Atlas 1.0.0 (`1_000_000`) and
//! 1.0.1 (`1_000_001`) emit the same six payloads:
//! `guardian_set`, `guardian_accepted`, `service_updated`, `timelock_set`,
//! `pending_scheduled` and `pending_cancelled` (which carries `execute_at`).
//! A `service_updated` with the zero id means the name was removed. A release
//! that changes a layout needs its own decoder arm, and its version stays out
//! of [`SUPPORTED_VERSIONS`] until it has one.
//!
//! `contract` is the contract name (`"atlas"`), not a `ContractId`, and the bytes carry no
//! emitter. The caller must already know the event came from the pinned Atlas
//! (the event's `source`); a lookalike contract's events decode just as well.
//! The payload must be exactly one archived value: leading bytes are tolerated
//! by the archive check, so do not hash or compare the raw bytes as canonical.

use atlas_encoding::events::{
    GuardianAccepted, GuardianSet, PendingCancelled, PendingScheduled, ServiceUpdated, TimelockSet,
};
use rkyv::Deserialize;
use rkyv::validation::validators::DefaultValidator;
use serde::Serialize;
use serde_json::{Value, json};

/// Contract name for Atlas.
pub const CONTRACT: &str = "atlas";

/// Records this crate decodes: Atlas 1.0.0 (`1_000_000`) and 1.0.1 (`1_000_001`).
///
/// 1.0.1 only moved the toolchain from Rust 1.94.0 to 1.96.1 and changed no
/// event layout: the rkyv layout goldens in `atlas-encoding` pass unchanged on
/// 1.96.1. So both versions share one decoder arm per topic. A release that
/// changes a layout must not be added here until it has its own arm.
pub const SUPPORTED_VERSIONS: &[u32] = &[1_000_000, 1_000_001];

/// `(contract, topic)` arms this crate decodes.
pub const ARMS: &[(&str, &str)] = &[
    (CONTRACT, "guardian_set"),
    (CONTRACT, "guardian_accepted"),
    (CONTRACT, "service_updated"),
    (CONTRACT, "timelock_set"),
    (CONTRACT, "pending_scheduled"),
    (CONTRACT, "pending_cancelled"),
];

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum DecodeError {
    #[error("unknown contract {contract}")]
    UnknownContract { contract: String },
    #[error("unsupported deployment version {version}")]
    UnsupportedVersion { version: u32 },
    #[error("unknown topic {topic} for contract {contract}")]
    UnknownTopic { contract: String, topic: String },
    #[error("payload does not match {topic}: {reason}")]
    InvalidPayload { topic: String, reason: String },
}

/// Decode one Atlas event.
///
/// `contract` is the contract name (`atlas`). `version` is the version of
/// the Atlas that emitted the event, passed by the caller, one of [`SUPPORTED_VERSIONS`]. `bytes` are
/// the rkyv payload of the named `atlas-encoding` event for `topic`.
pub fn decode(
    contract: &str,
    topic: &str,
    version: u32,
    bytes: &[u8],
) -> Result<Value, DecodeError> {
    if contract != CONTRACT {
        return Err(DecodeError::UnknownContract {
            contract: contract.to_owned(),
        });
    }
    if !SUPPORTED_VERSIONS.contains(&version) {
        return Err(DecodeError::UnsupportedVersion { version });
    }
    let payload = match topic {
        "guardian_set" => event_json::<GuardianSet>(topic, bytes)?,
        "guardian_accepted" => event_json::<GuardianAccepted>(topic, bytes)?,
        "service_updated" => event_json::<ServiceUpdated>(topic, bytes)?,
        "timelock_set" => event_json::<TimelockSet>(topic, bytes)?,
        "pending_scheduled" => event_json::<PendingScheduled>(topic, bytes)?,
        "pending_cancelled" => event_json::<PendingCancelled>(topic, bytes)?,
        _ => {
            return Err(DecodeError::UnknownTopic {
                contract: contract.to_owned(),
                topic: topic.to_owned(),
            });
        }
    };
    Ok(json!({
        "contract": contract,
        "topic": topic,
        "version": version,
        "payload": payload,
    }))
}

fn event_json<T>(topic: &str, bytes: &[u8]) -> Result<Value, DecodeError>
where
    T: rkyv::Archive + Serialize,
    T::Archived:
        for<'a> bytecheck::CheckBytes<DefaultValidator<'a>> + Deserialize<T, rkyv::Infallible>,
{
    let archived =
        rkyv::check_archived_root::<T>(bytes).map_err(|err| DecodeError::InvalidPayload {
            topic: topic.to_owned(),
            reason: err.to_string(),
        })?;
    let value =
        archived
            .deserialize(&mut rkyv::Infallible)
            .map_err(|err| DecodeError::InvalidPayload {
                topic: topic.to_owned(),
                reason: err.to_string(),
            })?;
    serde_json::to_value(value).map_err(|err| DecodeError::InvalidPayload {
        topic: topic.to_owned(),
        reason: err.to_string(),
    })
}

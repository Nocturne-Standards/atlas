//! Named Atlas events decode to JSON. Unknown topics error.
//! The version is passed by the caller, not a field inside the bytes.

use atlas_encoding::call_types::{Account, PendingChange};
use atlas_encoding::events::{
    GuardianAccepted, GuardianSet, PendingCancelled, PendingScheduled, ServiceUpdated, TimelockSet,
};
use atlas_event_decoder::{ARMS, CONTRACT, DecodeError, SUPPORTED_VERSIONS, decode};
use dusk_core::abi::ContractId;
use serde::de::DeserializeOwned;

/// Atlas 1.0.0, packed.
const VERSION: u32 = 1_000_000;
/// Atlas 1.0.1, packed. Same event layouts as 1.0.0.
const VERSION_1_0_1: u32 = 1_000_001;

const SERVICE_ID: ContractId = ContractId::from_bytes([0x0d; 32]);

const GUARDIAN_SET_HEX: &str = "0000000000000000e3a945bd7dbd51365c255b3a7851432419f20ddb7bc948f5b60d677c5b02ff9e6255228ee75c9dd8a3bd4a86751e9b14cf501c89e69b4b2a2169c189accff3afc07b7ff80a0acfc75a4e073ee006624f722dd52ef90ae1828d8bfdcb6c1e260aad4c44e90e1b5e5c2067d4363ee978a0db41fdba0f29829a1263e43f33f231a9dc20fc5acafc235d9c920f2772cbd716ddb84cca39704625b55a01a011e7eeae177ef0949bce380f2d64afd6038e15ff70e7aaf4d9b92e8bf4188696e1264e090000000000000000";
const GUARDIAN_ACCEPTED_HEX: &str = "010d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000006400000000000000";
const SERVICE_UPDATED_HEX: &str = "6578616d706c652d646174610c000000f4ffffff0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d";
const TIMELOCK_SET_HEX: &str = "8051010000000000";
const PENDING_SCHEDULED_HEX: &str = "0100000000000000805101000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000006400000000000000";
/// `PendingCancelled { change: Timelock(86400), execute_at: 100 }`.
const PENDING_CANCELLED_HEX: &str = "0100000000000000805101000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000006400000000000000";

fn bytes(hex_payload: &str) -> Vec<u8> {
    hex::decode(hex_payload).expect("hex")
}

fn payload_as<T: DeserializeOwned>(topic: &str, hex_payload: &str) -> T {
    let value = decode(CONTRACT, topic, VERSION, &bytes(hex_payload)).expect(topic);
    assert_eq!(value["contract"], CONTRACT);
    assert_eq!(value["topic"], topic);
    assert_eq!(value["version"], VERSION);
    serde_json::from_value(value["payload"].clone()).expect("payload json")
}

#[test]
fn arms_are_the_named_atlas_events() {
    assert_eq!(
        ARMS,
        &[
            ("atlas", "guardian_set"),
            ("atlas", "guardian_accepted"),
            ("atlas", "service_updated"),
            ("atlas", "timelock_set"),
            ("atlas", "pending_scheduled"),
            ("atlas", "pending_cancelled"),
        ]
    );
}

#[test]
fn each_named_event_returns_json() {
    let guardian: GuardianSet = payload_as("guardian_set", GUARDIAN_SET_HEX);
    assert!(matches!(guardian.guardian, Account::External(_)));

    let service: ServiceUpdated = payload_as("service_updated", SERVICE_UPDATED_HEX);
    assert_eq!(service.name, "example-data");
    assert_eq!(service.id, SERVICE_ID);

    let timelock: TimelockSet = payload_as("timelock_set", TIMELOCK_SET_HEX);
    assert_eq!(timelock.blocks, 86400);

    let scheduled: PendingScheduled = payload_as("pending_scheduled", PENDING_SCHEDULED_HEX);
    assert_eq!(scheduled.change, PendingChange::Timelock(86400));
    assert_eq!(scheduled.execute_at, 100);

    let guardian_accepted: GuardianAccepted =
        payload_as("guardian_accepted", GUARDIAN_ACCEPTED_HEX);
    assert_eq!(guardian_accepted.guardian, Account::Contract(SERVICE_ID));
    assert_eq!(guardian_accepted.execute_at, 100);

    let cancelled: PendingCancelled = payload_as("pending_cancelled", PENDING_CANCELLED_HEX);
    assert_eq!(cancelled.change, PendingChange::Timelock(86400));
    assert_eq!(cancelled.execute_at, 100);
}

#[test]
fn unknown_topic_errors() {
    let err = decode(CONTRACT, "reaped", VERSION, &bytes(TIMELOCK_SET_HEX)).unwrap_err();
    assert_eq!(
        err,
        DecodeError::UnknownTopic {
            contract: CONTRACT.to_owned(),
            topic: "reaped".to_owned(),
        }
    );
}

#[test]
fn topic_alone_does_not_dispatch() {
    let err = decode("knot", "timelock_set", VERSION, &bytes(TIMELOCK_SET_HEX)).unwrap_err();
    assert!(matches!(err, DecodeError::UnknownContract { .. }));
}

#[test]
fn version_comes_from_the_caller_not_the_bytes() {
    assert_eq!(SUPPORTED_VERSIONS, &[VERSION, VERSION_1_0_1]);
    let value = decode(CONTRACT, "timelock_set", VERSION, &bytes(TIMELOCK_SET_HEX)).expect("1.0.0");
    assert_eq!(value["version"], VERSION);
    assert_eq!(value["payload"]["blocks"], 86400);
}

/// Every arm with a golden payload, in `ARMS` order.
fn arm_payloads() -> [(&'static str, &'static str); 6] {
    [
        ("guardian_set", GUARDIAN_SET_HEX),
        ("guardian_accepted", GUARDIAN_ACCEPTED_HEX),
        ("service_updated", SERVICE_UPDATED_HEX),
        ("timelock_set", TIMELOCK_SET_HEX),
        ("pending_scheduled", PENDING_SCHEDULED_HEX),
        ("pending_cancelled", PENDING_CANCELLED_HEX),
    ]
}

#[test]
fn every_supported_version_decodes_every_arm_the_same() {
    let payloads = arm_payloads();
    // The table covers exactly the arms the crate lists.
    let topics: Vec<&str> = payloads.iter().map(|(topic, _)| *topic).collect();
    let arms: Vec<&str> = ARMS.iter().map(|(_, topic)| *topic).collect();
    assert_eq!(topics, arms);

    for (topic, hex_payload) in payloads {
        let baseline = decode(CONTRACT, topic, VERSION, &bytes(hex_payload)).expect(topic);
        for &version in SUPPORTED_VERSIONS {
            let value = decode(CONTRACT, topic, version, &bytes(hex_payload)).expect(topic);
            assert_eq!(value["version"], version, "{topic} {version}");
            assert_eq!(value["payload"], baseline["payload"], "{topic} {version}");
            assert_eq!(value["topic"], baseline["topic"], "{topic} {version}");
        }
    }
}

#[test]
fn atlas_1_0_1_decodes_like_1_0_0() {
    let old = decode(CONTRACT, "timelock_set", VERSION, &bytes(TIMELOCK_SET_HEX)).expect("1.0.0");
    let new = decode(
        CONTRACT,
        "timelock_set",
        VERSION_1_0_1,
        &bytes(TIMELOCK_SET_HEX),
    )
    .expect("1.0.1");
    assert_eq!(new["version"], VERSION_1_0_1);
    assert_eq!(new["payload"], old["payload"]);
}

#[test]
fn unsupported_versions_error() {
    for version in [6_000, 999_999, 1_000_002, 1_001_000, 2_000_000] {
        let err = decode(CONTRACT, "timelock_set", version, &bytes(TIMELOCK_SET_HEX)).unwrap_err();
        assert_eq!(err, DecodeError::UnsupportedVersion { version });
    }
}

#[test]
fn garbled_payload_errors() {
    for topic in ["timelock_set", "pending_cancelled", "guardian_accepted"] {
        let err = decode(CONTRACT, topic, VERSION, &[0xff]).unwrap_err();
        assert!(matches!(err, DecodeError::InvalidPayload { .. }), "{topic}");
    }
}

//! Consumer-local archived-layout goldens for `atlas` call types and events.
//!
//! Provenance: rkyv 0.7.46, `size_32`.
//!
//! Struct Archive types carry `#[archive_attr(repr(C))]`. Data-carrying enums
//! `Account` / `PendingChange` skip the attribute — rustc rejects it on
//! archived enums. Pin is the golden.
//!
//! Fixed inputs: `StdRng::seed_from_u64(0xa11ce_u64)`; service `ContractId`
//! all `0x0d`; name `"example-data"`; delay `86400`; `execute_at: 100`.

extern crate alloc;

use alloc::format;
use alloc::string::String;

use dusk_core::abi::ContractId;
use dusk_core::signatures::bls::{PublicKey as BlsPublicKey, SecretKey as BlsSecretKey};
use rand::SeedableRng;
use rand::rngs::StdRng;
use rkyv::Serialize;
use rkyv::ser::serializers::AllocSerializer;

use atlas_encoding::call_types::{Account, InitArgs, PendingChange, PendingView, SetServiceArgs};
use atlas_encoding::events::{
    GuardianAccepted, GuardianSet, PendingCancelled, PendingScheduled, ServiceUpdated, TimelockSet,
};

const SERVICE_ID: ContractId = ContractId::from_bytes([0x0d; 32]);

fn archive_hex<T>(v: &T) -> String
where
    T: Serialize<AllocSerializer<4096>>,
{
    rkyv::to_bytes::<_, 4096>(v)
        .expect("archive")
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn fixed_keys() -> [(BlsSecretKey, BlsPublicKey); 2] {
    let mut rng = StdRng::seed_from_u64(0xa11ce_u64);
    std::array::from_fn(|_| {
        let sk = BlsSecretKey::random(&mut rng);
        let pk = BlsPublicKey::from(&sk);
        (sk, pk)
    })
}

fn pk0() -> BlsPublicKey {
    fixed_keys()[0].1
}

/// `Account::External(pk0)`.
pub const GOLDEN_ACCOUNT_EXTERNAL_HEX: &str = "0000000000000000e3a945bd7dbd51365c255b3a7851432419f20ddb7bc948f5b60d677c5b02ff9e6255228ee75c9dd8a3bd4a86751e9b14cf501c89e69b4b2a2169c189accff3afc07b7ff80a0acfc75a4e073ee006624f722dd52ef90ae1828d8bfdcb6c1e260aad4c44e90e1b5e5c2067d4363ee978a0db41fdba0f29829a1263e43f33f231a9dc20fc5acafc235d9c920f2772cbd716ddb84cca39704625b55a01a011e7eeae177ef0949bce380f2d64afd6038e15ff70e7aaf4d9b92e8bf4188696e1264e090000000000000000";

/// `Account::Contract(SERVICE_ID)`.
pub const GOLDEN_ACCOUNT_CONTRACT_HEX: &str = "010d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000";

/// `InitArgs { guardian: External(pk0), timelock_blocks: 86400 }`.
pub const GOLDEN_INIT_ARGS_HEX: &str = "0000000000000000e3a945bd7dbd51365c255b3a7851432419f20ddb7bc948f5b60d677c5b02ff9e6255228ee75c9dd8a3bd4a86751e9b14cf501c89e69b4b2a2169c189accff3afc07b7ff80a0acfc75a4e073ee006624f722dd52ef90ae1828d8bfdcb6c1e260aad4c44e90e1b5e5c2067d4363ee978a0db41fdba0f29829a1263e43f33f231a9dc20fc5acafc235d9c920f2772cbd716ddb84cca39704625b55a01a011e7eeae177ef0949bce380f2d64afd6038e15ff70e7aaf4d9b92e8bf4188696e1264e0900000000000000008051010000000000";

/// `SetServiceArgs { name: "example-data", id: SERVICE_ID }`.
pub const GOLDEN_SET_SERVICE_ARGS_HEX: &str = "6578616d706c652d646174610c000000f4ffffff0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d";

/// `PendingChange::Guardian(Account::External(pk0))`.
pub const GOLDEN_PENDING_GUARDIAN_EXTERNAL_HEX: &str = "00000000000000000000000000000000e3a945bd7dbd51365c255b3a7851432419f20ddb7bc948f5b60d677c5b02ff9e6255228ee75c9dd8a3bd4a86751e9b14cf501c89e69b4b2a2169c189accff3afc07b7ff80a0acfc75a4e073ee006624f722dd52ef90ae1828d8bfdcb6c1e260aad4c44e90e1b5e5c2067d4363ee978a0db41fdba0f29829a1263e43f33f231a9dc20fc5acafc235d9c920f2772cbd716ddb84cca39704625b55a01a011e7eeae177ef0949bce380f2d64afd6038e15ff70e7aaf4d9b92e8bf4188696e1264e090000000000000000";

/// `PendingChange::Guardian(Account::Contract(SERVICE_ID))`.
pub const GOLDEN_PENDING_GUARDIAN_CONTRACT_HEX: &str = "0000000000000000010d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000";

/// `PendingChange::Timelock(86400)`.
pub const GOLDEN_PENDING_TIMELOCK_HEX: &str = "010000000000000080510100000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000";

/// `PendingView { change: Guardian(Contract(SERVICE_ID)), execute_at: 100 }`.
pub const GOLDEN_PENDING_VIEW_GUARDIAN_HEX: &str = "0000000000000000010d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000006400000000000000";

/// `PendingView { change: Timelock(86400), execute_at: 100 }`.
pub const GOLDEN_PENDING_VIEW_TIMELOCK_HEX: &str = "0100000000000000805101000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000006400000000000000";

/// `GuardianSet { guardian: External(pk0) }`.
pub const GOLDEN_EVENT_GUARDIAN_SET_HEX: &str = "0000000000000000e3a945bd7dbd51365c255b3a7851432419f20ddb7bc948f5b60d677c5b02ff9e6255228ee75c9dd8a3bd4a86751e9b14cf501c89e69b4b2a2169c189accff3afc07b7ff80a0acfc75a4e073ee006624f722dd52ef90ae1828d8bfdcb6c1e260aad4c44e90e1b5e5c2067d4363ee978a0db41fdba0f29829a1263e43f33f231a9dc20fc5acafc235d9c920f2772cbd716ddb84cca39704625b55a01a011e7eeae177ef0949bce380f2d64afd6038e15ff70e7aaf4d9b92e8bf4188696e1264e090000000000000000";

/// `GuardianAccepted { guardian: Contract(SERVICE_ID), execute_at: 100 }`.
pub const GOLDEN_EVENT_GUARDIAN_ACCEPTED_CONTRACT_HEX: &str = "010d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000006400000000000000";

/// `GuardianAccepted { guardian: External(pk0), execute_at: 100 }`.
pub const GOLDEN_EVENT_GUARDIAN_ACCEPTED_EXTERNAL_HEX: &str = "0000000000000000e3a945bd7dbd51365c255b3a7851432419f20ddb7bc948f5b60d677c5b02ff9e6255228ee75c9dd8a3bd4a86751e9b14cf501c89e69b4b2a2169c189accff3afc07b7ff80a0acfc75a4e073ee006624f722dd52ef90ae1828d8bfdcb6c1e260aad4c44e90e1b5e5c2067d4363ee978a0db41fdba0f29829a1263e43f33f231a9dc20fc5acafc235d9c920f2772cbd716ddb84cca39704625b55a01a011e7eeae177ef0949bce380f2d64afd6038e15ff70e7aaf4d9b92e8bf4188696e1264e0900000000000000006400000000000000";

/// `ServiceUpdated { name: "example-data", id: SERVICE_ID }`.
pub const GOLDEN_EVENT_SERVICE_UPDATED_HEX: &str = "6578616d706c652d646174610c000000f4ffffff0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d";

/// `TimelockSet { blocks: 86400 }`.
pub const GOLDEN_EVENT_TIMELOCK_SET_HEX: &str = "8051010000000000";

/// `PendingScheduled { change: Timelock(86400), execute_at: 100 }`.
pub const GOLDEN_EVENT_PENDING_SCHEDULED_HEX: &str = "0100000000000000805101000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000006400000000000000";

/// `PendingCancelled { change: Timelock(86400), execute_at: 100 }`.
/// Same field order as `PendingScheduled`.
pub const GOLDEN_EVENT_PENDING_CANCELLED_HEX: &str = "0100000000000000805101000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000006400000000000000";

#[test]
fn account_external_golden() {
    assert_eq!(
        archive_hex(&Account::External(pk0())),
        GOLDEN_ACCOUNT_EXTERNAL_HEX
    );
}

#[test]
fn account_contract_golden() {
    assert_eq!(
        archive_hex(&Account::Contract(SERVICE_ID)),
        GOLDEN_ACCOUNT_CONTRACT_HEX
    );
}

#[test]
fn init_args_golden() {
    let args = InitArgs {
        guardian: Account::External(pk0()),
        timelock_blocks: 86400,
    };
    assert_eq!(archive_hex(&args), GOLDEN_INIT_ARGS_HEX);
}

#[test]
fn set_service_args_golden() {
    let args = SetServiceArgs {
        name: String::from("example-data"),
        id: SERVICE_ID,
    };
    assert_eq!(archive_hex(&args), GOLDEN_SET_SERVICE_ARGS_HEX);
}

#[test]
fn pending_guardian_external_golden() {
    let change = PendingChange::Guardian(Account::External(pk0()));
    assert_eq!(archive_hex(&change), GOLDEN_PENDING_GUARDIAN_EXTERNAL_HEX);
}

#[test]
fn pending_guardian_contract_golden() {
    let change = PendingChange::Guardian(Account::Contract(SERVICE_ID));
    assert_eq!(archive_hex(&change), GOLDEN_PENDING_GUARDIAN_CONTRACT_HEX);
}

#[test]
fn pending_timelock_golden() {
    assert_eq!(
        archive_hex(&PendingChange::Timelock(86400)),
        GOLDEN_PENDING_TIMELOCK_HEX
    );
}

#[test]
fn pending_view_guardian_golden() {
    let view = PendingView {
        change: PendingChange::Guardian(Account::Contract(SERVICE_ID)),
        execute_at: 100,
    };
    assert_eq!(archive_hex(&view), GOLDEN_PENDING_VIEW_GUARDIAN_HEX);
}

#[test]
fn pending_view_timelock_golden() {
    let view = PendingView {
        change: PendingChange::Timelock(86400),
        execute_at: 100,
    };
    assert_eq!(archive_hex(&view), GOLDEN_PENDING_VIEW_TIMELOCK_HEX);
}

#[test]
fn event_guardian_set_golden() {
    let ev = GuardianSet {
        guardian: Account::External(pk0()),
    };
    assert_eq!(archive_hex(&ev), GOLDEN_EVENT_GUARDIAN_SET_HEX);
}

#[test]
fn event_guardian_accepted_golden() {
    let contract = GuardianAccepted {
        guardian: Account::Contract(SERVICE_ID),
        execute_at: 100,
    };
    assert_eq!(
        archive_hex(&contract),
        GOLDEN_EVENT_GUARDIAN_ACCEPTED_CONTRACT_HEX
    );
    let external = GuardianAccepted {
        guardian: Account::External(pk0()),
        execute_at: 100,
    };
    assert_eq!(
        archive_hex(&external),
        GOLDEN_EVENT_GUARDIAN_ACCEPTED_EXTERNAL_HEX
    );
}

#[test]
fn event_service_updated_golden() {
    let ev = ServiceUpdated {
        name: String::from("example-data"),
        id: SERVICE_ID,
    };
    assert_eq!(archive_hex(&ev), GOLDEN_EVENT_SERVICE_UPDATED_HEX);
}

#[test]
fn event_timelock_set_golden() {
    let ev = TimelockSet { blocks: 86400 };
    assert_eq!(archive_hex(&ev), GOLDEN_EVENT_TIMELOCK_SET_HEX);
}

#[test]
fn event_pending_scheduled_golden() {
    let ev = PendingScheduled {
        change: PendingChange::Timelock(86400),
        execute_at: 100,
    };
    assert_eq!(archive_hex(&ev), GOLDEN_EVENT_PENDING_SCHEDULED_HEX);
}

#[test]
fn event_pending_cancelled_golden() {
    let ev = PendingCancelled {
        change: PendingChange::Timelock(86400),
        execute_at: 100,
    };
    assert_eq!(archive_hex(&ev), GOLDEN_EVENT_PENDING_CANCELLED_HEX);
}

// --- View replies and call arguments read by tools/atlas-js ----------------
//
// tools/atlas-js/test/goldens-match-rust.test.js reads these constants, so the
// JS decoders and encoders cannot drift from rkyv 0.7.46.

/// `Option<ContractId>` `Some`: the `resolve` reply for a set name.
pub const GOLDEN_OPT_ID_SOME_HEX: &str =
    "010d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d";

/// `Option<ContractId>` `None`: the `resolve` reply for a name that is not set.
pub const GOLDEN_OPT_ID_NONE_HEX: &str =
    "000000000000000000000000000000000000000000000000000000000000000000";

/// `Option<Account>` `None`: `guardian()` before the first guardian accepts.
pub const GOLDEN_OPT_ACCOUNT_NONE_HEX: &str = "000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000";

/// `Option<PendingView>` with a key guardian change, `execute_at: 100`.
pub const GOLDEN_OPT_PENDING_SOME_GUARDIAN_EXTERNAL_HEX: &str = "010000000000000000000000000000000000000000000000e3a945bd7dbd51365c255b3a7851432419f20ddb7bc948f5b60d677c5b02ff9e6255228ee75c9dd8a3bd4a86751e9b14cf501c89e69b4b2a2169c189accff3afc07b7ff80a0acfc75a4e073ee006624f722dd52ef90ae1828d8bfdcb6c1e260aad4c44e90e1b5e5c2067d4363ee978a0db41fdba0f29829a1263e43f33f231a9dc20fc5acafc235d9c920f2772cbd716ddb84cca39704625b55a01a011e7eeae177ef0949bce380f2d64afd6038e15ff70e7aaf4d9b92e8bf4188696e1264e0900000000000000006400000000000000";

/// `Option<PendingView>` `None`: nothing pending.
pub const GOLDEN_OPT_PENDING_NONE_HEX: &str = "00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000";

/// `u64` 30, as `set_timelock` takes and `timelock_blocks` returns.
pub const GOLDEN_U64_30_HEX: &str = "1e00000000000000";

/// `String` argument of `resolve`, empty (inline).
pub const GOLDEN_STRING_0_HEX: &str = "0000000000000000";

/// `String` argument, 1 byte (inline).
pub const GOLDEN_STRING_1_HEX: &str = "6100000000000001";

/// `String` argument, 7 bytes (inline).
pub const GOLDEN_STRING_7_HEX: &str = "6162636465666707";

/// `String` argument, 8 bytes (out of line: the first length that is).
pub const GOLDEN_STRING_8_HEX: &str = "616263646566676808000000f8ffffff";

/// `String` argument, 9 bytes (out of line, padded).
pub const GOLDEN_STRING_9_HEX: &str = "61626364656667686900000009000000f4ffffff";

/// `String` argument, 14 bytes: a service name.
pub const GOLDEN_STRING_14_HEX: &str = "6e61746976652e6578616d706c6500000e000000f0ffffff";

#[test]
fn opt_id_some_golden() {
    assert_eq!(archive_hex(&Some(SERVICE_ID)), GOLDEN_OPT_ID_SOME_HEX);
}

#[test]
fn opt_id_none_golden() {
    assert_eq!(archive_hex(&None::<ContractId>), GOLDEN_OPT_ID_NONE_HEX);
}

#[test]
fn opt_account_none_golden() {
    assert_eq!(archive_hex(&None::<Account>), GOLDEN_OPT_ACCOUNT_NONE_HEX);
}

#[test]
fn opt_pending_some_guardian_external_golden() {
    assert_eq!(
        archive_hex(&Some(PendingView {
            change: PendingChange::Guardian(Account::External(pk0())),
            execute_at: 100
        })),
        GOLDEN_OPT_PENDING_SOME_GUARDIAN_EXTERNAL_HEX
    );
}

#[test]
fn opt_pending_none_golden() {
    assert_eq!(
        archive_hex(&None::<PendingView>),
        GOLDEN_OPT_PENDING_NONE_HEX
    );
}

#[test]
fn u64_30_golden() {
    assert_eq!(archive_hex(&30u64), GOLDEN_U64_30_HEX);
}

#[test]
fn string_0_golden() {
    assert_eq!(archive_hex(&String::from("")), GOLDEN_STRING_0_HEX);
}

#[test]
fn string_1_golden() {
    assert_eq!(archive_hex(&String::from("a")), GOLDEN_STRING_1_HEX);
}

#[test]
fn string_7_golden() {
    assert_eq!(archive_hex(&String::from("abcdefg")), GOLDEN_STRING_7_HEX);
}

#[test]
fn string_8_golden() {
    assert_eq!(archive_hex(&String::from("abcdefgh")), GOLDEN_STRING_8_HEX);
}

#[test]
fn string_9_golden() {
    assert_eq!(archive_hex(&String::from("abcdefghi")), GOLDEN_STRING_9_HEX);
}

#[test]
fn string_14_golden() {
    assert_eq!(
        archive_hex(&String::from("native.example")),
        GOLDEN_STRING_14_HEX
    );
}

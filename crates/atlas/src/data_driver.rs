//! The Atlas data driver: JSON to rkyv and back for every export and event,
//! for wallets and explorers. Built only with the `data-driver` feature, as a
//! separate WASM (`make wasm-dd`); it is never part of the contract.
//!
//! The arms are written out by hand: one per export in `exports.rs` and one
//! per event topic `state.rs` emits. A new export or event needs an arm here
//! and an entry in `SCHEMA_JSON` too.

extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use dusk_core::abi::ContractId;
use dusk_data_driver::{ConvertibleContract, Error, JsonValue};

use atlas_encoding::call_types::{Account, InitArgs, PendingView, SetServiceArgs};
use atlas_encoding::events::{
    GuardianAccepted, GuardianSet, PendingCancelled, PendingScheduled, ServiceUpdated, TimelockSet,
};

/// Contract metadata: the schema that tools read through the data driver.
pub const SCHEMA_JSON: &str = r#"{"name":"AtlasState","imports":[{"name":"Account","path":"atlas_encoding::call_types::Account"},{"name":"InitArgs","path":"atlas_encoding::call_types::InitArgs"},{"name":"PendingChange","path":"atlas_encoding::call_types::PendingChange"},{"name":"PendingView","path":"atlas_encoding::call_types::PendingView"},{"name":"SetServiceArgs","path":"atlas_encoding::call_types::SetServiceArgs"},{"name":"GuardianAccepted","path":"atlas_encoding::events::GuardianAccepted"},{"name":"GuardianSet","path":"atlas_encoding::events::GuardianSet"},{"name":"PendingCancelled","path":"atlas_encoding::events::PendingCancelled"},{"name":"PendingScheduled","path":"atlas_encoding::events::PendingScheduled"},{"name":"ServiceUpdated","path":"atlas_encoding::events::ServiceUpdated"},{"name":"TimelockSet","path":"atlas_encoding::events::TimelockSet"},{"name":"ContractId","path":"dusk_core::abi::ContractId"}],"functions":[{"name":"init_guardian","doc":"Deploy-owner bootstrap. Sets the initial delay and schedules the first guardian, which takes the slot when it calls accept_guardian.","input":"InitArgs","output":"()"},{"name":"resolve","doc":"The id stored under a name, or None.","input":"String","output":"Option < ContractId >"},{"name":"guardian","doc":"The guardian, or None before the first guardian accepts.","input":"()","output":"Option < Account >"},{"name":"timelock_blocks","doc":"Blocks a guardian or delay change waits.","input":"()","output":"u64"},{"name":"pending","doc":"The pending guardian or delay change, if any.","input":"()","output":"Option < PendingView >"},{"name":"pending_accepted","doc":"Whether the incoming guardian of the pending guardian change has accepted it.","input":"()","output":"bool"},{"name":"set_service","doc":"Guardian only, immediate. Sets a name; the zero id removes it.","input":"SetServiceArgs","output":"()"},{"name":"set_guardian","doc":"Guardian only. Schedules a guardian replacement; the incoming guardian must accept.","input":"Account","output":"()"},{"name":"set_timelock","doc":"Guardian only. Schedules a change of the delay.","input":"u64","output":"()"},{"name":"cancel_pending","doc":"Guardian only. Cancels the pending change.","input":"()","output":"()"},{"name":"accept_guardian","doc":"The incoming guardian accepts the pending guardian change.","input":"()","output":"()"},{"name":"execute_pending","doc":"Anyone. Applies the pending change once the delay has passed.","input":"()","output":"()"}],"events":[{"topics":["guardian_set"],"data":"GuardianSet"},{"topics":["guardian_accepted"],"data":"GuardianAccepted"},{"topics":["service_updated"],"data":"ServiceUpdated"},{"topics":["timelock_set"],"data":"TimelockSet"},{"topics":["pending_scheduled"],"data":"PendingScheduled"},{"topics":["pending_cancelled"],"data":"PendingCancelled"}]}"#;

/// The Atlas driver.
#[derive(Default)]
pub struct Driver;

impl ConvertibleContract for Driver {
    fn encode_input_fn(&self, fn_name: &str, json: &str) -> Result<Vec<u8>, Error> {
        match fn_name {
            "init_guardian" => dusk_data_driver::json_to_rkyv::<InitArgs>(json),
            "set_service" => dusk_data_driver::json_to_rkyv::<SetServiceArgs>(json),
            "set_guardian" => dusk_data_driver::json_to_rkyv::<Account>(json),
            "set_timelock" => dusk_data_driver::json_to_rkyv::<u64>(json),
            "resolve" => dusk_data_driver::json_to_rkyv::<String>(json),
            "cancel_pending" | "accept_guardian" | "execute_pending" | "guardian"
            | "timelock_blocks" | "pending" | "pending_accepted" => {
                dusk_data_driver::json_to_rkyv::<()>(json)
            }
            name => Err(Error::Unsupported(format!(
                "encode_input: unknown fn {name}"
            ))),
        }
    }

    fn decode_input_fn(&self, fn_name: &str, rkyv: &[u8]) -> Result<JsonValue, Error> {
        match fn_name {
            "init_guardian" => dusk_data_driver::rkyv_to_json::<InitArgs>(rkyv),
            "set_service" => dusk_data_driver::rkyv_to_json::<SetServiceArgs>(rkyv),
            "set_guardian" => dusk_data_driver::rkyv_to_json::<Account>(rkyv),
            "set_timelock" => dusk_data_driver::rkyv_to_json::<u64>(rkyv),
            "resolve" => dusk_data_driver::rkyv_to_json::<String>(rkyv),
            "cancel_pending" | "accept_guardian" | "execute_pending" | "guardian"
            | "timelock_blocks" | "pending" | "pending_accepted" => {
                dusk_data_driver::rkyv_to_json::<()>(rkyv)
            }
            name => Err(Error::Unsupported(format!(
                "decode_input: unknown fn {name}"
            ))),
        }
    }

    fn decode_output_fn(&self, fn_name: &str, rkyv: &[u8]) -> Result<JsonValue, Error> {
        match fn_name {
            "init_guardian" | "set_service" | "set_guardian" | "set_timelock"
            | "cancel_pending" | "accept_guardian" | "execute_pending" => Ok(JsonValue::Null),
            "resolve" => dusk_data_driver::rkyv_to_json::<Option<ContractId>>(rkyv),
            "guardian" => dusk_data_driver::rkyv_to_json::<Option<Account>>(rkyv),
            "timelock_blocks" => dusk_data_driver::rkyv_to_json_u64(rkyv),
            "pending" => dusk_data_driver::rkyv_to_json::<Option<PendingView>>(rkyv),
            "pending_accepted" => dusk_data_driver::rkyv_to_json::<bool>(rkyv),
            name => Err(Error::Unsupported(format!(
                "decode_output: unknown fn {name}"
            ))),
        }
    }

    fn decode_event(&self, event_name: &str, rkyv: &[u8]) -> Result<JsonValue, Error> {
        match event_name {
            "guardian_set" => dusk_data_driver::rkyv_to_json::<GuardianSet>(rkyv),
            "guardian_accepted" => dusk_data_driver::rkyv_to_json::<GuardianAccepted>(rkyv),
            "service_updated" => dusk_data_driver::rkyv_to_json::<ServiceUpdated>(rkyv),
            "timelock_set" => dusk_data_driver::rkyv_to_json::<TimelockSet>(rkyv),
            "pending_scheduled" => dusk_data_driver::rkyv_to_json::<PendingScheduled>(rkyv),
            "pending_cancelled" => dusk_data_driver::rkyv_to_json::<PendingCancelled>(rkyv),
            name => Err(Error::Unsupported(format!(
                "decode_event: unknown event {name}"
            ))),
        }
    }

    fn get_schema(&self) -> String {
        String::from(SCHEMA_JSON)
    }
}

// The WASM entry points a node or wallet loads the driver through.
dusk_data_driver::generate_wasm_entrypoint!(Driver);

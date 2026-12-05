//! Atlas: per-project service registry and guardian.
//!
//! Never-upgraded fixed point for a deployment. Consumers bake this contract's
//! id and call `resolve`. The guardian is one [`atlas_encoding::call_types::Account`]:
//! a BLS key on a direct call, or a contract id matched against `abi::caller()`.
//! Replacing the guardian, and changing that delay, are the only writes that wait.
//! See the repository README.

#![cfg_attr(target_family = "wasm", no_std)]
#![cfg(target_family = "wasm")]

#[cfg(not(any(feature = "contract", feature = "data-driver")))]
compile_error!("Enable either 'contract' or 'data-driver' feature for WASM builds");

#[cfg(all(feature = "contract", feature = "data-driver"))]
compile_error!("Features 'contract' and 'data-driver' are mutually exclusive");

extern crate alloc;

// The contract: logic in `state`, hand-written exports in `exports`.
#[cfg(not(feature = "data-driver"))]
mod exports;
#[cfg(not(feature = "data-driver"))]
mod state;

// The data driver, a separate WASM for wallets and explorers.
#[cfg(feature = "data-driver")]
pub mod data_driver;

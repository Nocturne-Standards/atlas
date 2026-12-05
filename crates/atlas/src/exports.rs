//! The raw WASM exports of the Atlas contract.
//!
//! Written out by hand: one `extern "C"` function per public method of
//! [`AtlasState`], each decoding its argument with `dusk_core::abi::wrap_call`
//! (which validates the archived bytes with `check_archived_root` and panics
//! on a malformed argument) and serialising the return value into the
//! argument buffer.
//!
//! Every export is reviewed for who may call it.
//! The authorisation itself lives in `state.rs`.

use alloc::string::String;

use dusk_core::abi::{self, ContractId};

use atlas_encoding::call_types::{Account, InitArgs, PendingView, SetServiceArgs};

use crate::state::atlas::AtlasState;

/// The one contract instance, in the module's linear memory.
static mut STATE: AtlasState = AtlasState::new();

/// Shared access to [`STATE`] for read-only exports.
///
/// # Safety
///
/// The WASM module runs single-threaded and one export at a time. Atlas
/// makes no outbound call, so no export can re-enter the module while another
/// borrow of `STATE` is live.
unsafe fn state() -> &'static AtlasState {
    let ptr = &raw const STATE;
    // SAFETY: see the function's safety section.
    unsafe { &*ptr }
}

/// Exclusive access to [`STATE`] for mutating exports.
///
/// # Safety
///
/// As for [`state`]: single-threaded, one export at a time, and no outbound
/// call, so this is the only live borrow of `STATE`.
unsafe fn state_mut() -> &'static mut AtlasState {
    let ptr = &raw mut STATE;
    // SAFETY: see the function's safety section.
    unsafe { &mut *ptr }
}

// --- Writes ------------------------------------------------------------------

#[unsafe(no_mangle)]
unsafe extern "C" fn init_guardian(arg_len: u32) -> u32 {
    abi::wrap_call(arg_len, |args: InitArgs| {
        unsafe { state_mut() }.init_guardian(args)
    })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn set_service(arg_len: u32) -> u32 {
    abi::wrap_call(arg_len, |args: SetServiceArgs| {
        unsafe { state_mut() }.set_service(args)
    })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn set_guardian(arg_len: u32) -> u32 {
    abi::wrap_call(arg_len, |next: Account| {
        unsafe { state_mut() }.set_guardian(next)
    })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn set_timelock(arg_len: u32) -> u32 {
    abi::wrap_call(arg_len, |blocks: u64| {
        unsafe { state_mut() }.set_timelock(blocks)
    })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn cancel_pending(arg_len: u32) -> u32 {
    abi::wrap_call(arg_len, |(): ()| unsafe { state_mut() }.cancel_pending())
}

#[unsafe(no_mangle)]
unsafe extern "C" fn accept_guardian(arg_len: u32) -> u32 {
    abi::wrap_call(arg_len, |(): ()| unsafe { state_mut() }.accept_guardian())
}

#[unsafe(no_mangle)]
unsafe extern "C" fn execute_pending(arg_len: u32) -> u32 {
    abi::wrap_call(arg_len, |(): ()| unsafe { state_mut() }.execute_pending())
}

// --- Reads -------------------------------------------------------------------

#[unsafe(no_mangle)]
unsafe extern "C" fn resolve(arg_len: u32) -> u32 {
    abi::wrap_call(arg_len, |name: String| -> Option<ContractId> {
        unsafe { state() }.resolve(name)
    })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn guardian(arg_len: u32) -> u32 {
    abi::wrap_call(arg_len, |(): ()| -> Option<Account> {
        unsafe { state() }.guardian()
    })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn timelock_blocks(arg_len: u32) -> u32 {
    abi::wrap_call(arg_len, |(): ()| -> u64 {
        unsafe { state() }.timelock_blocks()
    })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pending(arg_len: u32) -> u32 {
    abi::wrap_call(arg_len, |(): ()| -> Option<PendingView> {
        unsafe { state() }.pending()
    })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pending_accepted(arg_len: u32) -> u32 {
    abi::wrap_call(arg_len, |(): ()| -> bool {
        unsafe { state() }.pending_accepted()
    })
}

//! Atlas on the real chain path: the genesis transfer contract and signed
//! Moonlight transactions through `dusk_vm::execute`.
//!
//! `tests/contract.rs` sets `public_sender` by hand and stands a test proxy at
//! the transfer contract id. Here nothing is simulated: the transfer contract
//! is Dusk's own bytecode (`tests/fixtures/NOTICE`), every write is a signed
//! Moonlight transaction, and `caller`, `callstack` and `public_sender` are
//! what the chain gives.

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;

use dusk_core::abi::{ContractError, ContractId, Metadata};
use dusk_core::plonk::PlonkVersion;
use dusk_core::signatures::bls::{PublicKey as BlsPublicKey, SecretKey as BlsSecretKey};
use dusk_core::transfer::data::ContractCall;
use dusk_core::transfer::moonlight::AccountData;
use dusk_core::transfer::{ContractToContract, TRANSFER_CONTRACT, Transaction};
use dusk_vm::host_queries::{self, HardFork, HostQueryPolicy, HostQueryPolicyGuard};
use dusk_vm::{CallReceipt, ContractData, ExecutionConfig, Session, VM, execute};
use rand::SeedableRng;
use rand::rngs::StdRng;
use sha2::{Digest, Sha256};

use atlas_encoding::call_types::{Account, InitArgs, PendingView, SetServiceArgs};

/// Dusk's genesis transfer contract, MPL-2.0 (`tests/fixtures/NOTICE`).
const TRANSFER_BYTECODE: &[u8] = include_bytes!("fixtures/transfer_contract.wasm");
const TRANSFER_BYTECODE_SHA256: &str =
    "a78d3f27c8ad686c255a426d2ab877c3accaaea22bdf0db7378509ab2b67c938";

const ATLAS_BYTECODE: &[u8] =
    include_bytes!("../../../target/contract/wasm32-unknown-unknown/release/atlas.wasm");
const PROXY_BYTECODE: &[u8] =
    include_bytes!("../../../target/contract/wasm32-unknown-unknown/release/atlas_test_proxy.wasm");

const ATLAS_ID: ContractId = ContractId::from_bytes([0xa7; 32]);
const PROXY_ID: ContractId = ContractId::from_bytes([0xa8; 32]);
const SERVICE_ID: ContractId = ContractId::from_bytes([0x11; 32]);

const CHAIN_ID: u8 = 2;
const ROOT_GAS: u64 = 1_000_000_000;
const TX_GAS: u64 = 1_000_000_000;
const FUNDS: u64 = 1_000_000_000_000_000;

/// User indices. The deploy owner, the guardian, and someone else.
const OWNER: usize = 0;
const GUARDIAN: usize = 1;
const STRANGER: usize = 2;

type Receipt = CallReceipt<Result<Vec<u8>, ContractError>>;

/// Boreas host queries, as on the network. The guard restores the previous policy.
fn policy() -> HostQueryPolicyGuard {
    host_queries::set_host_query_policy(HostQueryPolicy::from_versions(
        PlonkVersion::V3,
        HardFork::Boreas,
    ))
}

/// Genesis (transfer contract, three funded Moonlight users, Atlas owned by
/// `OWNER`, the test proxy with a transfer balance), then a session at height 1.
struct Chain {
    vm: VM,
    session: Option<Session>,
    users: Vec<BlsSecretKey>,
    _policy: HostQueryPolicyGuard,
    // Dropped last, after the VM: the state folder is removed on drop, also
    // when a test fails. `VM::ephemeral` would leak it.
    _dir: tempfile::TempDir,
}

impl Chain {
    fn new() -> Chain {
        let guard = policy();
        let dir = tempfile::tempdir().expect("VM state folder");
        let vm = VM::new(dir.path()).expect("VM");
        let mut s = vm.genesis_session(CHAIN_ID);
        s.set_meta(Metadata::BLOCK_HEIGHT, 0u64)
            .expect("height meta");
        s.deploy::<(), (), _>(
            TRANSFER_BYTECODE,
            ContractData::builder()
                .owner([0u8; 32])
                .contract_id(TRANSFER_CONTRACT),
            ROOT_GAS,
        )
        .expect("deploy transfer");

        let mut rng = StdRng::seed_from_u64(0xA71A5);
        let users: Vec<BlsSecretKey> = (0..3).map(|_| BlsSecretKey::random(&mut rng)).collect();
        for sk in &users {
            s.call::<_, ()>(
                TRANSFER_CONTRACT,
                "add_account_balance",
                &(BlsPublicKey::from(sk), FUNDS),
                ROOT_GAS,
            )
            .expect("fund account");
        }

        let owner = BlsPublicKey::from(&users[OWNER]);
        s.deploy::<(), (), _>(
            ATLAS_BYTECODE,
            ContractData::builder()
                .owner(dusk_bytes::Serializable::to_bytes(&owner).to_vec())
                .contract_id(ATLAS_ID),
            ROOT_GAS,
        )
        .expect("deploy atlas");
        s.deploy::<(), (), _>(
            PROXY_BYTECODE,
            ContractData::builder()
                .owner([0u8; 32])
                .contract_id(PROXY_ID),
            ROOT_GAS,
        )
        .expect("deploy proxy");
        // `contract_to_contract` debits the calling contract's balance.
        s.call::<_, ()>(
            TRANSFER_CONTRACT,
            "add_contract_balance",
            &(PROXY_ID, FUNDS),
            ROOT_GAS,
        )
        .expect("fund proxy");

        let base = s.commit().expect("commit genesis");
        let session = vm.session(base, CHAIN_ID, 1).expect("session");
        Chain {
            vm,
            session: Some(session),
            users,
            _policy: guard,
            _dir: dir,
        }
    }

    fn s(&mut self) -> &mut Session {
        self.session.as_mut().expect("session")
    }

    fn pk(&self, who: usize) -> BlsPublicKey {
        BlsPublicKey::from(&self.users[who])
    }

    fn nonce(&mut self, who: usize) -> u64 {
        let pk = self.pk(who);
        let _p = policy();
        self.s()
            .call::<_, AccountData>(TRANSFER_CONTRACT, "account", &pk, ROOT_GAS)
            .expect("account")
            .data
            .nonce
    }

    /// A signed Moonlight transaction from `who` calling `contract.fn_name`.
    /// `with_public_sender: false` runs it with no public sender in the
    /// metadata, which is what a Phoenix transaction gives a contract.
    fn tx(
        &mut self,
        who: usize,
        contract: ContractId,
        fn_name: &str,
        fn_args: Vec<u8>,
        with_public_sender: bool,
    ) -> Receipt {
        let sk = self.users[who].clone();
        let nonce = self.nonce(who) + 1;
        let call = ContractCall {
            contract,
            fn_name: String::from(fn_name),
            fn_args,
        };
        let tx = Transaction::moonlight(&sk, None, 0, 0, TX_GAS, 1, nonce, CHAIN_ID, Some(call))
            .expect("moonlight tx");
        let config = ExecutionConfig {
            with_public_sender,
            ..ExecutionConfig::DEFAULT
        };
        let _p = policy();
        execute(self.s(), &tx, &config).expect("transaction runs")
    }

    fn guardian(&mut self) -> Option<Account> {
        let _p = policy();
        self.s()
            .call::<(), Option<Account>>(ATLAS_ID, "guardian", &(), ROOT_GAS)
            .expect("guardian")
            .data
    }

    fn resolve(&mut self, name: &str) -> Option<ContractId> {
        let _p = policy();
        self.s()
            .call::<String, Option<ContractId>>(ATLAS_ID, "resolve", &String::from(name), ROOT_GAS)
            .expect("resolve")
            .data
    }

    fn timelock_blocks(&mut self) -> u64 {
        let _p = policy();
        self.s()
            .call::<(), u64>(ATLAS_ID, "timelock_blocks", &(), ROOT_GAS)
            .expect("timelock_blocks")
            .data
    }

    fn pending(&mut self) -> Option<PendingView> {
        let _p = policy();
        self.s()
            .call::<(), Option<PendingView>>(ATLAS_ID, "pending", &(), ROOT_GAS)
            .expect("pending")
            .data
    }
}

fn archive<T>(value: &T) -> Vec<u8>
where
    T: rkyv::Serialize<rkyv::ser::serializers::AllocSerializer<1024>>,
{
    rkyv::to_bytes::<_, 1024>(value)
        .expect("archive")
        .into_vec()
}

fn ok(r: &Receipt, what: &str) {
    if let Err(e) = &r.data {
        panic!("{what}: {e:?}");
    }
}

fn refused(r: &Receipt, needle: &str) {
    match &r.data {
        Ok(_) => panic!("expected a panic containing {needle:?}, the call succeeded"),
        Err(e) => {
            let text = format!("{e:?}");
            assert!(text.contains(needle), "expected {needle:?}, got {text}");
        }
    }
}

/// Init by the deploy owner and acceptance by the guardian key, both as
/// signed Moonlight transactions.
fn init_with_key_guardian(chain: &mut Chain) {
    let guardian = Account::External(chain.pk(GUARDIAN));
    let init = chain.tx(
        OWNER,
        ATLAS_ID,
        "init_guardian",
        archive(&InitArgs {
            guardian: guardian.clone(),
            timelock_blocks: 0,
        }),
        true,
    );
    ok(&init, "owner init");
    let accept = chain.tx(GUARDIAN, ATLAS_ID, "accept_guardian", archive(&()), true);
    ok(&accept, "guardian accepts");
    assert_eq!(chain.guardian(), Some(guardian));
}

#[test]
fn the_transfer_fixture_is_the_pinned_file() {
    let digest: String = Sha256::digest(TRANSFER_BYTECODE)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(digest, TRANSFER_BYTECODE_SHA256);
    assert_eq!(&TRANSFER_BYTECODE[..4], b"\0asm");
}

#[test]
fn key_guardian_acts_through_moonlight_transactions() {
    let mut chain = Chain::new();
    init_with_key_guardian(&mut chain);

    let set = chain.tx(
        GUARDIAN,
        ATLAS_ID,
        "set_service",
        archive(&SetServiceArgs {
            name: String::from("example-service"),
            id: SERVICE_ID,
        }),
        true,
    );
    ok(&set, "guardian set_service");
    assert_eq!(chain.resolve("example-service"), Some(SERVICE_ID));
}

#[test]
fn moonlight_transactions_from_other_keys_are_refused() {
    let mut chain = Chain::new();

    // Only the deploy owner may init, even on the real path.
    let init = chain.tx(
        STRANGER,
        ATLAS_ID,
        "init_guardian",
        archive(&InitArgs {
            guardian: Account::External(chain.pk(STRANGER)),
            timelock_blocks: 0,
        }),
        true,
    );
    refused(&init, "Only the deploy owner may init_guardian");
    assert_eq!(chain.guardian(), None);

    init_with_key_guardian(&mut chain);
    let set = chain.tx(
        STRANGER,
        ATLAS_ID,
        "set_service",
        archive(&SetServiceArgs {
            name: String::from("example-service"),
            id: SERVICE_ID,
        }),
        true,
    );
    refused(&set, "Only the atlas guardian may perform this action");
    assert_eq!(chain.resolve("example-service"), None);
}

/// The transfer contract refuses a Moonlight transaction whose sender
/// metadata is missing, before Atlas runs. A Phoenix transaction (no public
/// sender) needs a proof this suite cannot build; that shape is covered in
/// `tests/contract.rs` (`a_call_without_public_sender_cannot_act_as_a_key`).
#[test]
fn moonlight_without_sender_metadata_never_reaches_atlas() {
    let mut chain = Chain::new();
    let init = chain.tx(
        OWNER,
        ATLAS_ID,
        "init_guardian",
        archive(&InitArgs {
            guardian: Account::External(chain.pk(GUARDIAN)),
            timelock_blocks: 0,
        }),
        false,
    );
    refused(&init, "moonlight sender metadata to be set");
    assert_eq!(chain.pending(), None);
    assert_eq!(chain.guardian(), None);
}

/// The relay the direct-call check exists for: the guardian key signs a
/// transaction to some contract, and that contract has the transfer
/// contract's `contract_to_contract` call Atlas. At Atlas, `caller` is the
/// transfer contract and `public_sender` is the guardian key, as on a direct
/// call; only the stack is deeper (transfer, proxy, transfer).
#[test]
fn contract_to_contract_relay_cannot_use_the_guardian_key() {
    let mut chain = Chain::new();
    init_with_key_guardian(&mut chain);

    // `cancel_pending` takes no argument, so the `ReceiveFromContract`
    // payload the transfer contract sends still decodes: only the stack
    // check stands in the way.
    // From timelock 0 the first raise applies at once; the second waits,
    // so a change is pending when the relay arrives.
    let raise = chain.tx(GUARDIAN, ATLAS_ID, "set_timelock", archive(&5u64), true);
    ok(&raise, "raise the delay");
    let scheduled = chain.tx(GUARDIAN, ATLAS_ID, "set_timelock", archive(&7u64), true);
    ok(&scheduled, "schedule a delay change");
    assert!(chain.pending().is_some());
    let relay = ContractToContract {
        contract: ATLAS_ID,
        value: 0,
        fn_name: String::from("cancel_pending"),
        data: Vec::new(),
    };
    let relayed = chain.tx(
        GUARDIAN,
        PROXY_ID,
        "relay",
        archive(&(
            TRANSFER_CONTRACT,
            String::from("contract_to_contract"),
            archive(&relay),
        )),
        true,
    );
    refused(&relayed, "External guardian: direct call required");
    assert!(
        chain.pending().is_some(),
        "the relayed cancel must not have cleared the pending change"
    );
}

/// A contract guardian is matched on `caller`. A Moonlight transaction from
/// any key into that contract reaches Atlas with `caller` equal to it.
#[test]
fn contract_guardian_acts_through_a_moonlight_transaction() {
    let mut chain = Chain::new();
    let init = chain.tx(
        OWNER,
        ATLAS_ID,
        "init_guardian",
        archive(&InitArgs {
            guardian: Account::Contract(PROXY_ID),
            timelock_blocks: 0,
        }),
        true,
    );
    ok(&init, "owner init");
    let accept = chain.tx(
        STRANGER,
        PROXY_ID,
        "call_accept_guardian",
        archive(&ATLAS_ID),
        true,
    );
    ok(&accept, "proxy accepts");
    assert_eq!(chain.guardian(), Some(Account::Contract(PROXY_ID)));

    let set = chain.tx(
        STRANGER,
        PROXY_ID,
        "call_set_service",
        archive(&(ATLAS_ID, String::from("example-service"), SERVICE_ID)),
        true,
    );
    ok(&set, "proxy set_service");
    assert_eq!(chain.resolve("example-service"), Some(SERVICE_ID));

    // The same key calling Atlas directly is not the guardian.
    let direct = chain.tx(
        STRANGER,
        ATLAS_ID,
        "set_service",
        archive(&SetServiceArgs {
            name: String::from("example-service"),
            id: ContractId::from_bytes([0x22; 32]),
        }),
        true,
    );
    refused(
        &direct,
        "Contract guardian: caller must be the guardian contract",
    );
}

#[test]
fn chain_height_drives_the_timelock() {
    let mut chain = Chain::new();
    init_with_key_guardian(&mut chain);
    let raise = chain.tx(GUARDIAN, ATLAS_ID, "set_timelock", archive(&3u64), true);
    ok(&raise, "raise from 0 applies at once");
    assert_eq!(chain.timelock_blocks(), 3);

    // Scheduled at height 1, executable from height 4.
    let lower = chain.tx(GUARDIAN, ATLAS_ID, "set_timelock", archive(&1u64), true);
    ok(&lower, "schedule");
    let early = chain.tx(STRANGER, ATLAS_ID, "execute_pending", archive(&()), true);
    refused(&early, "timelock not elapsed");

    let old = chain.session.take().expect("session");
    let root = old.commit().expect("commit");
    chain.session = Some(chain.vm.session(root, CHAIN_ID, 4).expect("session at 4"));
    let applied = chain.tx(STRANGER, ATLAS_ID, "execute_pending", archive(&()), true);
    ok(&applied, "anyone executes after the delay");
    assert_eq!(chain.timelock_blocks(), 1);
}

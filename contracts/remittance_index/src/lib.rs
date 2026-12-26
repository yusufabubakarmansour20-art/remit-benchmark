#![no_std]

//! Remittance Index: a public, on-chain benchmark of what recipients actually
//! receive from a remittance corridor, built from submitted cost records.
//!
//! v1 is not trustless: records come from admin-approved reporters.
//! A record proves that an approved reporter submitted it. It does not prove
//! that the payout happened. See SPEC.md for definitions and limits.

use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, Address, BytesN, Env,
    Symbol,
};

const BPS: i128 = 10_000;
/// $200.00 in cents. The "per $200" metric scales every record to this amount.
const PER_200_CENTS: i128 = 20_000;

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DataKey {
    Admin,
    Reporter(Address),
    Record(BytesN<32>),
    Stats(Symbol),
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Record {
    pub corridor: Symbol,
    pub reporter: Address,
    pub sent_cents: i128,
    pub fee_cents: i128,
    pub received_minor: i128,
    pub rate_minor_per_usd: i128,
    pub value_delivered_cents: i128,
    pub cost_bps: i128,
    pub received_per_200: i128,
    /// Hash of the off-chain evidence (for example a receipt or screenshot).
    /// The contract does not check the evidence; it only stores the reference.
    pub evidence_ref: BytesN<32>,
    /// Ledger close time (Unix seconds) when the record was accepted.
    pub timestamp: u64,
    pub ledger: u32,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Stats {
    pub count: u32,
    pub sum_cost_bps: i128,
    pub min_cost_bps: i128,
    pub max_cost_bps: i128,
    pub sum_received_per_200: i128,
    pub min_received_per_200: i128,
    pub max_received_per_200: i128,
    pub latest_timestamp: u64,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Index {
    pub corridor: Symbol,
    pub count: u32,
    pub avg_cost_bps: i128,
    pub min_cost_bps: i128,
    pub max_cost_bps: i128,
    pub avg_received_per_200: i128,
    pub min_received_per_200: i128,
    pub max_received_per_200: i128,
    pub latest_timestamp: u64,
}

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    AlreadyInitialized = 1,
    NotInitialized = 2,
    NotAuthorized = 3,
    DuplicateRecord = 4,
    InvalidAmount = 5,
    InvalidFee = 6,
    InvalidRate = 7,
    InvalidRecord = 8,
    NotFound = 9,
    NoRecords = 10,
}

#[contractevent]
pub struct RecordSubmitted {
    #[topic]
    pub corridor: Symbol,
    pub record_id: BytesN<32>,
    pub cost_bps: i128,
    pub received_per_200: i128,
}

#[contract]
pub struct RemittanceIndex;

#[contractimpl]
impl RemittanceIndex {
    /// One-time setup. The admin approves reporters.
    pub fn initialize(env: Env, admin: Address) -> Result<(), Error> {
        if env.storage().instance().has(&DataKey::Admin) {
            return Err(Error::AlreadyInitialized);
        }
        admin.require_auth();
        env.storage().instance().set(&DataKey::Admin, &admin);
        Ok(())
    }

    pub fn add_reporter(env: Env, reporter: Address) -> Result<(), Error> {
        Self::require_admin(&env)?;
        env.storage()
            .persistent()
            .set(&DataKey::Reporter(reporter), &true);
        Ok(())
    }

    pub fn remove_reporter(env: Env, reporter: Address) -> Result<(), Error> {
        Self::require_admin(&env)?;
        env.storage()
            .persistent()
            .remove(&DataKey::Reporter(reporter));
        Ok(())
    }

    /// Submit one remittance cost record. Only approved reporters may submit.
    #[allow(clippy::too_many_arguments)]
    pub fn submit(
        env: Env,
        reporter: Address,
        record_id: BytesN<32>,
        corridor: Symbol,
        sent_cents: i128,
        fee_cents: i128,
        received_minor: i128,
        rate_minor_per_usd: i128,
        evidence_ref: BytesN<32>,
    ) -> Result<i128, Error> {
        reporter.require_auth();
        if !Self::is_reporter(&env, &reporter) {
            return Err(Error::NotAuthorized);
        }
        if env
            .storage()
            .persistent()
            .has(&DataKey::Record(record_id.clone()))
        {
            return Err(Error::DuplicateRecord);
        }
        if sent_cents <= 0 {
            return Err(Error::InvalidAmount);
        }
        if fee_cents < 0 || fee_cents >= sent_cents {
            return Err(Error::InvalidFee);
        }
        if received_minor < 0 {
            return Err(Error::InvalidAmount);
        }
        if rate_minor_per_usd <= 0 {
            return Err(Error::InvalidRate);
        }

        // Value of what the recipient got, at the reference rate, in USD cents.
        // Integer division rounds down, which slightly favours the recipient.
        let value_delivered_cents = received_minor * 100 / rate_minor_per_usd;
        let cost_bps = (sent_cents - value_delivered_cents) * BPS / sent_cents;
        if cost_bps < 0 {
            // Recipient would receive more than was sent: almost certainly bad data.
            return Err(Error::InvalidRecord);
        }
        let received_per_200 = received_minor * PER_200_CENTS / sent_cents;
        let timestamp = env.ledger().timestamp();

        let record = Record {
            corridor: corridor.clone(),
            reporter,
            sent_cents,
            fee_cents,
            received_minor,
            rate_minor_per_usd,
            value_delivered_cents,
            cost_bps,
            received_per_200,
            evidence_ref,
            timestamp,
            ledger: env.ledger().sequence(),
        };
        env.storage()
            .persistent()
            .set(&DataKey::Record(record_id.clone()), &record);

        let key = DataKey::Stats(corridor.clone());
        let stats = match env.storage().persistent().get::<_, Stats>(&key) {
            Some(mut s) => {
                s.count += 1;
                s.sum_cost_bps += cost_bps;
                s.min_cost_bps = s.min_cost_bps.min(cost_bps);
                s.max_cost_bps = s.max_cost_bps.max(cost_bps);
                s.sum_received_per_200 += received_per_200;
                s.min_received_per_200 = s.min_received_per_200.min(received_per_200);
                s.max_received_per_200 = s.max_received_per_200.max(received_per_200);
                s.latest_timestamp = timestamp;
                s
            }
            None => Stats {
                count: 1,
                sum_cost_bps: cost_bps,
                min_cost_bps: cost_bps,
                max_cost_bps: cost_bps,
                sum_received_per_200: received_per_200,
                min_received_per_200: received_per_200,
                max_received_per_200: received_per_200,
                latest_timestamp: timestamp,
            },
        };
        env.storage().persistent().set(&key, &stats);

        RecordSubmitted {
            corridor,
            record_id,
            cost_bps,
            received_per_200,
        }
        .publish(&env);

        Ok(cost_bps)
    }

    pub fn get_record(env: Env, record_id: BytesN<32>) -> Result<Record, Error> {
        env.storage()
            .persistent()
            .get(&DataKey::Record(record_id))
            .ok_or(Error::NotFound)
    }

    pub fn get_index(env: Env, corridor: Symbol) -> Result<Index, Error> {
        let stats: Stats = env
            .storage()
            .persistent()
            .get(&DataKey::Stats(corridor.clone()))
            .ok_or(Error::NoRecords)?;
        if stats.count == 0 {
            return Err(Error::NoRecords);
        }
        let n = stats.count as i128;
        Ok(Index {
            corridor,
            count: stats.count,
            avg_cost_bps: stats.sum_cost_bps / n,
            min_cost_bps: stats.min_cost_bps,
            max_cost_bps: stats.max_cost_bps,
            avg_received_per_200: stats.sum_received_per_200 / n,
            min_received_per_200: stats.min_received_per_200,
            max_received_per_200: stats.max_received_per_200,
            latest_timestamp: stats.latest_timestamp,
        })
    }

    pub fn is_reporter(env: &Env, reporter: &Address) -> bool {
        env.storage()
            .persistent()
            .get::<_, bool>(&DataKey::Reporter(reporter.clone()))
            .unwrap_or(false)
    }

    fn require_admin(env: &Env) -> Result<(), Error> {
        let admin: Address = env
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .ok_or(Error::NotInitialized)?;
        admin.require_auth();
        Ok(())
    }
}

mod test;

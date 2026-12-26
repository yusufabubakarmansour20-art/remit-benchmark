#![cfg(test)]

use super::*;
use soroban_sdk::{symbol_short, testutils::Address as _, testutils::Ledger as _, Env};

// Reference rate used in all tests: 1,620 NGN per USD = 162,000 kobo per USD.
const RATE: i128 = 162_000;

struct Ctx<'a> {
    env: Env,
    client: RemittanceIndexClient<'a>,
    reporter: Address,
}

fn setup<'a>() -> Ctx<'a> {
    let env = Env::default();
    env.mock_all_auths();
    let id = env.register(RemittanceIndex, ());
    let client = RemittanceIndexClient::new(&env, &id);
    let admin = Address::generate(&env);
    let reporter = Address::generate(&env);
    client.initialize(&admin);
    client.add_reporter(&reporter);
    Ctx {
        env,
        client,
        reporter,
    }
}

fn rid(env: &Env, n: u8) -> BytesN<32> {
    BytesN::from_array(env, &[n; 32])
}

fn ev(env: &Env) -> BytesN<32> {
    BytesN::from_array(env, &[0xEE; 32])
}

#[test]
fn initialize_only_once() {
    let ctx = setup();
    let again = Address::generate(&ctx.env);
    let res = ctx.client.try_initialize(&again);
    assert_eq!(res, Err(Ok(Error::AlreadyInitialized)));
}

#[test]
fn non_reporter_cannot_submit() {
    let ctx = setup();
    let stranger = Address::generate(&ctx.env);
    let res = ctx.client.try_submit(
        &stranger,
        &rid(&ctx.env, 1),
        &symbol_short!("USD_NGN"),
        &20_000,
        &1_000,
        &29_160_000,
        &RATE,
        &ev(&ctx.env),
    );
    assert_eq!(res, Err(Ok(Error::NotAuthorized)));
}

#[test]
fn removed_reporter_cannot_submit() {
    let ctx = setup();
    ctx.client.remove_reporter(&ctx.reporter);
    let res = ctx.client.try_submit(
        &ctx.reporter,
        &rid(&ctx.env, 1),
        &symbol_short!("USD_NGN"),
        &20_000,
        &1_000,
        &29_160_000,
        &RATE,
        &ev(&ctx.env),
    );
    assert_eq!(res, Err(Ok(Error::NotAuthorized)));
}

#[test]
fn duplicate_record_rejected() {
    let ctx = setup();
    let id = rid(&ctx.env, 7);
    let c = symbol_short!("USD_NGN");
    ctx.client
        .submit(&ctx.reporter, &id, &c, &20_000, &1_000, &29_160_000, &RATE, &ev(&ctx.env));
    let res = ctx.client.try_submit(
        &ctx.reporter,
        &id,
        &c,
        &20_000,
        &1_000,
        &29_160_000,
        &RATE,
        &ev(&ctx.env),
    );
    assert_eq!(res, Err(Ok(Error::DuplicateRecord)));
}

#[test]
fn invalid_inputs_rejected() {
    let ctx = setup();
    let c = symbol_short!("USD_NGN");
    let r = &ctx.reporter;
    let e = ev(&ctx.env);

    // sent must be positive
    let res = ctx
        .client
        .try_submit(r, &rid(&ctx.env, 1), &c, &0, &0, &0, &RATE, &e);
    assert_eq!(res, Err(Ok(Error::InvalidAmount)));

    // fee must be non-negative and below the amount sent
    let res = ctx
        .client
        .try_submit(r, &rid(&ctx.env, 2), &c, &20_000, &-1, &29_160_000, &RATE, &e);
    assert_eq!(res, Err(Ok(Error::InvalidFee)));
    let res = ctx
        .client
        .try_submit(r, &rid(&ctx.env, 3), &c, &20_000, &20_000, &0, &RATE, &e);
    assert_eq!(res, Err(Ok(Error::InvalidFee)));

    // received must be non-negative
    let res = ctx
        .client
        .try_submit(r, &rid(&ctx.env, 4), &c, &20_000, &1_000, &-5, &RATE, &e);
    assert_eq!(res, Err(Ok(Error::InvalidAmount)));

    // reference rate must be positive
    let res = ctx
        .client
        .try_submit(r, &rid(&ctx.env, 5), &c, &20_000, &1_000, &29_160_000, &0, &e);
    assert_eq!(res, Err(Ok(Error::InvalidRate)));

    // recipient receiving more than was sent is rejected as bad data
    let res = ctx
        .client
        .try_submit(r, &rid(&ctx.env, 6), &c, &20_000, &1_000, &33_000_000, &RATE, &e);
    assert_eq!(res, Err(Ok(Error::InvalidRecord)));
}

#[test]
fn record_math_is_exact_and_stored() {
    let ctx = setup();
    let c = symbol_short!("USD_NGN");
    ctx.env.ledger().set_timestamp(1_800_000_000);
    // Sent $200.00, recipient got NGN 320,000 = $197.53 at reference rate: 123 bps cost.
    let id = rid(&ctx.env, 10);
    let cost = ctx
        .client
        .submit(&ctx.reporter, &id, &c, &20_000, &1_000, &32_000_000, &RATE, &ev(&ctx.env));
    assert_eq!(cost, 123);

    let rec = ctx.client.get_record(&id);
    assert_eq!(rec.value_delivered_cents, 19_753);
    assert_eq!(rec.cost_bps, 123);
    assert_eq!(rec.received_per_200, 32_000_000);
    assert_eq!(rec.corridor, c);
    assert_eq!(rec.reporter, ctx.reporter);
    assert_eq!(rec.evidence_ref, ev(&ctx.env));
    assert_eq!(rec.timestamp, 1_800_000_000);
}

#[test]
fn index_aggregates_across_records() {
    let ctx = setup();
    let c = symbol_short!("USD_NGN");
    let r = &ctx.reporter;
    let e = ev(&ctx.env);

    // Record A: 123 bps, receives 32,000,000 kobo per $200.
    ctx.env.ledger().set_timestamp(1_800_000_000);
    ctx.client
        .submit(r, &rid(&ctx.env, 1), &c, &20_000, &1_000, &32_000_000, &RATE, &e);
    // Record B: 1000 bps, receives 29,160,000 kobo per $200.
    ctx.env.ledger().set_timestamp(1_800_000_500);
    ctx.client
        .submit(r, &rid(&ctx.env, 2), &c, &20_000, &1_000, &29_160_000, &RATE, &e);

    let idx = ctx.client.get_index(&c);
    assert_eq!(idx.count, 2);
    assert_eq!(idx.avg_cost_bps, (123 + 1000) / 2);
    assert_eq!(idx.min_cost_bps, 123);
    assert_eq!(idx.max_cost_bps, 1000);
    assert_eq!(idx.avg_received_per_200, (32_000_000 + 29_160_000) / 2);
    assert_eq!(idx.min_received_per_200, 29_160_000);
    assert_eq!(idx.max_received_per_200, 32_000_000);
    assert_eq!(idx.latest_timestamp, 1_800_000_500);
    assert_eq!(idx.corridor, c);
}

#[test]
fn payout_min_max_track_across_three_records() {
    let ctx = setup();
    let c = symbol_short!("USD_NGN");
    let r = &ctx.reporter;
    let e = ev(&ctx.env);
    ctx.client
        .submit(r, &rid(&ctx.env, 1), &c, &20_000, &1_000, &30_000_000, &RATE, &e);
    ctx.client
        .submit(r, &rid(&ctx.env, 2), &c, &20_000, &1_000, &32_000_000, &RATE, &e);
    ctx.client
        .submit(r, &rid(&ctx.env, 3), &c, &20_000, &1_000, &28_000_000, &RATE, &e);
    let idx = ctx.client.get_index(&c);
    assert_eq!(idx.min_received_per_200, 28_000_000);
    assert_eq!(idx.max_received_per_200, 32_000_000);
    assert_eq!(idx.avg_received_per_200, (30_000_000 + 32_000_000 + 28_000_000) / 3);
}

#[test]
fn empty_corridor_returns_no_records() {
    let ctx = setup();
    let res = ctx.client.try_get_index(&symbol_short!("USD_GHS"));
    assert_eq!(res, Err(Ok(Error::NoRecords)));
}

#[test]
fn missing_record_returns_not_found() {
    let ctx = setup();
    let res = ctx.client.try_get_record(&rid(&ctx.env, 99));
    assert_eq!(res, Err(Ok(Error::NotFound)));
}

#[test]
fn corridors_are_kept_separate() {
    let ctx = setup();
    let ngn = symbol_short!("USD_NGN");
    let ghs = symbol_short!("USD_GHS");
    ctx.client.submit(
        &ctx.reporter,
        &rid(&ctx.env, 1),
        &ngn,
        &20_000,
        &1_000,
        &32_000_000,
        &RATE,
        &ev(&ctx.env),
    );
    let res = ctx.client.try_get_index(&ghs);
    assert_eq!(res, Err(Ok(Error::NoRecords)));
    assert_eq!(ctx.client.get_index(&ngn).count, 1);
}

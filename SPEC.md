# Remittance Index: spec (Stellar Hacks: Full Orbit)

## One-line pitch
A public, on-chain benchmark for how much a recipient actually gets from a remittance corridor, built from submitted records with evidence references instead of advertised fees.

## Why this, not a receipt app
Receipt and proof apps already exist (for example remitproof, Setu). RemitLoop tracks payment state. Nothing public, as far as my searches found, aggregates remittance cost records into a per-corridor index that anyone can read.

## Scope (v1, locked)
- One corridor: USD -> NGN.
- Testnet only. No real money, no real bank payouts.
- Three parts: the Soroban contract (source of truth), a read-only query layer (the contract's own read functions, plus a thin JSON helper if time allows), and a static web dashboard.
- Seed data: clearly labeled sample records, submitted by approved reporters on testnet.
- Out of scope for v1: a separate SDK package, a hosted API, and any real payout data.

## What a record proves
A record proves that an approved reporter submitted it, signed the submission, and attached an evidence hash. It does not prove that the payout happened. The UI and README must say this.

## Contract: `remittance_index`

### Stored record
- `corridor`, `reporter`
- `sent_cents`, `fee_cents`
- `received_minor` (recipient amount, NGN kobo)
- `rate_minor_per_usd` (reference exchange rate used for the record)
- `value_delivered_cents`, `cost_bps`, `received_per_200` (derived on-chain)
- `evidence_ref` (32-byte hash of off-chain evidence; not checked by the contract)
- `timestamp` (ledger close time, Unix seconds)
- `ledger` (sequence number)

### Definitions
- `sent_cents`: USD amount sent, in cents (e.g. $200.00 = 20000).
- `fee_cents`: fees the sender paid, in cents. Stored for display. It is already inside the sent-vs-delivered gap, so it does not change `cost_bps`.
- `received_minor`: amount the recipient received, in NGN kobo (1 NGN = 100 kobo).
- `rate_minor_per_usd`: the reference rate, in kobo per USD (e.g. 1,620 NGN/USD = 162000 kobo/USD).
- `value_delivered_cents = received_minor * 100 / rate_minor_per_usd`
- `cost_bps = (sent_cents - value_delivered_cents) * 10000 / sent_cents`: total cost of the corridor for that record, in basis points.
- `received_per_200 = received_minor * 20000 / sent_cents`: kobo received for every $200 sent. This is the normalised payout, so records with different send amounts can be compared.

### Functions
- `initialize(admin)`: once only.
- `add_reporter(reporter)` / `remove_reporter(reporter)`: admin only.
- `submit(reporter, record_id, corridor, sent_cents, fee_cents, received_minor, rate_minor_per_usd, evidence_ref)`:
  - reporter must be an approved reporter and must sign.
  - `record_id` must be new.
  - Rejects: sent <= 0, fee < 0 or fee >= sent, received < 0, rate <= 0, cost_bps < 0 (InvalidRecord).
  - Stores the record, updates corridor stats, emits `RecordSubmitted` (corridor, record_id, cost_bps, received_per_200).
- `get_record(record_id)`: returns the stored record.
- `get_index(corridor)`: returns count, avg/min/max cost_bps, avg/min/max received_per_200, latest_timestamp.

### Errors
NotInitialized, AlreadyInitialized, NotAuthorized, DuplicateRecord, InvalidAmount, InvalidFee, InvalidRate, InvalidRecord, NotFound, NoRecords.

### Storage
- Instance: admin.
- Persistent: reporter approval per address, record per record_id, stats per corridor.

## Tests (must pass)
- Initialize once; second call fails.
- Non-reporter and removed reporter cannot submit.
- Duplicate record_id rejected.
- Invalid amounts, fees, rates, and impossible records rejected.
- Record math exact; evidence_ref and timestamp stored.
- Index math: average, min, and max of cost and of payout update across records.
- Corridors kept separate; empty corridor returns NoRecords; missing record returns NotFound.

## Dashboard (static HTML + JS, no build step)
- Index page: current USD -> NGN index: average cost in percent, cost range, naira per $200 (average, lowest, highest), record count, latest timestamp.
- Records page: lists records, each with its evidence hash, timestamp, and a link to the testnet transaction.
- Calculator: enter an amount and see the expected payout range from the index.
- Every page shows the claim boundary: "Records show what a reporter submitted, not verified payouts."

## Honesty rules
- Every seeded record is labeled as sample data in the UI and README.
- The reference rate and the evidence hash for each record are shown.
- README states: testnet only, sample data, reporters are trusted in v1, and what is not decentralized yet.

## Judging targets
- Working product (30): contract deployed to testnet, index readable from the dashboard.
- Innovation (25): aggregated, verifiable cost and payout index per corridor.
- Market fit (25): a documented remittance cost gap, benchmarked on-chain.
- Code quality (20): tested contract, clear README, small surface area.

## Deliverables
- Public GitHub repo, created during the hackathon window.
- README with "How to run," contract ID, and at least two testnet transaction hashes.
- 2–3 minute demo video (optional).

## Known limits (state these in the README)
- Reporters are trusted (admin-approved). v1 is not trustless.
- A record is a self-reported claim. Evidence hashes are not checked on-chain.
- Median is not computed on-chain; the index uses mean, min, and max.
- Sample data only on testnet.

# Remit Benchmark: Remittance Index for USD → NGN

A public, on-chain benchmark of what a recipient receives from a remittance corridor. Each record is a cost report, stored on Stellar Soroban, with an evidence hash. The contract computes a per-corridor index that anyone can read.

Built for **Stellar Hacks: Full Orbit**.

> **Sample data only, testnet only.** The five records in this repo are labeled test data on Stellar testnet. They do not reflect real remittances or real bank payouts.

## What a record does and does not prove

- **Proves:** an admin-approved reporter signed and submitted this record, with a specific evidence hash, and the contract computed its cost from the stated numbers.
- **Does not prove:** that the payout happened, that the amounts are accurate, or that the evidence hash points to a real receipt. The contract stores the hash but does not check the evidence.

## Deployed (testnet)

- **Contract ID:** `CBV6UW7SHUNCYLBBGZY2GIAXKYNFECG52567PAJ3YOBYSWZK22P3XETH`
- **Deploy tx:** https://stellar.expert/explorer/testnet/tx/2c2057bd24d5d39c55eaec77302f15be912a097671e95ea2ac16d07985d46842
- **Sample record transactions:**
  - SAMPLE-001 (USD 200, cost 1.23%): `f805d7405a95d1836555bafe2e193220b42af47b441fd2ee969001a42f785b3d`
  - SAMPLE-002 (USD 200, cost 10.00%): `3131a511ebe0c6d4827bc680ac9c7092960a101ecca813f68366b922cd045ae9`
  - SAMPLE-003 (USD 200, cost 4.32%): `67c10f1be993fd8763eaf9e5fb0f44bc6344b9d73d3c1deb3042fdc0777909eb`
  - SAMPLE-004 (USD 500, cost 4.94%): `bb42318678df1a0e03981c9fc15956577629b3baa9fcb7fd4fac86538020e38a`
  - SAMPLE-005 (USD 100, cost 7.41%): `b7b1edf42665a9e6d6e49cb927d9a8bd85f783be80d36053061dd5f3c4e7e952`

Current index (testnet, 5 sample records): average cost **5.58%**, average received **₦305,920 per $200**.

## Repository layout

```
contracts/remittance_index/   Soroban contract (Rust) and unit tests
scripts/seed_testnet.sh       Deploys to testnet and submits sample records
scripts/build_dashboard.py    Inlines the snapshot into the dashboard
web/template.html             Dashboard source
web/snapshot.json             Index and records read from the contract
web/index.html                Built dashboard (live read with snapshot fallback)
SPEC.md                       Definitions, rules, and tests
```

## How to run

**Quickest demo (no install):** open `web/index.html` in a browser. It reads the live index from testnet.

The full steps are below.

### 1. Contract tests

Requires Rust (tested with 1.101).

```sh
git clone https://github.com/yusufabubakarmansour20-art/remit-benchmark.git
cd remit-benchmark
cargo test
```

Expected result: `11 passed; 0 failed`.

### 2. Build the contract

Requires the Stellar CLI (30.x) and the `wasm32v1-none` target.

```sh
rustup target add wasm32v1-none
stellar contract build
```

### 3. Deploy and seed sample records (testnet)

Requires two funded testnet identities named `admin` and `reporter1`:

```sh
stellar keys generate admin --network testnet --fund
stellar keys generate reporter1 --network testnet --fund
./scripts/seed_testnet.sh
```

The sample records use fixed IDs 1 to 5. Run the script once per contract. Running it again on the same contract fails with `DuplicateRecord`.

To submit to an existing contract, pass its ID. That contract must already be initialized and have `reporter1` approved. To add new records to a seeded contract, change the record IDs in the `RECORDS` list first.

```sh
CONTRACT_ID=C... ./scripts/seed_testnet.sh
```

### 4. Read the index

Any funded testnet account can be the `--source`. The `admin` identity from step 3 works.

```sh
stellar contract invoke --id <CONTRACT_ID> --source admin --network testnet -- \
  get_index --corridor USD_NGN
```

### 5. Open the dashboard

Open `web/index.html` in a browser. It reads the index and each sample record live from testnet through the Soroban RPC, and shows a check next to each record that matches the chain. If the live read fails, it falls back to a snapshot saved at build time, and the status line says so. To rebuild after changes, run `python3 scripts/build_dashboard.py`.

## Contract API

| Function | Who | What |
| --- | --- | --- |
| `initialize(admin)` | once | Sets the admin |
| `add_reporter` / `remove_reporter` | admin | Approves or removes a reporter |
| `submit(reporter, record_id, corridor, sent_cents, fee_cents, received_minor, rate_minor_per_usd, evidence_ref)` | approved reporter | Stores a record and updates the corridor index |
| `get_record(record_id)` | anyone | Returns one record |
| `get_index(corridor)` | anyone | Returns count, cost average/min/max, payout average/min/max, latest timestamp |

Units: amounts are in cents (USD) and kobo (NGN, 1 NGN = 100 kobo). `cost_bps` is basis points against the reference rate. `received_per_200` is kobo received for every $200 sent, so records with different send amounts can be compared.

## Tests

The contract has 11 unit tests covering: one-time initialization, reporter-only submission, removed reporters, duplicate records, invalid amounts, fees, rates and impossible records, exact cost math, index aggregation with min/max, payout min/max over three records, corridor separation, and missing records.

## Known limits

- **Reporters are trusted.** The admin approves them. v1 is not trustless.
- **Evidence is not verified on-chain.** The hash is stored as given.
- **Sample data only.** The five records are labeled test data.
- **Fixed reference rate.** Sample records use 1,620 NGN/USD. A real index would need a published rate source for each record.
- **Mean, not median.** The index uses average, min, and max. A median is not computed on-chain.
- **Dashboard needs network for the live read.** Without it, the page shows the build-time snapshot.
- **Record list is fixed.** The contract has no list function, so the dashboard checks the five sample records by ID. Records added later will not appear until the snapshot is rebuilt.
- **Not audited.** Do not use for real money.

## Stack

Rust, `soroban-sdk` 30.1.0, Stellar testnet, plain HTML and JavaScript for the dashboard.

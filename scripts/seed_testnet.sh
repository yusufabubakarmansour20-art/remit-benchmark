#!/usr/bin/env bash
# Deploys the Remittance Index contract to Stellar testnet and submits SAMPLE records.
# Every record here is sample data. Nothing reflects a real payout.
#
# Requires: stellar CLI (30.x), a funded testnet identity named "admin" and "reporter1".
# Usage: ./scripts/seed_testnet.sh                 (deploys a new contract)
#        CONTRACT_ID=C... ./scripts/seed_testnet.sh (submits samples to an existing one)
set -euo pipefail

NETWORK=testnet
WASM=target/wasm32v1-none/release/remittance_index.wasm
CORRIDOR=USD_NGN
ADMIN=$(stellar keys address admin)
REPORTER=$(stellar keys address reporter1)

# Reference rate used for every sample record: 1,620 NGN per USD (162000 kobo per USD).
RATE=162000

if [ -z "${CONTRACT_ID:-}" ]; then
  echo "Deploying contract..."
  CONTRACT_ID=$(stellar contract deploy --wasm "$WASM" --source admin --network "$NETWORK" --alias remittance_index)
  echo "CONTRACT_ID=$CONTRACT_ID"

  stellar contract invoke --id "$CONTRACT_ID" --source admin --network "$NETWORK" -- \
    initialize --admin "$ADMIN"
  stellar contract invoke --id "$CONTRACT_ID" --source admin --network "$NETWORK" -- \
    add_reporter --reporter "$REPORTER"
else
  echo "Using existing CONTRACT_ID=$CONTRACT_ID (skipping deploy, initialize, add_reporter)"
fi

# Evidence hash = sha256 of a label string. It stands in for a real receipt hash in this demo.
evidence() { printf '%s' "$1" | sha256sum | cut -d' ' -f1; }

# record_id, label, sent_cents, fee_cents, received_kobo
RECORDS=(
  "01|SAMPLE-001 USD 200 send|20000|1000|32000000"
  "02|SAMPLE-002 USD 200 send|20000|1500|29160000"
  "03|SAMPLE-003 USD 200 send|20000|800|31000000"
  "04|SAMPLE-004 USD 500 send|50000|2000|77000000"
  "05|SAMPLE-005 USD 100 send|10000|500|15000000"
)

for row in "${RECORDS[@]}"; do
  IFS='|' read -r idx label sent fee received <<< "$row"
  record_id=$(printf '%064d' "$((10#$idx))")
  ev=$(evidence "$label")
  echo "Submitting $label ..."
  stellar contract invoke --id "$CONTRACT_ID" --source reporter1 --network "$NETWORK" -- \
    submit --reporter "$REPORTER" --record_id "$record_id" --corridor "$CORRIDOR" \
    --sent_cents "$sent" --fee_cents "$fee" --received_minor "$received" \
    --rate_minor_per_usd "$RATE" --evidence_ref "$ev"
done

echo "Index:"
stellar contract invoke --id "$CONTRACT_ID" --source admin --network "$NETWORK" -- \
  get_index --corridor "$CORRIDOR"

#!/bin/bash
# From the DSP root. All source edits, builds and new captures stay in a private export.
set -euo pipefail
unset PYTHONOPTIMIZE
here=$(realpath "$(dirname "$0")")
pin=88992a5f2bcef484f26a6a4908acf7aedb61193a
sha256sum --quiet -c "$here/disposal.sha256"
out=$(mktemp -d)
echo "Private export $out"
export CARGO_TARGET_DIR="$out/target" CARGO_NET_OFFLINE=true CARGO_PROFILE_DEV_DEBUG=0
mkdir "$out/dsp"
git archive "$pin" | tar -xf - -C "$out/dsp"
tar -xJf "$here/originals.tar.xz" -C "$out/dsp" Cargo.lock
(
    cd "$out/dsp"
    echo 'ef788b87874a10ab2988ac67667259f7765db8a781f26772770766f8060e3ec2  Cargo.lock' |
        sha256sum --quiet -c -
    patch -F0 -p1 < "$here/disposal.patch"

    # Transport the existing private Snapshot unchanged between independent processes.
    # These derives and the float parser feature belong only to the disposable probe.
    types='Boundary|Snapshot|Estimate|Load|Violation|Incident|Slot|LoadTrips|Id|PolicyId'
    types+='|DestinationId|CalibrationId|Revision|Reason|EngineId|PlanOrigin|FaultGeneration'
    types+='|ObservationAttempt|ObservationGeneration|ResetGeneration|Fault|Context|Main|Observation'
    sed -Ei "/(struct|enum) ($types)\\b/i #[derive(serde::Serialize, serde::Deserialize)]" \
        src/protection.rs src/protection/{incident,recovery,plan}.rs
    cp "$here/disposal.rs" src/protection/
    echo 'pub mod disposal;' >> src/protection.rs
    mkdir src/bin
    echo 'fn main() { camilladsp::protection::disposal::run() }' > src/bin/disposal.rs
    cargo build --frozen --bin disposal --features serde_json/float_roundtrip
    cargo clippy --frozen --bin disposal --features serde_json/float_roundtrip -- -D warnings
)
python3 -B "$here/disposal.py" "$out/target/debug/disposal" "$out/host.ndjson" > "$out/rows.ndjson"
xz -dc "$here/capture/disposal.ndjson.xz" | cmp - "$out/rows.ndjson"
wc -l "$out"/{rows,host}.ndjson

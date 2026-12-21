#!/bin/bash
# From the DSP root. All source edits, builds and new captures stay in a private export.
set -euo pipefail
unset PYTHONOPTIMIZE
here=$(realpath "$(dirname "$0")")
pin=a5aa1116914195cf0dd5eb4eceba0c1b5fc7dfec
sha256sum --quiet -c "$here/suspension.sha256"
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
    # Same private Snapshot transport as the disposal probe.
    types='Boundary|Snapshot|Estimate|Load|Violation|Incident|Slot|LoadTrips|Id|PolicyId'
    types+='|DestinationId|CalibrationId|Revision|Reason|EngineId|PlanOrigin|FaultGeneration'
    types+='|ObservationAttempt|ObservationGeneration|ResetGeneration|Fault|Context|Main|Observation'
    sed -Ei "/(struct|enum) ($types)\\b/i #[derive(serde::Serialize, serde::Deserialize)]" \
        src/protection.rs src/protection/{incident,recovery,plan}.rs
    # The suspension probe is a child of the unchanged disposal probe.
    cp "$here/disposal.rs" src/protection/
    echo 'pub mod disposal;' >> src/protection.rs
    mkdir src/protection/disposal
    cp "$here/suspension.rs" src/protection/disposal/
    echo 'pub mod suspension;' >> src/protection/disposal.rs
    mkdir src/bin
    echo 'fn main() { camilladsp::protection::disposal::suspension::run() }' > src/bin/suspension.rs
    cargo build --frozen --bin suspension --features serde_json/float_roundtrip
    cargo clippy --frozen --bin suspension --features serde_json/float_roundtrip -- -D warnings
)
python3 -B "$here/suspension.py" "$out/target/debug/suspension" > "$out/rows.ndjson"
if [ -e "$here/capture/suspension.ndjson.xz" ]; then
    xz -dc "$here/capture/suspension.ndjson.xz" | cmp - "$out/rows.ndjson"
fi
wc -l "$out/rows.ndjson"

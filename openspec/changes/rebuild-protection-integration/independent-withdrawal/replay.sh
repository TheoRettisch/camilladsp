#!/bin/bash
# Run from the DSP root. All compiled probes live in one disposable export.
set -euo pipefail
unset PYTHONOPTIMIZE LONG_FIXTURE PARK_PROCESSING PARK_POOL DETACH_PROCESSING
here=$(realpath "$(dirname "$0")")
old=$(realpath "$here/../phase-1-b")
sha256sum --quiet -c "$here/inputs.sha256"
sha256sum --quiet -c "$old/disposal.sha256"
if test -e "$here/SHA256SUMS"; then (cd "$here"; sha256sum --quiet -c SHA256SUMS); fi

# This checks the working inputs, exports a5aa111, restores the locked dependencies,
# builds the unmodified comparison and byte-compares all 60 historical rows.
log=$(mktemp)
bash "$old/suspension.sh" | tee "$log"
out=$(sed -n 's/^Private export //p' "$log")
test -d "$out/dsp/src"
export CARGO_TARGET_DIR="$out/target" CARGO_NET_OFFLINE=true CARGO_PROFILE_DEV_DEBUG=0
cd "$out/dsp"
echo 'fn main() { camilladsp::protection::disposal::run() }' > src/bin/disposal.rs
cargo build --frozen --bin disposal --features serde_json/float_roundtrip
cd - >/dev/null
python3 -B "$old/disposal.py" "$out/target/debug/disposal" "$out/old-host.ndjson" > "$out/old.ndjson"
xz -dc "$old/capture/disposal.ndjson.xz" | cmp - "$out/old.ndjson"

(
    cd "$out/dsp"
    patch -F0 -p1 < "$here/worker.patch"
    mkdir src/protection/disposal/suspension
    cp "$here/worker.rs" src/protection/disposal/suspension/
    echo 'pub mod worker;' >> src/protection/disposal/suspension.rs
    echo 'fn main() { camilladsp::protection::disposal::suspension::worker::run() }' > src/bin/worker.rs
    opts=(--frozen --features serde_json/float_roundtrip --bin worker --bin disposal)
    rustfmt --check --edition 2024 src/protection/disposal/suspension/worker.rs
    cargo clippy "${opts[@]}" -- -D warnings
    cargo build --release "${opts[@]}"
)
python3 -B "$here/replay.py" "$out/target/release/disposal" "$out/target/release/worker" \
    "$out/host.ndjson" > "$out/traces.ndjson"
if test -e "$here/traces.ndjson.xz"; then
    xz -dc "$here/traces.ndjson.xz" | cmp - "$out/traces.ndjson"
fi
wc -l "$out"/{rows,old,traces,host}.ndjson

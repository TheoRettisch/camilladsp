#!/bin/bash
# Run from the DSP root. All compilation and patching is in an empty private export.
set -euo pipefail
unset PYTHONOPTIMIZE
export PYTHONDONTWRITEBYTECODE=1 CARGO_NET_OFFLINE=true CARGO_PROFILE_DEV_DEBUG=0
here=$(realpath "$(dirname "$0")")
out=$(realpath "$1")
test -d "$out" && test -z "$(ls -A "$out")" || exit 2
wd=/home/ozie/carmilla/CamillaWatchdog
dir=openspec/changes/rebuild-protection-integration
mkdir "$out"/{dsp,CamillaWatchdog,results}
git archive 1ec4b6bf07c5c0d9b25c032c4ad497a42b79678f | tar -xf - -C "$out/dsp"
git -C "$wd" archive fda9ba496060f65ed801b11d5d0625eca7e643e6 \
    evidence/phase-1-protocol-3 evidence/phase-1-w-protocol-2026-12-17 openspec \
    evidence/phase-1-reconciliation-2026-12-17/README.md \
    evidence/phase-1-dsp-output-admission-2026-12-17.md \
    evidence/phase-1-writer-review-2026-12-17.md | tar -xf - -C "$out/CamillaWatchdog"
tar -xJf "$here/originals.tar.xz" -C "$out/dsp"
cd "$out"
a=dsp/$dir/phase-1-incidents
b=dsp/$dir/protocol-3
old=dsp/$dir/phase-1-exchange
peer=CamillaWatchdog/evidence/phase-1-w-protocol-2026-12-17
for d in "$a" "$b" "$old" "$peer" CamillaWatchdog/evidence/phase-1-protocol-3; do
    (cd "$d" && sha256sum --quiet -c SHA256SUMS)
done
sha256sum --quiet -c "$here/sources.sha256"
export CARGO_TARGET_DIR="$out/target"
# Replay the prior byte comparisons without substituting current rules in their manifests.
(cd "$b" && python3 -c 'from replay import capture, Path; capture(Path.cwd().parents[4])')
cp "$a/probe.rs" dsp/src/protection/
echo 'pub mod probe;' >> dsp/src/protection.rs
mkdir dsp/src/bin
echo 'fn main() -> camilladsp::Res<()> { camilladsp::protection::probe::run() }' > dsp/src/bin/probe.rs
(cd dsp && cargo build --frozen --bin probe)
python3 "$old/exchange.py"
(cd "$b" && python3 -c 'from replay import compare, Path; compare(Path.cwd().parents[4])') > results/historical.txt
cmp receipts.ndjson "$b/receipts.ndjson"
cmp first/dsp.bin "$b/first.bin"
cmp clock/dsp.bin "$b/dsp.bin"
python3 "$old/score.py"
python3 "$peer/replay.py" --out synthetic
for file in commands.ndjson requests.bin observed.ndjson; do
    cmp "$peer/$file" "synthetic/$file"
done
python3 "$peer/check.py" synthetic | cmp - "$peer/finite.ndjson"
diff -qr "$old/results" results

# Apply only to the two disposable endpoints after the last historical comparison.
cp "$here/endpoint.py" "$peer/"
cp "$here/capture.rs" dsp/src/protection/
(cd dsp && patch -p1 < "$here/engine.patch" &&
    cargo build --frozen --bin probe &&
    cargo test --frozen --lib protection::)
python3 "$here/run.py"
python3 "$here/faults.py" > capture/faults.ndjson
python3 "$here/score.py" | tee capture/scores.ndjson
# Host work and build identities are specific to this run.
sha256sum target/debug/probe > capture/binary.sha256
for name in 44100.page 48000.page events.ndjson wire.ndjson.xz faults.ndjson scores.ndjson; do
    cmp "capture/$name" "$here/capture/$name"
done

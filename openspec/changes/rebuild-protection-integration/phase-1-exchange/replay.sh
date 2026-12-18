#!/bin/bash
# From the DSP checkout, pass an empty absolute scratch directory.
set -euo pipefail
unset PYTHONOPTIMIZE
export PYTHONDONTWRITEBYTECODE=1 CARGO_NET_OFFLINE=true
here=$(realpath "$(dirname "$0")")
root=$(git rev-parse --show-toplevel)
cd "$root"
out=$(realpath "$1")
test -d "$out" && test -z "$(ls -A "$out")" || exit 2
rev=1ec4b6bf07c5c0d9b25c032c4ad497a42b79678f
wd=/home/ozie/carmilla/CamillaWatchdog
dir=openspec/changes/rebuild-protection-integration
old=phase-1-protocol-3
new=phase-1-w-protocol-2026-12-17
sha256sum --quiet -c "$here/sources.sha256"
for name in native-integration-decisions.md native-wp0-enforcement.md; do
    prior=$(git -C "$wd" show "4f9a798:openspec/changes/$name" | sha256sum | cut -d" " -f1)
    grep -Fqx "$prior  $wd/openspec/changes/$name" "$dir/phase-1-incidents/sources.sha256"
    grep -Fqx "$prior  openspec/changes/$name" "$wd/evidence/$new/sources.sha256"
done
mkdir -p "$out"/{dsp,CamillaWatchdog/evidence,results}
git archive "$rev" | tar -xf - -C "$out/dsp"
cp Cargo.lock "$out/dsp/"
cp -r "$dir"/{protocol-3,phase-1-incidents} "$out/dsp/$dir/"
cp -r "$wd/evidence/"{"$old","$new"} "$out/CamillaWatchdog/evidence/"
cd "$out"
a=dsp/$dir/phase-1-incidents
b=dsp/$dir/protocol-3
for d in "$a" "$b" CamillaWatchdog/evidence/{"$old","$new"}; do
    (cd "$d" && sha256sum --quiet -c SHA256SUMS)
done
export CARGO_TARGET_DIR="$out/target"
(cd "$b" && python3 -c 'from replay import capture, Path; capture(Path.cwd().parents[4])')
cp "$a/probe.rs" dsp/src/protection/
echo 'pub mod probe;' >> dsp/src/protection.rs
mkdir dsp/src/bin
echo 'fn main() -> camilladsp::Res<()> { camilladsp::protection::probe::run() }' > dsp/src/bin/probe.rs
(cd dsp && cargo build --frozen --bin probe)
python3 "$here/exchange.py"
(cd "$b" && python3 -c 'from replay import compare, Path; compare(Path.cwd().parents[4])') > results/historical.txt
cmp receipts.ndjson "$b/receipts.ndjson"
cmp first/dsp.bin "$b/first.bin"
cmp clock/dsp.bin "$b/dsp.bin"
python3 "$here/score.py"
# W-only reference replay after the independent captures and scoring.
peer=CamillaWatchdog/evidence/$new
python3 "$peer/replay.py" --out synthetic
for file in commands.ndjson requests.bin observed.ndjson; do
    cmp "$peer/$file" "synthetic/$file"
done
python3 "$peer/check.py" synthetic | cmp - "$peer/finite.ndjson"
diff -qr "$here/results" results

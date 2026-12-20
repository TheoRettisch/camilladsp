#!/bin/bash
# From the protected DSP root. Only the lib test target gets the private cfg and IPC.
set -euo pipefail
ipc=../CarmillaIPC
inputs=../CamillaWatchdog/openspec/deferred/native-protection-integration-planning/phase-1/implementation/inputs.json
test "$(git -C "$ipc" rev-parse HEAD)" = 2268d29c877cdde8eb495b05993c0756568b6977
echo "ecf5cc727795e9bd1b9e332684b9a298599ac8ac82a7d8a8c94a1b56f52bbce1  $ipc/src/lib.rs" | sha256sum -c -
export CARGO_TARGET_DIR="$PWD/target/d-peer-build"
cargo build --frozen --manifest-path "$ipc/Cargo.toml" --lib
# Embed only the registration table. No answers, clocks or future schedule.
D_REGISTRATION=$(python3 - "$inputs" <<'PY'
import hashlib, json, sys
data = json.load(open(sys.argv[1]))
assert data["version"] == 1
def tag(v):
    raw = json.dumps(v, separators=(",", ":"), sort_keys=True).encode()
    return str(int.from_bytes(hashlib.sha256(raw).digest()[:8], "little"))
for rate, row in data["rates"].items():
    scope = row["scope"]
    assert int(rate) == scope["profile"] == scope["rate"]
    assert row["binding"] == tag(scope)
    for role, value in row["roles"].items():
        assert value == tag([role, scope, 1])
print(json.dumps(data["rates"], separators=(",", ":")))
PY
)
export D_REGISTRATION
cargo rustc --frozen --lib --profile test --features serde_json/float_roundtrip \
    --message-format=json-render-diagnostics -- --cfg carmilla_peer \
    --extern carmilla_ipc="$CARGO_TARGET_DIR/debug/libcarmilla_ipc.rlib" -D warnings |
    python3 -c 'import json,sys
paths = [a["executable"] for a in map(json.loads, sys.stdin) if a.get("executable")]
path, = paths
print(path)' > target/d-peer.path
ln -sfn "$(cat target/d-peer.path)" target/d-peer
target/d-peer --list | grep '^protection::peer::endpoint: test'

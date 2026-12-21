# Proposal

## Why

During ordinary held pre-release observation the public signal engine applies the accelerated
short-power time constant to retained speaker exposure. Quiet candidates can therefore make a
power trip eligible for reset without any verified time free of drive.

## What Changes

- Separate continuous candidate assessment from retained speaker exposure in both the device-free
  engine and the managed worker. Check both histories through the decisive OPEN block.
- Keep pre-release short detection at τ/2.5. Use normal time constants for speaker exposure,
  preserve both estimates during observable HOLD and apply verified cooling once.
- **BREAKING** Select version 3 for short and long power. Reject incompatible predecessor
  histories under inhibition. Keep tweeter LF at version 2 and other detector versions unchanged.
- Preserve the v1 and v2 comparisons, including the v2 return trip at frame 768. Verify
  uninterrupted detection, interrupted previews and transfer of genuine exposure separately.

## Capabilities

### New Capabilities

- `protection-signal-engine` gains requirements for v3 power history. The
  [integration change](../rebuild-protection-integration/specs/protection-signal-engine/spec.md)
  introduces this capability and is still in progress. Both changes use the same path.

### Modified Capabilities

None in the published spec inventory.

## Impact

The change affects the detector plan, per-speaker power state, recovery snapshots and managed
worker in `src/protection.rs` and `src/protection/`. Consumers of power-enabled plans must agree
on the new algorithm identity. This proposal leaves thresholds, configuration, WebSocket and
playback interfaces, Watchdog authority and physical cooling qualification unchanged.

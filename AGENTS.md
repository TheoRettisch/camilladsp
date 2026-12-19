# Instructions for AI coding agents

CamillaDSP is a cross-platform audio processing engine written in Rust. It captures audio from a
device, runs it through a pipeline of filters, mixers and processors defined in a YAML config, and
plays the result on another device in realtime. A websocket server allows monitoring and control,
and the GUI and other tools rely on it.

This fork serves Carmilla exclusively. Require Watchdog-managed protection on standard ALSA for
every executable playback graph, including inhibited checkout. Reject unprotected and signal-only
playback. Keep the device-free detector, offline validation and useful upstream comparisons.

Keep upstream fixes easy to adopt. Reuse the processing engine, faders, startup barrier and standard
ALSA loop wherever practical. Isolate protection logic and keep changes to upstream files small and
independently reviewable. Leave threaded ALSA source untouched.

## Rust

Write idiomatic Rust. Prefer guarantees the compiler can enforce. Give each mutable fact one
owner, make invalid states unrepresentable where practical and distinguish easily confused units
and IDs. Handle recoverable errors explicitly. Separate decisions from side effects when ordering
or recovery matters. Introduce abstractions only for a demonstrated need.

Before changing public APIs, state transitions, recovery, concurrency or `unsafe` code, read the
relevant sections of the [Rust guide](RUST-GUIDE.md). For audio callbacks and per-chunk work,
read [Real-time processing](RUST-GUIDE.md#real-time-processing).

## Project layout

- `src/filters/`, `src/processors/`, `src/mixer.rs`: the DSP.
- `src/protection.rs` and `src/protection/` implement the device-free signal engine.
- `src/*_backend/`: audio backends. `src/utils/`: shared helpers for resampling, sample format
  conversion, timing and rate adjust. Check these before backend-specific code.
- `camilladsp-schema/`: config types, validation and the websocket protocol. It is a separate crate,
  also used by the GUI.
- User docs: `README.md` in the root, and the backend pages, `websocket.md` and the other
  documents in `docs/`. The changelog is `CHANGELOG.md`.
- Add websocket commands in `ws_protocol!` in `camilladsp-schema/src/protocol.rs`. Edit surrounding
  text in `camilladsp-schema/tests/ws_template.md.j2`. Regenerate `docs/websocket.md` and
  `docs/websocket_schema.json` with
  `UPDATE_DOCS=1 cargo test -p camilladsp-schema --features utoipa --test ws_docs`.

## Scope

- Make the smallest complete change that addresses the task.
- Fix problems where they originate, not with a workaround where they show up. If the root cause is
  out of scope, point it out instead of working around it.
- Do not add new infrastructure without asking first. That includes test directories and harnesses,
  CI jobs, dependencies and example configs.
- Add a benchmark only when it brings real value, for example when the change is about performance
  and the numbers decide between options. Most changes do not need one.
- Before finishing, go through the diff and ask for each part: is this needed, can it be simpler?
  Repeat until cutting more would remove something of real value.

## Breaking changes

The owner has approved mandatory managed playback, including rejection of unsupported graphs and
backends and removal of independent protection reset. General-purpose playback compatibility is
out of scope. Preserve upstream interfaces and processing behaviour outside the approved changes.

- Do not rename, restructure or change existing behaviour just because the result would be nicer or
  more consistent.
- Prefer compatible defaults for optional properties. No omission or default may weaken protection.
- Agree on further breaking changes with the user first, subject to the Rust API exception below.

### Carmilla protection API exception

The new Carmilla protection API is under active development and has no external consumers yet.
Breaking changes to protection-specific Rust APIs are permitted without prior approval.
Prefer correctness, type safety and clear ownership over preserving provisional interfaces.
Do not introduce compatibility wrappers or deprecated aliases solely to preserve these interfaces.

This exception does not extend to upstream CamillaDSP APIs, configuration formats, WebSocket
protocols or ordinary processing behaviour. Protection safety requirements and reviewed detector
semantics remain binding.

Revisit this exception when the protection API acquires external consumers or an agreed stable
contract.

## Code

- Read the surrounding code first and match it: structure, naming, comment density, idiom.
- Use the shared helpers in `src/utils/` for common fixes to rate adjust, buffer levels, pause and
  stall handling. Document device API quirks where they occur. Keep the hooks for protected PCM
  submission and consumption in standard ALSA. Reject unsupported playback before activation
  without fallback.
- Keep allocation, deallocation and locks out of per-chunk filter, processor, mixer and detector
  paths. Prepare buffers at construction or during configuration updates off the audio path.
- In ordinary DSP, run setup and coefficient math in `f64`, process in `CamillaFloat` and use
  `f32` for reported levels and spectrum. Convert finished values to `CamillaFloat` once when
  storing them for per-sample use. Use `ToCamillaFloat` and `ToF32` instead of `as` casts.
  See `src/filters/biquad.rs`.
- Avoid checks for unrealistic sample magnitudes in ordinary DSP. Preserve explicit numerical
  contracts for algorithms that require different precision or fault detection.
- Keep public config types and validation in `camilladsp-schema`. Use `Option<T>` with
  `#[serde(default)]` for optional fields, omit `skip_serializing_if` and resolve defaults in
  getters on the parameters struct.

## Carmilla protection

Before changing protection, graph admission or playback transitions, read the
[Carmilla rules](RUST-GUIDE.md#carmilla-protection) and the affected specification.

- Require exactly one enabled final guard after all processing and gains. Check the resolved graph
  on every load, edit, restart and recovery. Reject invalid edits without replacing the installed
  graph. Stop never permits a downgrade.
- Keep detector arithmetic in `f64` even in a `camillafloat_f32` build. Preserve shape, non-finite
  and numerical fault checks on every lane, including lanes without a configured target.
- CamillaDSP contains hazards locally and reports evidence. Require complete assessment of every
  output, verified conversion and authorisation of the exact immutable PCM before submitting signal.
  Keep deployment and hardware policy outside the signal engine.
- Start every run held. Only Watchdog issues HOLD, OBSERVE, OPEN and RESET. Detector readiness
  grants no release. Loss of authority or RESET leaves output held until a fresh valid OPEN.
  Preserve WebSocket configuration, volume and mute controls and read-only protection diagnostics.
  Never add a WebSocket protection command.

## Tests and validation

Add or extend tests only for meaningful regression protection. Use representative inputs and
consequential boundaries, including numerical faults, failure and recovery where relevant. Check
critical state transitions across event sequences. Use the existing `#[cfg(test)] mod tests` at
the bottom of the source file. Do not add a `tests/` directory, separate test file or harness.
The existing `camilladsp-schema/tests/ws_docs.rs` checks the generated websocket files.

Use focused checks during development. For final Rust validation, run these in order and stop at
the first failure. Include the schema crate with `--workspace`.

```sh
cargo fmt --all
cargo clippy --workspace --all-targets --all-features
cargo test --workspace
```

Run the [applicable CI checks](RUST-GUIDE.md#verify-the-change) as well. Sample arithmetic changes
require tests and Clippy with `RUSTFLAGS="--cfg camillafloat_f32"`. Report results and gaps.

## Docs

- Follow the style and length of the surrounding docs, both in the Markdown files and in the doc
  comments in the code.
- A new parameter gets a line in the parameter list of its README section. Add a short paragraph
  only when the behaviour needs explaining.
- Do not reword existing docs unless they are wrong.
- Keep verification caveats out of user docs. Report gaps to the user.
- Wrap Markdown prose at around 100 columns.
- Changelog entries are one short line per change, under the version the change targets, or under
  an `Unreleased` heading if that is not decided yet.

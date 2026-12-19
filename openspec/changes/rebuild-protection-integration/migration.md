# DSP 2.1 · paired v5 migration inventory

17 December 2026 · [Graph checks and revisions](graph-validation.md) ·
[WP0 catalog](../../../../CamillaWatchdog/openspec/changes/native-wp0-binding.md#catalog-and-clients)

This is the DSP return for owner review. Keep all installed pins. The two adapted graphs are
offline validation inputs only. There is no new catalog, approval, client package or deployable
configuration. Paths below are relative to the named repository or retained extraction.

## Inputs and comparison

Read `CarmillaBackend/.n100/p0-recovery-20261213/installed/etc/camilladsp`, including the inactive
entry. The [recovery inventory](../../../../CarmillaBackend/old/evidence/p0-buildroot-recovery-2026-12-13/inventory.json)
has SHA-256 `0fea4690370b3e61345e67eb688ffd5fece5b0767e1ea42df4f1f7e358ab5786`.
`protection-identities.json` lines 3–152 and 153–310 bind the raw graph, per-destination
requirements, profile and semantic hashes. Old identity prefixes below refer to that catalog.

| Input | YAML / semantic / profile / route | Expected → observed offline |
|---|---|---|
| `prepared-44100.yml` lines 3–399 | `899e3937 / 2e4ea0e2 / 697aec9f / e365aceb` | Four F64_LE Raw filters → four, every decoded word matched. Frozen 88,200 frames → 88,320 at the first whole block. |
| `prepared-48000.yml` lines 3–387 | `bd63a2db / a9bc9fb3 / 22500810 / 3af6703d` | Four order-4 Linkwitz-Riley BiquadCombo filters → accepted, zero FIR files. Frozen 96,000 → 96,000 frames. |

Both originals fail first at `devices.silence_timeout`, line 8 column 3. Both transformed
documents validate with the managed preview and fail at `protection` in the live loader.
The ordinary portions validate separately. Both return Main then Aux1–4 settings in
(ms, dB) of `(400,0) (150,12) (150,6) (150,0) (150,0)`. No samples were processed.

## Graph and generator changes

Use [beta 3 changes](../../../CHANGELOG_5.0_details.md#config-changes-breaking),
`camilladsp-schema/src/config/mod.rs` lines 792–891 and `fader.rs` in the same crate, lines 38–96.
The following rows apply to both rates unless marked otherwise.

| Owner and input | v5 mapping | Still to verify |
|---|---|---|
| DSP + Buildroot, devices 3–33 | `silence_timeout` → `silence_timeout_s` (null gives 0), `rate_measure_interval` → `rate_measure_interval_s` (1 s), `volume_ramp_time` → `volume_ramp_time_ms` (null gives 400), `volume_limit` 0 dB. Keep `queuelimit` null (4), `stop_on_rate_change` true. | Compare resolved values in the export and at every startup, edit and restart. |
| Controller + Buildroot, clock | `adjust_period` null resolves to **10 s** at `591af6d:src/config/mod.rs:849–851`. v5 defaults to **2 s**. Set `adjust_interval_s` explicitly to 10 for this comparison. Keep adjustment off, no resampler, nominal capture rate, 256-frame chunk, 768 target. | Test the real locked D624, capture-first timer `hw:D624,0,1` and zero shift. Separately requalify any adjusted-clock template against v5 rate control. |
| Buildroot + ingress, ALSA | DSP input `hw:Loopback,1,1` four S32_LE, output `hw:D624,0` 24 S24_3_LE. Retain the external 48 kHz stereo optical source and guard. | Verify period/capacity in frames on open. Expect 128/1024 DSP input, 128/32768 aggregate writer, 128/4096 MOTU timing capture and playback. Compare negotiated clocks, triggers and ring evidence independently. |
| DSP + routing owner, mixers 34–119 and pipeline 311–399 / 299–387 | Keep `music_gain` then `music_duck` on 0/1, `optical_trim` on 2/3. `music_and_optical_to_stereo` uses linear 0.1 music + 0.05 optical per side. `stereo_to_active_front_sub` maps L/R to 0/1 and 2/3, half each to 4. | Verify all four capture dependencies, masks, gains and isolation including silent lanes 5–23. Compare impulses through each branch. |
| DSP + CarControl, filters from line 120 | Four Volume `ramp_time` → `ramp_time_ms` (150). Aux1 `sub_level` +12 dB after linear `sub_trim` 0.25, Aux2 `music_gain` +6, Aux3 `music_duck` and Aux4 `optical_trim` 0. Retain `tweeter_trim_l/r` and `mid_trim_l/r`. | Require identical settings on every use of a fader. Check cold first sample, ceilings, mute, unmute, interruptions, reversals and applied gain history through mixer replacement. |
| DSP, time alignment and crossover | `tweeter_delay_l/r`, `mid_delay_l/r` and `sub_delay` change `unit` → `delay_unit` (0 ms, subsample null). Retain `mid_hp` and `sub_lp` at 80 Hz, `mid_lp` and `tweeter_hp` at 3 kHz on R48. R44 Raw filters at 166–175, 206–225 and 233–242 use those names, respectively 4096/4096 and 256/256 taps, zero skip, full file. | Check sample offsets, impulse response, phase and arithmetic against each unguarded v5 graph and its v4 reference. Raw `coefficients_sha256` has no upstream field. Verify bytes before parsing, bind decoded taps, format and offsets to the prepared cache and reject a swapped file. |
| DSP + Watchdog, processors 264–310 / 252–298 | Move `processors.protection` of type `Protection` to top-level `protection` with `name` protection, `channels` 24, explicit `mode` Managed and the same `parameters` signals, destinations and policies. Retain one final Processor reference. | Require all-lane numerical coverage. Match high_l/r → tw_l/r on 0/1, door_l/r → mid_l/r on 2/3, bass → sub_a/b on 4. Independently reject missing required kinds or remapping. |
| Watchdog + deployment, profile | Both entries require `hf_peak` −0.5 dBFS and `hf_freeze` on both tweeters only. Preserve frozen floor −70 dBFS, crest tolerance 0.25 dB, quantum 0.05 dB and hold 2 s. Other destinations have empty required kinds. Use corrected revision, peak/frozen v1. | Keep `routing_sha256` and `activity.silence_dbfs` (−70) with the reviewed input for later route and forwarded activity binding. Neither is detector configuration. Verify separate power/LF v2 fixtures. Never infer activity or a hardware route from a detector floor. |

The old profile's `qualification_frames` is a raw duration. At 44.1 kHz 344 complete blocks
cover only 88,064 frames. The 345th completes the requirement, excluding the zero-credit
baseline. At 48 kHz this takes 375 blocks. Neither interval can release a hold.

For other templates audit `Limiter` → `Clipper`, `FivePointPeq` → `NPointPeq` with ordered
rising-frequency `bands` (low shelf, peaks, high shelf), required RACE `delay_unit`, Compressor
and NoiseGate `attack_unit` and `release_unit` in seconds, and LookaheadLimiter `unit` split
into those two fields. These conversions were absent from the retained pair.

## Client changes

The ordinary contract is [protocol.rs](../../../camilladsp-schema/src/protocol.rs) lines
343–365, 429–447, 472–540, 750–866 and 878–957. Use the generated
[JSON schema](../../../docs/websocket_schema.json) at SHA-256
`65ae9f320b29020c770f48dcdf7aeb6669b8c00e3de905a9bc5d750a554001fe`. Verify version,
role and recipient before mutation. For example, send
`{"command":"SetFaderVolume","fader":1,"value":-12}`. Require the exact flat `reply`,
`result` equal to `Ok` and the specified typed value where required. Check the returned
`[index,dB]` for `GetFaderVolume`. Reject quoted commands, positional arguments, unknown
fields, wrong index, malformed success, stale connection or oversized or incomplete messages.
Keep strict UTF-8 and fragmentation bounds. Never automatically repeat an uncertain mutation.

| Owner and caller | Required change and decisive check |
|---|---|
| Watchdog, `camilladsp_watchdog.py` 1521–1523, 11047–11075, 13077–13122, 13192, 13563–13582, 14882–15005, 15288 onward | Port grouped client connection/version, state/stop reason, file path, active configuration, `/devices`, clip, Main, emergency mute, capture rate, adjustment, buffer and load. `GetConfig` and `GetConfigJson` return YAML and JSON strings. `GetConfigValue` takes `value`, `SetConfigValue` takes `pointer` and `value`. Preserve ordered baselines and timeouts. Disable one diagnostic and prove no call. A disabled `GetBufferLevel` zero cannot replace independently measured occupancy. |
| Watchdog raw socket, same file 640–643, 5117–5135, 12196–12273 | Retire fast `GetProtectionStatus`, `SetProtectionContext` and `ResetProtection` only in a matched successor. One private native Watchdog owner commands managed protection. Reject all WebSocket protection commands, including reset. No polling, delegated reads or snapshot fallback. Verify stale owners, gaps and old envelopes fail closed. Keep installed timing in force. |
| Controller, `carmilla_controller/fixed_graph.py` 33–38, 95–116, 147–156, 250–254, `graph_transaction.py` 1264, 2655–2656, `mpd_mute.py` 220–257 | Replace raw status and profile comparisons with matched selection evidence. Preserve inhibited serialization, exact recipient and post-reconnect identity. Remove alternate Stop on Manager-owned images. Replace raw GetMute sampling with source-stamped applied Main projection under the agreed acquisition rules. Test replaced target, stale mute and both original 25 ms cuts. |
| Controller + Backend Manager, `finite_backend.py` 185–245 and `silent_backend.py` 101–110, 256–285, Backend `carmilla-backend/src/silent/evidence.rs` | Update remapped catalogs, clocks, proof and observation checks. Each reader needs independent read-only history solely during inhibited checkout. Verify either reader missing, late or overwritten denies checkout. Neither can command protection. |
| Backend, `carmilla-backend/src/retirement.rs` 272–341, `bench/manager_incumbent.py` 97 | Replace masked six-byte quoted Stop and 12-byte packet with tagged `{"command":"Stop"}` (18 bytes, 24 masked), update packet type, buffer and fixtures. Retain exact peer and single send. Treat short delivery as unresolved. Check flat reply and independent retirement separately. |
| Backend diagnostic paths, `bench/p0_applied_state.py` 127–128, 236–316, `free_dsp.py` 323, 425–426, `check_live_dsp.py` 125–131, 407 | Preserve P0 applied-gain and legacy status decoders for historical replays. Rebind active tools to verified ordered gain history. Exercise missed interruptions, overrun and absent extension. |
| CarControl, `linux-agent/car-control.py` 1534–1558, 2059–2099, 2203–2233, installed `etc/car-control/config.toml` 18–30 | Port grouped state, SetVolume, SetMute and SetFaderVolume for Aux1. Preserve desired mute, Main −80…0, sub −24…+12 dB, cold cap −20 and fallback −30. Retain permission before automatic restore and again before unmute. Require current connection, binding and intent at application. Test a new veto after the last check. |
| CarControl + Buildroot, `scripts/test-audio-recovery-contract.py` 298–335, 590–628 | Migrate the live permission check from the legacy snapshot to a reviewed read-only versioned check. Verify fresh Main, sub and mute readback plus actual application behind hold. The mock's −12/+3.5/unmute ordering and values alone cannot establish that. Reject wrong Aux index, stale permission and a replacement connection. |
| audioGuard, `bench/run_mvp_appliance.py` 44–46, 82, 150, 207, 249–262 | Port raw calls and saved state, config/path, fader and restoration checks. Verify exact restored graph, all controls and guarded optical isolation on error. Keep these bench-only. |
| Watchdog tools and DSP examples | Audit `tools/audio_calibration.py` 115–119, `protection_measurement_g6_target.py` 216–282, `protection_measurement_s3.py` 289, `protection_measurement_run.py` 1387–1394, target, capture, preparation and fault injectors, `watchdog_process_loss.py` 1062–1075, `audio_latency_stimulus.py` 391–435 and `runtime_import_smoke.py` 412, 491–545. Keep v5 `testscripts/wscommand.py` and `testscripts/e2e/test_config_commands.py` on tagged ordinary requests. Test stopped state, malformed status, unavailable extension and forbidden mutation. |

**Readback gap.** `src/websocket_server/mod.rs` 1027–1045, 1085–1100 and 1116–1166 plus
`src/lib.rs` 429, 471 and 486–497 read control targets and mute state. A setter ACK or
GetFaders cannot attest the first sample, ramp completion or a reversal. CarControl owns
intent. Preserve the staged Controller `qualification/mpd_preparation/patches/car-control-agent/0003-export-live-user-mute.patch`
lines 13–49 and check the effective agent (SHA-256 `75535292…`). DSP still owes applied Main
evidence. A future diagnostic snapshot grants no opening, content or amplifier authority.

## Packaging and outstanding owner checks

* Buildroot `package/python-camilladsp/{Config.in,python-camilladsp.mk,python-camilladsp.hash}`
  pins 4.0.0, source `034d3c10…`. The extraction's Python 3.14 site-packages metadata
  confirms camilladsp 4.0.0, websocket-client 1.9.0 and PyYAML 6.0.3. CarControl and
  Watchdog packages both depend on this client (their `.mk` files, line 11). Rebuild both
  with one reviewed v5-compatible pin and transport/parser dependencies including SSL.
  No replacement version has been verified. Exercise grouped methods and raw clients against
  the paired schema. Inspect installed bytecode, native frames, scripts, maintenance hooks,
  here-documents and observed external connections before cutover. Unknown clients block it.
* `package/camilladsp/camilladsp.mk` lines 7–52 and `camilladsp.hash` lines 1–7 pin
  `591af6d6546d4ec18bd4c331f66bfc4f0631bde5`, archive `976d9a98…`. The retained executable
  `3bbedb01…` includes the endpoint delta described in WP0. Signed H4/M2 `090855e`,
  integration `3e53129` and corrected detector `94de654` remain separate populations.
  Recheck release flags, source identity without Git, host-pkgconf, ALSA and cross sysroot.
  Fix `LICENSE_GLPv3.txt` → `LICENSE_GPLv3.txt` when packaging beta 3 (same content).
* DSP `Cargo.toml` lines 1–107 and `camilladsp-schema/Cargo.toml` lines 1–61 use lockstep
  5.0.0-beta.3, edition 2024, Rust ≥1.95. Supply a reviewed workspace lock, vendor both crates
  and transitive dependencies, hash the target archive and executable. The ignored host lock
  is only for reproduction. `camillalib` → `camilladsp`, `PrcFmt` → `CamillaFloat`.
  Remove obsolete `websocket`, `asio-backend` and `32bit` flags. WebSocket is built in.
  Require standard ALSA and explicit managed protection for both graphs. Use f64 for the
  proposed pair. Distinguish diagnostic, secure WebSocket and `camillafloat_f32` builds.
  Verify rejection of threaded and other unsupported playback before activation.
* Buildroot's `board/lattepanda/mu/rootfs-overlay/etc/camilladsp/fixed-48k.yml` 38–100,
  269–276, `scripts/protection_artifacts.py` 139–166 and `scripts/profile_reselection/`
  `prepare-managed-clock.py` 98–123, `stage.py` 81–144 and `stage-ordered-watch.py` 249–335
  have separate factory and pair assumptions. Update the generators, old export CLI, launch
  check (`usr/libexec/camilladsp-supervisor.sh` 170–174, 212–263) and destination rebuild
  selector together. Watchdog `tools/camilla_config_identity.py` 35–79, 134–160 and
  `camilladsp_watchdog.py` 1347 must independently verify a new normalized graph, algorithm,
  plan, FIRs, routing and actual installed identity. Reject duplicates, aliases, wrong types,
  stale/mixed assets and oversized inputs. Do not enroll live digests.
* Check [managed admission](tasks.md#4-require-managed-protection-for-every-playback-graph)
  on every install, edit and restart, including after Stop. The earlier unguarded v5 comparisons
  are offline references only. Verify each new run starts held without inherited permission.
* Rehearse a matched inhibited rollback of the complete set. Keep the two-rate comparison,
  hardware clock, six-rate work, image selection and deployment gates independent. Next ask
  each owner to reproduce the ordinary tagged readback and reject one mismatched identity on
  an offline matched bundle. Task 2.1 remains open for reconciliation and the unobserved clients.

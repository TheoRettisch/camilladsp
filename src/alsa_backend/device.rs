// CamillaDSP - A flexible tool for processing audio
// Copyright (C) 2026 Henrik Enquist
//
// This file is part of CamillaDSP.
//
// CamillaDSP is free software; you can redistribute it and/or modify it
// under the terms of either:
//
// a) the GNU General Public License version 3,
//    or
// b) the Mozilla Public License Version 2.0.
//
// You should have received copies of the GNU General Public License and the
// Mozilla Public License along with this program. If not, see
// <https://www.gnu.org/licenses/> and <https://www.mozilla.org/MPL/2.0/>.

extern crate alsa;
extern crate nix;
use crate::audiochunk::ChunkStats;
use crate::audiodevice::*;
use crate::config::{AlsaSampleFormat, Resampler};
use crate::utils::conversions::{buffer_to_chunk_rawbytes, chunk_to_buffer_rawbytes};
use crate::utils::countertimer;
use alsa::ctl::{Ctl, ElemId, ElemIface, ElemType, ElemValue};
use alsa::hctl::{Elem, HCtl};
use alsa::pcm::{Access, Format, Frames, HwParams};
use alsa::poll::Descriptors;
use alsa::{Direction, PCM, ValueOr};
use alsa_sys;
use audio_thread_priority::{
    demote_current_thread_from_real_time, promote_current_thread_to_real_time,
};
use crossbeam_channel;
use nix::errno::Errno;
use parking_lot::{Mutex, RwLock, RwLockUpgradableReadGuard};
use std::ffi::CString;
use std::fmt::Debug;
use std::sync::LazyLock;
use std::sync::{Arc, Barrier};
use std::thread;
use std::time::Instant;

use crate::CommandMessage;
use crate::PrcFmt;
use crate::ProcessingState;
use crate::Res;
use crate::StatusMessage;
use crate::alsa_backend::buffermanager::{
    CaptureBufferManager, DeviceBufferManager, PlaybackBufferManager,
};
use crate::alsa_backend::utils::{
    CaptureElements, CaptureParams, CaptureResult, ElemData, FileDescriptors, PlaybackParams,
    find_elem, list_channels_as_text, list_device_names, list_formats_as_text,
    list_samplerates_as_text, pick_preferred_format, process_events, recover_suspended_pcm,
    state_desc, sync_linked_controls,
};
use crate::utils::rate_controller::PIRateController;
use crate::utils::resampling::{ChunkResampler, new_resampler, resampler_is_async};
use crate::{CaptureStatus, PlaybackStatus, ProcessingParameters};

static ALSA_MUTEX: LazyLock<Mutex<()>> = LazyLock::new(|| Mutex::new(()));

pub struct AlsaPlaybackDevice {
    pub protection: Arc<crate::protection::Shared>,
    pub devname: String,
    pub samplerate: usize,
    pub chunksize: usize,
    pub channels: usize,
    pub sample_format: Option<AlsaSampleFormat>,
    pub target_level: usize,
    pub adjust_period: f32,
    pub enable_rate_adjust: bool,
}

pub struct AlsaCaptureDevice {
    pub devname: String,
    pub samplerate: usize,
    pub capture_samplerate: usize,
    pub resampler_config: Option<Resampler>,
    pub chunksize: usize,
    pub channels: usize,
    pub sample_format: Option<AlsaSampleFormat>,
    pub silence_threshold: PrcFmt,
    pub silence_timeout: PrcFmt,
    pub stop_on_rate_change: bool,
    pub rate_measure_interval: f32,
    pub stop_on_inactive: bool,
    pub link_volume_control: Option<String>,
    pub link_mute_control: Option<String>,
}

struct CaptureChannels {
    audio: crossbeam_channel::Sender<AudioMessage>,
    status: crossbeam_channel::Sender<StatusMessage>,
    command: crossbeam_channel::Receiver<CommandMessage>,
}

struct PlaybackChannels {
    audio: crossbeam_channel::Receiver<AudioMessage>,
    status: crossbeam_channel::Sender<StatusMessage>,
}

#[derive(Debug)]
enum PlaybackResult {
    Normal,
    Stalled,
    Discarded,
}

/// The PCM operations of protected playback and its recovery. ALSA is the
/// only production implementation; tests script operation results through it.
trait PlaybackPcm {
    fn state_raw(&self) -> i32;

    fn state(&self) -> alsa::Result<alsa::pcm::State> {
        // PCM::state() panics when an unplugged device returns a negative errno.
        let raw = self.state_raw();
        if raw < 0 {
            return Err(alsa::Error::new("snd_pcm_state", raw.saturating_neg()));
        }
        alsa::pcm::State::all()
            .iter()
            .copied()
            .find(|state| *state as i32 == raw)
            .ok_or_else(|| alsa::Error::unsupported("snd_pcm_state"))
    }

    fn pause(&self, pause: bool) -> alsa::Result<()>;
    fn wait(&self, timeout_ms: u32) -> alsa::Result<bool>;
    fn writei(&self, buffer: &[u8]) -> alsa::Result<usize>;
    fn avail(&self) -> alsa::Result<Frames>;
    fn drop(&self) -> alsa::Result<()>;
    fn prepare(&self) -> alsa::Result<()>;
}

struct AlsaPlayback<'a> {
    pcm: &'a alsa::PCM,
    io: &'a alsa::pcm::IO<'a, u8>,
}

impl PlaybackPcm for AlsaPlayback<'_> {
    fn state_raw(&self) -> i32 {
        self.pcm.state_raw()
    }

    fn pause(&self, pause: bool) -> alsa::Result<()> {
        self.pcm.pause(pause)
    }

    fn wait(&self, timeout_ms: u32) -> alsa::Result<bool> {
        self.pcm.wait(Some(timeout_ms))
    }

    fn writei(&self, buffer: &[u8]) -> alsa::Result<usize> {
        self.io.writei(buffer)
    }

    fn avail(&self) -> alsa::Result<Frames> {
        self.pcm.avail()
    }

    fn drop(&self) -> alsa::Result<()> {
        self.pcm.drop()
    }

    fn prepare(&self) -> alsa::Result<()> {
        self.pcm.prepare()
    }
}

/// Flush retired or unadmitted audio without ending the DSP process. Only an
/// actual PCM failure is a PlaybackError; the processing owner keeps its latch.
fn flush_protected_playback(pcmdevice: &impl PlaybackPcm, channels: &PlaybackChannels) -> bool {
    if let Err(err) = pcmdevice.drop().and_then(|_| pcmdevice.prepare()) {
        let _ = channels
            .status
            .send(StatusMessage::PlaybackError(err.to_string()));
        return false;
    }
    true
}

/// ALSA reports XRUN/suspension as EPIPE/ESTRPIPE from a later wait, write or
/// availability read, even after a RUNNING state check. Apply the same discard
/// policy as an observed XRUN/Suspended state. Frames already written stay
/// accounted to the old backend, which the owner retires before recovery.
fn discard_on_discontinuity(operation: &str, err: alsa::Error) -> Res<PlaybackResult> {
    if !matches!(Errno::from_raw(err.errno()), Errno::EPIPE | Errno::ESTRPIPE) {
        return Err(Box::new(err));
    }
    warn!("PB: discontinuity reported by {operation}, retiring the playback backend: {err}");
    Ok(PlaybackResult::Discarded)
}

/// Play only the remaining contiguous range of a protected chunk. A PCM
/// discontinuity returns to the owner for retirement before recovery; no retry
/// may replay an old stream's buffer into a freshly prepared ring.
/// `queued_frames` is the audio already waiting behind this chunk.
#[allow(clippy::too_many_arguments)]
fn play_buffer(
    mut buffer: &mut [u8],
    pcmdevice: &impl PlaybackPcm,
    millis_per_frame: f32,
    bytes_per_frame: usize,
    buf_manager: &PlaybackBufferManager,
    queued_frames: Frames,
    protection: &crate::protection::Stamp,
    progress: &mut crate::protection::playback::Playback,
) -> Res<PlaybackResult> {
    if !progress.accepts(protection) {
        return Ok(PlaybackResult::Discarded);
    }
    match pcmdevice.state()? {
        alsa::pcm::State::Prepared if progress.permits_prepared() => {
            // The first write of a fresh backend starts the empty ring
            // (start threshold 1). Audio that queued behind this chunk while
            // the backend recovered already counts toward the target delay,
            // so sleep only for the rest. Every queued chunk keeps its stamp
            // and is still checked at its own write.
            buf_manager.sleep_for_target_delay(millis_per_frame, queued_frames);
        }
        alsa::pcm::State::Paused => pcmdevice.pause(false)?,
        alsa::pcm::State::Running => {}
        _ => return Ok(PlaybackResult::Discarded),
    }
    let size = buf_manager.data().buffersize() as u64;
    let write_begin = crate::protection::monotonic_ns();
    for _ in 0..100 {
        let remaining = buffer.len() / bytes_per_frame;
        let timeout = (2.0 * millis_per_frame * remaining as f32) as u32;
        match pcmdevice.wait(timeout) {
            Ok(true) => {}
            Ok(false) => return Ok(PlaybackResult::Stalled),
            Err(err) => return discard_on_discontinuity("wait", err),
        }
        if !protection.is_stream_current() {
            return Ok(PlaybackResult::Discarded);
        }
        if !protection.is_current() {
            // A policy reset preserves write accounting. Old-reset candidates
            // become same-length zeros, including a not-yet-written suffix.
            buffer.fill(0);
        }
        match pcmdevice.writei(buffer) {
            Ok(frames) => {
                progress
                    .written(frames, remaining)
                    .map_err(DeviceError::new)?;
                buffer = &mut buffer[frames * bytes_per_frame..];
            }
            Err(err) if Errno::from_raw(err.errno()) == Errno::EAGAIN => continue,
            Err(err) => return discard_on_discontinuity("write", err),
        }
        // Positive writes are accounted before state/availability or logging.
        // Observe only RUNNING around the hardware-synchronized avail read.
        if pcmdevice.state()? != alsa::pcm::State::Running {
            return Ok(PlaybackResult::Discarded);
        }
        let begin = crate::protection::monotonic_ns();
        let available = match pcmdevice.avail() {
            Ok(available) => available,
            Err(err) => return discard_on_discontinuity("availability read", err),
        };
        let end = crate::protection::monotonic_ns();
        if pcmdevice.state()? != alsa::pcm::State::Running {
            return Ok(PlaybackResult::Discarded);
        }
        progress
            .observe(size, available, begin, end)
            .map_err(DeviceError::new)?;
        if buffer.is_empty() {
            progress.completed(protection, write_begin, crate::protection::monotonic_ns());
            return Ok(if protection.is_stream_current() {
                PlaybackResult::Normal
            } else {
                PlaybackResult::Discarded
            });
        }
    }
    Err(DeviceError::new("Aborting playback after too many write attempts").into())
}

/// Capture a buffer.
#[allow(clippy::too_many_arguments)]
fn capture_buffer(
    mut buffer: &mut [u8],
    pcmdevice: &alsa::PCM,
    io: &alsa::pcm::IO<u8>,
    frames_to_read: usize,
    fds: &mut FileDescriptors,
    ctl: &Option<Ctl>,
    hctl: &Option<HCtl>,
    elems: &CaptureElements,
    status_channel: &crossbeam_channel::Sender<StatusMessage>,
    params: &mut CaptureParams,
    processing_params: &Arc<ProcessingParameters>,
) -> Res<CaptureResult> {
    let capture_state = pcmdevice.state_raw();
    if capture_state == alsa_sys::SND_PCM_STATE_XRUN as i32 {
        warn!("Prepare capture device");
        pcmdevice.prepare()?;
    } else if capture_state == alsa_sys::SND_PCM_STATE_SUSPENDED as i32 {
        recover_suspended_pcm(pcmdevice, "Capture")?;
        if pcmdevice.state_raw() != alsa_sys::SND_PCM_STATE_RUNNING as i32 {
            pcmdevice.start()?;
        }
    } else if capture_state < 0 {
        // This should never happen but sometimes does anyway,
        // for example if a USB device is unplugged.
        let nixerr = Errno::from_raw(-capture_state);
        error!(
            "Alsa snd_pcm_state() of capture device returned an unexpected error: {capture_state}"
        );
        return Err(Box::new(nixerr));
    } else if capture_state != alsa_sys::SND_PCM_STATE_RUNNING as i32 {
        debug!(
            "Starting capture from state: {}",
            state_desc(capture_state as u32)
        );
        pcmdevice.start()?;
    }
    let millis_per_chunk = 1000 * frames_to_read / params.samplerate;

    loop {
        let mut timeout_millis = 8 * millis_per_chunk as u32;
        if timeout_millis < 20 {
            timeout_millis = 20;
        }
        let start = if log_enabled!(log::Level::Trace) {
            Some(Instant::now())
        } else {
            None
        };
        trace!("Capture pcmdevice.wait with timeout {timeout_millis} ms");
        loop {
            match fds.wait(timeout_millis as i32) {
                Ok(pollresult) => {
                    if pollresult.poll_res == 0 {
                        trace!("Wait timed out, capture device takes too long to capture frames");
                        return Ok(CaptureResult::Stalled);
                    }
                    if pollresult.ctl {
                        trace!("Got a control event");
                        if let Some(c) = ctl {
                            let event_result =
                                process_events(c, elems, status_channel, params, processing_params);
                            match event_result {
                                CaptureResult::Done => return Ok(event_result),
                                CaptureResult::Stalled => debug!("Capture device is stalled"),
                                CaptureResult::Normal => {}
                            };
                        }
                        if let Some(h) = hctl {
                            let ev = h.handle_events().unwrap();
                            trace!("hctl handle events {ev}");
                        }
                    }
                    if pollresult.pcm {
                        trace!("Capture waited for {:?}", start.map(|s| s.elapsed()));
                        break;
                    }
                }
                Err(err) => match Errno::from_raw(err.errno()) {
                    Errno::EPIPE => {
                        warn!("Capture: wait overrun, trying to recover. Error: {err}");
                        trace!("snd_pcm_prepare");
                        pcmdevice.prepare()?;
                        break;
                    }
                    Errno::ESTRPIPE => {
                        warn!(
                            "Capture: wait interrupted by suspend, trying to recover. Error: {err}"
                        );
                        recover_suspended_pcm(pcmdevice, "Capture")?;
                        if pcmdevice.state_raw() != alsa_sys::SND_PCM_STATE_RUNNING as i32 {
                            pcmdevice.start()?;
                        }
                        break;
                    }
                    _ => {
                        warn!(
                            "Capture: device failed while waiting for available frames, error: {err}"
                        );
                        return Err(Box::new(err));
                    }
                },
            }
        }
        match io.readi(buffer) {
            Ok(frames_read) => {
                let frames_req = buffer.len() / params.bytes_per_frame;
                if frames_read == frames_req {
                    trace!("Capture read {frames_read} frames as requested");
                    return Ok(CaptureResult::Normal);
                } else {
                    warn!(
                        "Capture read {frames_read} frames instead of the requested {frames_req}"
                    );
                    buffer = &mut buffer[frames_read * params.bytes_per_frame..];
                    // repeat reading
                    continue;
                }
            }
            Err(err) => match Errno::from_raw(err.errno()) {
                Errno::EIO => {
                    warn!("Capture: read failed with error: {err}");
                    return Err(Box::new(err));
                }
                Errno::EAGAIN => {
                    trace!("Capture: encountered EAGAIN error on read, trying again");
                    continue;
                }
                Errno::EPIPE => {
                    warn!("Capture: read overrun, trying to recover. Error: {err}");
                    trace!("snd_pcm_prepare");
                    pcmdevice.prepare()?;
                    continue;
                }
                Errno::ESTRPIPE => {
                    warn!("Capture: read interrupted by suspend, trying to recover. Error: {err}");
                    recover_suspended_pcm(pcmdevice, "Capture")?;
                    if pcmdevice.state_raw() != alsa_sys::SND_PCM_STATE_RUNNING as i32 {
                        pcmdevice.start()?;
                    }
                    continue;
                }
                _ => {
                    warn!("Capture failed, error: {err}");
                    return Err(Box::new(err));
                }
            },
        };
    }
}

/// Open an Alsa PCM device
fn open_pcm(
    devname: String,
    samplerate: u32,
    channels: u32,
    sample_format: &Option<AlsaSampleFormat>,
    buf_manager: &mut dyn DeviceBufferManager,
    capture: bool,
    engine_rate: usize,
) -> Res<(alsa::PCM, AlsaSampleFormat)> {
    let direction = if capture { "Capture" } else { "Playback" };
    debug!(
        "Available {} devices: {:?}",
        direction,
        list_device_names(capture)
    );
    // Acquire the lock
    let _lock = ALSA_MUTEX.lock();
    // Open the device
    let pcmdev = if capture {
        alsa::PCM::new(&devname, Direction::Capture, true)?
    } else {
        alsa::PCM::new(&devname, Direction::Playback, true)?
    };
    // Set hardware parameters
    let chosen_format;
    {
        let hwp = HwParams::any(&pcmdev)?;

        // Set number of channels
        debug!("{}: {}", direction, list_channels_as_text(&hwp));
        debug!("{direction}: setting channels to {channels}");
        hwp.set_channels(channels)?;

        // Set samplerate
        debug!("{}: {}", direction, list_samplerates_as_text(&hwp));
        debug!("{direction}: setting rate to {samplerate}");
        hwp.set_rate(samplerate, ValueOr::Nearest)?;

        // Set sample format
        debug!("{}: {}", direction, list_formats_as_text(&hwp));
        chosen_format = match sample_format {
            Some(sfmt) => *sfmt,
            None => {
                let preferred = pick_preferred_format(&hwp)
                    .ok_or(DeviceError::new("Unable to find a supported sample format"))?;
                debug!("{direction}: Picked sample format {preferred:?}");
                preferred
            }
        };
        debug!("{direction}: setting format to {chosen_format:?}");
        match chosen_format {
            AlsaSampleFormat::S16_LE => hwp.set_format(Format::s16())?,
            AlsaSampleFormat::S24_4_LE => hwp.set_format(Format::s24())?,
            AlsaSampleFormat::S24_3_LE => hwp.set_format(Format::s24_3())?,
            AlsaSampleFormat::S32_LE => hwp.set_format(Format::s32())?,
            AlsaSampleFormat::F32_LE => hwp.set_format(Format::float())?,
            AlsaSampleFormat::F64_LE => hwp.set_format(Format::float64())?,
        }

        // Set access mode, buffersize and periods
        hwp.set_access(Access::RWInterleaved)?;
        buf_manager.apply_buffer_size(&hwp)?;
        buf_manager.apply_period_size(&hwp)?;

        // Apply
        pcmdev.hw_params(&hwp)?;
    }
    {
        // Set software parameters
        let hwp = pcmdev.hw_params_current()?;
        if engine_rate == crate::protection::RATE_44100 {
            let buffer_frames = if capture {
                crate::protection::CAPTURE_BUFFER_44100
            } else {
                crate::protection::PLAYBACK_BUFFER_44100
            };
            if hwp.get_rate()? != samplerate
                || hwp.get_period_size()? != crate::protection::PERIOD_44100 as Frames
                || hwp.get_buffer_size()? != buffer_frames as Frames
            {
                return Err(DeviceError::new(&format!(
                    "44100 Hz protection requires {direction} at the requested rate with a 128-frame period and {buffer_frames}-frame buffer"
                ))
                .into());
            }
        }
        let swp = pcmdev.sw_params_current()?;
        buf_manager.apply_start_threshold(&swp)?;
        buf_manager.apply_avail_min(&swp)?;
        debug!("Opening {direction} device \"{devname}\" with parameters: {hwp:?}, {swp:?}");
        pcmdev.sw_params(&swp)?;
        debug!("{direction} device \"{devname}\" successfully opened");
    }
    Ok((pcmdev, chosen_format))
}

fn playback_loop_bytes(
    channels: PlaybackChannels,
    pcmdevice: &alsa::PCM,
    params: PlaybackParams,
    buf_manager: &PlaybackBufferManager,
) {
    let mut timer = countertimer::Stopwatch::new();
    let mut chunk_stats = ChunkStats {
        rms: vec![0.0; params.channels],
        peak: vec![0.0; params.channels],
    };
    let mut rms_values = Vec::new();
    let mut peak_values = Vec::new();
    let mut buffer_avg = countertimer::Averager::new();
    let mut conversion_result;
    let adjust = params.adjust_period > 0.0 && params.adjust_enabled;
    let millis_per_frame: f32 = 1000.0 / params.samplerate as f32;
    let mut device_stalled = false;
    let mut pcm_paused = false;
    let mut progress = crate::protection::playback::Playback::new(params.protection.clone());
    let can_pause = pcmdevice
        .hw_params_current()
        .map(|p| p.can_pause())
        .unwrap_or_default();
    if can_pause {
        debug!("Playback device supports pausing the stream")
    }
    let io = pcmdevice.io_bytes();
    let protected_pcm = AlsaPlayback {
        pcm: pcmdevice,
        io: &io,
    };
    debug!("Playback loop uses a buffer of {} frames", params.chunksize);
    let mut buffer = vec![0u8; params.chunksize * params.bytes_per_frame];
    let pcminfo = pcmdevice.info().unwrap();
    let card = pcminfo.get_card();
    let device = pcminfo.get_device();
    let subdevice = pcminfo.get_subdevice();
    let mut element_uac2_gadget: Option<Elem> = None;
    // Virtual devices such as pcm plugins don't have a hw card ID
    // Only try to create the HCtl when the device has an ID
    let h = (card >= 0).then(|| HCtl::new(&format!("hw:{card}"), false).unwrap());
    if let Some(h) = &h {
        h.load().unwrap();
        let mut elid_uac2_gadget = ElemId::new(ElemIface::PCM);
        elid_uac2_gadget.set_device(device);
        elid_uac2_gadget.set_subdevice(subdevice);
        elid_uac2_gadget.set_name(&CString::new("Playback Pitch 1000000").unwrap());
        element_uac2_gadget = h.find_elem(&elid_uac2_gadget);
    }
    if element_uac2_gadget.is_some() {
        info!("Playback device supports rate adjust");
    }

    let mut rate_controller = PIRateController::new_with_default_gains(
        params.samplerate,
        params.adjust_period as f64,
        params.target_level,
    );
    trace!("PB: {buf_manager:?}");
    let thread_handle = match promote_current_thread_to_real_time(
        params.chunksize as u32,
        params.samplerate as u32,
    ) {
        Ok(h) => {
            debug!("Playback thread has real-time priority.");
            Some(h)
        }
        Err(err) => {
            warn!("Playback thread could not get real time priority, error: {err}");
            None
        }
    };
    loop {
        let msg = crossbeam_channel::select! {
            recv(channels.audio) -> msg => Some(msg),
            recv(params.protection.pipeline_wakeups()) -> _ => None,
        };
        if progress.pipeline_changed() {
            progress.retire();
            if !flush_protected_playback(&protected_pcm, &channels) {
                break;
            }
            device_stalled = false;
            pcm_paused = false;
            timer.restart();
            buffer_avg.restart();
        }
        let Some(msg) = msg else {
            continue;
        };
        let rejected_chunk = matches!(&msg, Ok(AudioMessage::Audio(chunk))
            if chunk.protection.as_ref().is_none_or(|stamp| !stamp.is_stream_current()));
        if rejected_chunk {
            // Retired frames are discarded without disturbing the new stream.
            // Missing stamps also invalidate any existing ring continuity.
            if matches!(&msg, Ok(AudioMessage::Audio(chunk)) if chunk.protection.is_none()) {
                progress.retire();
                if !flush_protected_playback(&protected_pcm, &channels) {
                    break;
                }
            }
            continue;
        }
        match msg {
            Ok(AudioMessage::Audio(mut chunk)) => {
                // Presence was checked above; play_buffer rechecks retirement
                // at every write boundary, including recovery writes.
                let protection = chunk.protection.take().unwrap();
                // measure delay only on running non-stalled device
                let avail_at_chunk_recvd = if !device_stalled
                    && pcmdevice.state_raw() == alsa_sys::SND_PCM_STATE_RUNNING as i32
                {
                    pcmdevice.avail().ok()
                } else {
                    None
                };
                let waiting_chunks_in_channel = channels.audio.len();
                trace!(
                    "Avail frames in buffer: {avail_at_chunk_recvd:?}, waiting chunks in channel: {waiting_chunks_in_channel}"
                );
                //trace!("PB: Avail at chunk rcvd: {:?}", avail_at_chunk_recvd);
                chunk.update_stats(&mut chunk_stats);
                #[cfg(any(test, feature = "protection-test-capture"))]
                let conversion_begin = crate::protection::monotonic_ns();
                conversion_result =
                    chunk_to_buffer_rawbytes(chunk, &mut buffer, &params.sample_format);
                #[cfg(any(test, feature = "protection-test-capture"))]
                protection.capture_conversion(
                    conversion_result.1,
                    &buffer[..conversion_result.0],
                    conversion_begin,
                    crate::protection::monotonic_ns(),
                );
                progress.converted(conversion_result.1);

                // The channel is FIFO, so chunks behind an admitted chunk
                // belong to its stream or a later one. Count them like the
                // rate controller does below.
                let playback_res = play_buffer(
                    &mut buffer,
                    &protected_pcm,
                    millis_per_frame,
                    params.bytes_per_frame,
                    buf_manager,
                    (params.chunksize * waiting_chunks_in_channel) as Frames,
                    &protection,
                    &mut progress,
                );
                pcm_paused = false;
                device_stalled = match playback_res {
                    Ok(PlaybackResult::Normal) => {
                        if device_stalled {
                            info!("PB: device resumed normal operation");
                            timer.restart();
                            buffer_avg.restart();
                        }
                        false
                    }
                    Ok(PlaybackResult::Discarded | PlaybackResult::Stalled) => {
                        progress.retire();
                        if !flush_protected_playback(&protected_pcm, &channels) {
                            break;
                        }
                        device_stalled = true;
                        timer.restart();
                        buffer_avg.restart();
                        continue;
                    }
                    Err(msg) => {
                        // Publish retirement before diagnostics or PCM recovery.
                        progress.retire();
                        if !flush_protected_playback(&protected_pcm, &channels) {
                            break;
                        }
                        channels
                            .status
                            .send(StatusMessage::PlaybackError(msg.to_string()))
                            .unwrap_or(());
                        break;
                    }
                };
                if !protection.is_current() {
                    // Same-length reset zeros were written, but this chunk's
                    // old samples are not current telemetry/meter evidence.
                    continue;
                }
                if !device_stalled {
                    // updates only for non-stalled device
                    crate::update_playback_signal_status(
                        &params.playback_status,
                        &chunk_stats,
                        &mut rms_values,
                        &mut peak_values,
                        conversion_result.1,
                    );
                    if let Some(avail) = avail_at_chunk_recvd {
                        let delay = buf_manager.current_delay(avail);
                        buffer_avg.add_value(
                            delay as f64 + (params.chunksize * waiting_chunks_in_channel) as f64,
                        );
                    }
                    if timer.larger_than_millis((1000.0 * params.adjust_period) as u64)
                        && let Some(avg_delay) = buffer_avg.average()
                    {
                        timer.restart();
                        buffer_avg.restart();
                        if adjust {
                            let capture_speed = rate_controller.next(avg_delay);
                            if let Some(elem_uac2_gadget) = &element_uac2_gadget {
                                let mut elval = ElemValue::new(ElemType::Integer).unwrap();
                                // speed is reciprocal on playback side
                                elval
                                    .set_integer(0, (1_000_000.0 / capture_speed) as i32)
                                    .unwrap();
                                elem_uac2_gadget.write(&elval).unwrap();
                                debug!("Set gadget playback speed to {capture_speed}");
                            } else {
                                debug!("Send SetSpeed message for speed {capture_speed}");
                                channels
                                    .status
                                    .send(StatusMessage::SetSpeed(capture_speed))
                                    .unwrap_or(());
                            }
                        }
                        if let Some(mut playback_status) = params.playback_status.try_write() {
                            playback_status.buffer_level = avg_delay as usize;
                            debug!(
                                "PB: buffer level: {:.1}, signal rms: {:?}",
                                avg_delay,
                                playback_status.signal_rms.last_sqrt()
                            );
                        } else {
                            xtrace!("playback params blocked, skip rms update");
                        }
                    }
                }
            }
            Ok(AudioMessage::Pause) => {
                trace!("PB: Pause message received");
                if can_pause && !pcm_paused {
                    debug!("Pausing playback device");
                    let pause_res = pcmdevice.pause(true);
                    trace!("pcm_pause result {pause_res:?}");
                    if pause_res.is_ok() {
                        pcm_paused = true
                    }
                }
            }
            Ok(AudioMessage::EndOfStream) => {
                progress.retire();
                channels
                    .status
                    .send(StatusMessage::PlaybackDone)
                    .unwrap_or(());
                // Only drain if the device isn't paused
                if !pcm_paused {
                    let drain_res = pcmdevice.drain();
                    // Draining isn't strictly needed, ignore any error and don't retry
                    trace!("pcm_drain result {drain_res:?}");
                }
                break;
            }
            Err(err) => {
                progress.retire();
                // Processing also closes this channel on intentional shutdown.
                // A live supervisor reports the PlaybackError below as a fault.
                debug!("PB: Processing channel disconnected: {err}");
                channels
                    .status
                    .send(StatusMessage::PlaybackError(err.to_string()))
                    .unwrap_or(());
                // Only drain if the device isn't paused
                if !pcm_paused {
                    let drain_res = pcmdevice.drain();
                    // Draining isn't strictly needed, ignore any error and don't retry
                    trace!("pcm_drain result {drain_res:?}");
                }
                break;
            }
        }
    }
    if let Some(h) = thread_handle {
        match demote_current_thread_from_real_time(h) {
            Ok(_) => {
                debug!("Playback thread returned to normal priority.")
            }
            Err(_) => {
                warn!("Could not bring the playback thread back to normal priority.")
            }
        };
    }
}

fn capture_loop_bytes(
    channels: CaptureChannels,
    pcmdevice: &alsa::PCM,
    mut params: CaptureParams,
    mut resampler: Option<ChunkResampler>,
    buf_manager: &mut CaptureBufferManager,
    processing_params: &Arc<ProcessingParameters>,
) {
    let io = pcmdevice.io_bytes();
    let pcminfo = pcmdevice.info().unwrap();
    let card = pcminfo.get_card();
    let device = pcminfo.get_device();
    let subdevice = pcminfo.get_subdevice();

    let fds = pcmdevice.get().unwrap();
    trace!("File descriptors: {fds:?}");
    let nbr_pcm_fds = fds.len();
    let mut file_descriptors = FileDescriptors { fds, nbr_pcm_fds };

    let mut element_loopback: Option<ElemData> = None;
    let mut element_uac2_gadget: Option<ElemData> = None;

    let mut capture_elements = CaptureElements::default();

    // Virtual devices such as pcm plugins don't have a hw card ID
    // Only try to create the HCtl when the device has an ID
    let hctl = (card >= 0).then(|| HCtl::new(&format!("hw:{card}"), true).unwrap());
    let ctl = (card >= 0).then(|| Ctl::new(&format!("hw:{card}"), true).unwrap());

    if let Some(c) = &ctl {
        c.subscribe_events(true).unwrap();
    }

    if let Some(h) = &hctl {
        let ctl_fds = h.get().unwrap();
        file_descriptors.fds.extend(ctl_fds.iter());
        //println!("{:?}", file_descriptors.fds);
        h.load().unwrap();
        element_loopback = find_elem(
            h,
            ElemIface::PCM,
            Some(device),
            Some(subdevice),
            "PCM Rate Shift 100000",
        );
        element_uac2_gadget = find_elem(
            h,
            ElemIface::PCM,
            Some(device),
            Some(subdevice),
            "Capture Pitch 1000000",
        );

        capture_elements.find_elements(
            h,
            device,
            subdevice,
            &params.link_volume_control,
            &params.link_mute_control,
        );
        if let Some(c) = &ctl {
            if let Some(ref vol_elem) = capture_elements.volume {
                let vol_db = vol_elem.read_volume_in_db(c);
                info!("Using initial volume from Alsa: {vol_db:?}");
                if let Some(vol) = vol_db {
                    params.linked_volume_value = Some(vol);
                    channels
                        .status
                        .send(StatusMessage::SetVolume(vol))
                        .unwrap_or_default();
                }
            }
            if let Some(ref mute_elem) = capture_elements.mute {
                let active = mute_elem.read_as_bool();
                info!("Using initial active switch from Alsa: {active:?}");
                if let Some(active_val) = active {
                    params.linked_mute_value = Some(!active_val);
                    channels
                        .status
                        .send(StatusMessage::SetMute(!active_val))
                        .unwrap_or_default();
                }
            }
        }
    }
    if element_loopback.is_some() || element_uac2_gadget.is_some() {
        info!("Capture device supports rate adjust");
        if params.samplerate == params.capture_samplerate && resampler.is_some() {
            warn!(
                "Needless 1:1 sample rate conversion active. Not needed since capture device supports rate adjust"
            );
        } else if params.async_src && resampler.is_some() {
            warn!(
                "Async resampler is used but not needed since capture device supports rate adjust. Consider switching to Synchronous type to save CPU time."
            );
        }
    }

    let buffer_frames = buf_manager.data().buffersize() as usize;
    debug!("Capture loop uses a buffer of {buffer_frames} frames");
    let mut buffer = vec![0u8; buffer_frames * params.bytes_per_frame];

    let mut capture_bytes = params.chunksize * params.channels * params.store_bytes_per_sample;
    let mut capture_frames = params.chunksize as Frames;
    let mut averager = countertimer::TimeAverage::new();
    let mut watcher_averager = countertimer::TimeAverage::new();
    let mut valuewatcher = countertimer::ValueWatcher::new(
        params.capture_samplerate as f32,
        RATE_CHANGE_THRESHOLD_VALUE,
        RATE_CHANGE_THRESHOLD_COUNT,
    );
    let rate_measure_interval_ms = (1000.0 * params.rate_measure_interval) as u64;
    let mut rate_adjust = 0.0;
    // Sample rate measured over the last completed `rate_measure_interval` window.
    // Published to the capture status, kept separate from the short update cadence.
    let mut measured_rate = 0.0;
    let mut silence_counter = countertimer::SilenceCounter::new(
        params.silence_threshold,
        params.silence_timeout,
        params.capture_samplerate,
        params.chunksize,
    );
    let mut state = ProcessingState::Running;
    let mut value_range = 0.0;
    let mut device_stalled = false;
    let mut chunk_stats = ChunkStats {
        rms: vec![0.0; params.channels],
        peak: vec![0.0; params.channels],
    };
    let mut rms_values = Vec::new();
    let mut peak_values = Vec::new();
    let thread_handle = match promote_current_thread_to_real_time(
        params.chunksize as u32,
        params.samplerate as u32,
    ) {
        Ok(h) => {
            debug!("Capture thread has real-time priority.");
            Some(h)
        }
        Err(err) => {
            warn!("Capture thread could not get real time priority, error: {err}");
            None
        }
    };
    loop {
        match channels.command.try_recv() {
            Ok(CommandMessage::Exit) => {
                debug!("Exit message received, sending EndOfStream");
                let msg = AudioMessage::EndOfStream;
                channels.audio.send(msg).unwrap_or(());
                channels
                    .status
                    .send(StatusMessage::CaptureDone)
                    .unwrap_or(());
                break;
            }
            Ok(CommandMessage::SetSpeed { speed }) => {
                rate_adjust = speed;
                if let Some(elem_loopback) = &element_loopback {
                    debug!("Setting capture loopback speed to {speed}");
                    elem_loopback.write_as_int((100_000.0 / speed) as i32);
                } else if let Some(elem_uac2_gadget) = &element_uac2_gadget {
                    debug!("Setting capture gadget speed to {speed}");
                    elem_uac2_gadget.write_as_int((speed * 1_000_000.0) as i32);
                } else if let Some(resampl) = &mut resampler {
                    if params.async_src {
                        debug!("Setting async resampler speed to {speed}");
                        if resampl
                            .resampler
                            .set_resample_ratio_relative(speed, true)
                            .is_err()
                        {
                            debug!("Failed to set resampling speed to {speed}");
                        }
                    } else {
                        warn!("Requested rate adjust of synchronous resampler. Ignoring request.");
                    }
                }
            }
            Err(crossbeam_channel::TryRecvError::Empty) => {}
            Err(crossbeam_channel::TryRecvError::Disconnected) => {
                error!("Command channel was closed");
                break;
            }
        };
        let (new_capture_bytes, new_capture_frames) = nbr_capture_bytes_and_frames(
            capture_bytes,
            capture_frames,
            &resampler,
            &params,
            &mut buffer,
        );
        if new_capture_bytes != capture_bytes {
            trace!(
                "Updating capture bytes from {capture_bytes} to {new_capture_bytes}, and frames from {capture_frames} to {new_capture_frames}"
            );
            capture_bytes = new_capture_bytes;
            capture_frames = new_capture_frames;
            // updating sw avail_min for snd_pcm_delay threshold
            update_avail_min(pcmdevice, new_capture_frames, buf_manager).unwrap_or(());
        }
        trace!("Capture: {buf_manager:?}");
        let capture_res = capture_buffer(
            &mut buffer[0..capture_bytes],
            pcmdevice,
            &io,
            capture_frames as usize,
            &mut file_descriptors,
            &ctl,
            &hctl,
            &capture_elements,
            &channels.status,
            &mut params,
            processing_params,
        );
        match capture_res {
            Ok(CaptureResult::Normal) => {
                xtrace!("Captured {} bytes", capture_bytes);
                averager.add_value(capture_bytes);
                if let Some(capture_status) = params.capture_status.try_upgradable_read() {
                    if averager.larger_than_millis(capture_status.update_interval as u64) {
                        device_stalled = false;
                        averager.restart();
                        if let Ok(mut capture_status) =
                            RwLockUpgradableReadGuard::try_upgrade(capture_status)
                        {
                            capture_status.measured_samplerate = measured_rate as usize;
                            capture_status.signal_range = value_range as f32;
                            capture_status.rate_adjust = rate_adjust as f32;
                            capture_status.state = state;
                        } else {
                            xtrace!("capture status upgrade blocked, skip update");
                        }
                    }
                } else {
                    xtrace!("capture status blocked, skip update");
                }
                watcher_averager.add_value(capture_bytes);
                if watcher_averager.larger_than_millis(rate_measure_interval_ms) {
                    let bytes_per_sec = watcher_averager.average();
                    watcher_averager.restart();
                    let measured_rate_f =
                        bytes_per_sec / (params.channels * params.store_bytes_per_sample) as f64;
                    measured_rate = measured_rate_f;
                    let changed = valuewatcher.check_value(measured_rate_f as f32);
                    if changed {
                        warn!("sample rate change detected, last rate was {measured_rate_f} Hz");
                        if params.stop_on_rate_change {
                            let msg = AudioMessage::EndOfStream;
                            channels.audio.send(msg).unwrap_or(());
                            channels
                                .status
                                .send(StatusMessage::CaptureFormatChange(measured_rate_f as usize))
                                .unwrap_or(());
                            break;
                        }
                    }
                    trace!("Measured sample rate is {measured_rate_f:.1} Hz");
                }
            }
            Ok(CaptureResult::Stalled) => {
                // only the first time
                if !device_stalled {
                    info!("Capture device is stalled, processing is stalled");
                    device_stalled = true;
                    // restarting the device to drop outdated samples
                    pcmdevice
                        .drop()
                        .unwrap_or_else(|err| warn!("Capture error {err:?}"));
                    pcmdevice
                        .prepare()
                        .unwrap_or_else(|err| warn!("Capture error {err:?}"));
                    params.capture_status.write().state = ProcessingState::Stalled;
                }
            }
            Ok(CaptureResult::Done) => {
                info!("Capture stopped");
                let msg = AudioMessage::EndOfStream;
                channels.audio.send(msg).unwrap_or(());
                params.capture_status.write().state = ProcessingState::Inactive;
                return;
            }
            Err(msg) => {
                channels
                    .status
                    .send(StatusMessage::CaptureError(msg.to_string()))
                    .unwrap_or(());
                let msg = AudioMessage::EndOfStream;
                channels.audio.send(msg).unwrap_or(());
                return;
            }
        };
        let mut chunk = buffer_to_chunk_rawbytes(
            &buffer[0..capture_bytes],
            params.channels,
            &params.sample_format,
            capture_bytes,
            &params.capture_status.read().used_channels,
            false,
        );
        chunk.update_stats(&mut chunk_stats);
        crate::update_capture_signal_status(
            &params.capture_status,
            &chunk_stats,
            &mut rms_values,
            &mut peak_values,
        );
        value_range = chunk.maxval - chunk.minval;
        trace!("Captured chunk with value range {value_range}");
        if device_stalled {
            state = ProcessingState::Stalled;
        } else {
            state = silence_counter.update(value_range);
        }
        if state == ProcessingState::Running {
            if let Some(resampl) = &mut resampler {
                resampl.resample_chunk(&mut chunk, params.chunksize, params.channels);
            }
            let msg = AudioMessage::Audio(chunk);
            if channels.audio.send(msg).is_err() {
                info!("Processing thread has already stopped.");
                break;
            }
        } else if state == ProcessingState::Paused || state == ProcessingState::Stalled {
            let msg = AudioMessage::Pause;
            if channels.audio.send(msg).is_err() {
                info!("Processing thread has already stopped.");
                break;
            }
        }
        sync_linked_controls(processing_params, &mut params, &mut capture_elements, &ctl);
    }
    if let Some(h) = thread_handle {
        match demote_current_thread_from_real_time(h) {
            Ok(_) => {
                debug!("Capture thread returned to normal priority.")
            }
            Err(_) => {
                warn!("Could not bring the capture thread back to normal priority.")
            }
        };
    }
    params.capture_status.write().state = ProcessingState::Inactive;
}

fn update_avail_min(
    pcmdevice: &PCM,
    frames: Frames,
    buf_manager: &mut dyn DeviceBufferManager,
) -> Res<()> {
    let swp = pcmdevice.sw_params_current()?;
    buf_manager.update_io_size(&swp, frames)?;
    pcmdevice.sw_params(&swp)?;
    Ok(())
}

fn nbr_capture_bytes_and_frames(
    capture_bytes: usize,
    capture_frames: Frames,
    resampler: &Option<ChunkResampler>,
    params: &CaptureParams,
    buf: &mut Vec<u8>,
) -> (usize, Frames) {
    let (capture_bytes_new, capture_frames_new) = if let Some(resampl) = &resampler {
        xtrace!(
            "Resampler needs {} frames",
            resampl.resampler.input_frames_next()
        );
        let frames = resampl.resampler.input_frames_next();
        (
            frames * params.channels * params.store_bytes_per_sample,
            frames as Frames,
        )
    } else {
        (capture_bytes, capture_frames)
    };
    if capture_bytes_new > buf.len() {
        debug!("Capture buffer too small, extending");
        buf.append(&mut vec![0u8; capture_bytes_new - buf.len()]);
    }
    (capture_bytes_new, capture_frames_new)
}

/// Start a playback thread listening for AudioMessages via a channel.
impl PlaybackDevice for AlsaPlaybackDevice {
    fn start(
        &mut self,
        channel: crossbeam_channel::Receiver<AudioMessage>,
        barrier: Arc<Barrier>,
        status_channel: crossbeam_channel::Sender<StatusMessage>,
        playback_status: Arc<RwLock<PlaybackStatus>>,
    ) -> Res<Box<thread::JoinHandle<()>>> {
        let protection = self.protection.clone();
        let devname = self.devname.clone();
        let target_level = if self.target_level > 0 {
            self.target_level
        } else {
            self.chunksize
        };
        let adjust_period = self.adjust_period;
        let adjust_enabled = self.enable_rate_adjust;
        let samplerate = self.samplerate;
        let chunksize = self.chunksize;
        let channels = self.channels;
        let conf_sample_format = self.sample_format;
        let mut buf_manager =
            PlaybackBufferManager::new(chunksize as Frames, target_level as Frames);
        let handle = thread::Builder::new()
            .name("AlsaPlayback".to_string())
            .spawn(move || {
                match open_pcm(
                    devname,
                    samplerate as u32,
                    channels as u32,
                    &conf_sample_format,
                    &mut buf_manager,
                    false,
                    samplerate,
                ) {
                    Ok((pcmdevice, sample_format)) => {
                        match status_channel.send(StatusMessage::PlaybackReady) {
                            Ok(()) => {}
                            Err(_err) => {}
                        }
                        let binary_format = sample_format.to_binary_format();
                        let bytes_per_sample = binary_format.bytes_per_sample();
                        barrier.wait();
                        debug!("Starting playback loop");
                        let pb_params = PlaybackParams {
                            protection,
                            channels,
                            target_level,
                            adjust_period,
                            adjust_enabled,
                            sample_format: binary_format,
                            playback_status,
                            bytes_per_frame: channels * bytes_per_sample,
                            samplerate,
                            chunksize,
                        };
                        let pb_channels = PlaybackChannels {
                            audio: channel,
                            status: status_channel,
                        };
                        playback_loop_bytes(pb_channels, &pcmdevice, pb_params, &buf_manager);
                    }
                    Err(err) => {
                        let send_result =
                            status_channel.send(StatusMessage::PlaybackError(err.to_string()));
                        if send_result.is_err() {
                            error!("Playback error: {err}");
                        }
                        barrier.wait();
                        // Processing has now installed its pipeline. Publish the same
                        // empty, retired playback record as an ordinary shutdown.
                        drop(crate::protection::playback::Playback::new(protection));
                    }
                }
            })
            .unwrap();
        Ok(Box::new(handle))
    }
}

/// Start a capture thread providing AudioMessages via a channel
impl CaptureDevice for AlsaCaptureDevice {
    fn start(
        &mut self,
        channel: crossbeam_channel::Sender<AudioMessage>,
        barrier: Arc<Barrier>,
        status_channel: crossbeam_channel::Sender<StatusMessage>,
        command_channel: crossbeam_channel::Receiver<CommandMessage>,
        capture_status: Arc<RwLock<CaptureStatus>>,
        processing_params: Arc<ProcessingParameters>,
    ) -> Res<Box<thread::JoinHandle<()>>> {
        let devname = self.devname.clone();
        let samplerate = self.samplerate;
        let capture_samplerate = self.capture_samplerate;
        let chunksize = self.chunksize;

        let channels = self.channels;
        let silence_timeout = self.silence_timeout;
        let silence_threshold = self.silence_threshold;
        let conf_sample_format = self.sample_format;
        let resampler_config = self.resampler_config;
        let async_src = resampler_is_async(&resampler_config);
        let stop_on_rate_change = self.stop_on_rate_change;
        let rate_measure_interval = self.rate_measure_interval;
        let stop_on_inactive = self.stop_on_inactive;
        let link_volume_control = self.link_volume_control.clone();
        let link_mute_control = self.link_mute_control.clone();
        let mut buf_manager = CaptureBufferManager::new(
            chunksize as Frames,
            samplerate as f32 / capture_samplerate as f32,
        );

        let handle = thread::Builder::new()
            .name("AlsaCapture".to_string())
            .spawn(move || {
                let resampler = new_resampler(
                    &resampler_config,
                    channels,
                    samplerate,
                    capture_samplerate,
                    chunksize,
                    processing_params.clone(),
                );
                match open_pcm(
                    devname,
                    capture_samplerate as u32,
                    channels as u32,
                    &conf_sample_format,
                    &mut buf_manager,
                    true,
                    samplerate,
                ) {
                    Ok((pcmdevice, sample_format)) => {
                        match status_channel.send(StatusMessage::CaptureReady) {
                            Ok(()) => {}
                            Err(_err) => {}
                        }
                        let binary_format = sample_format.to_binary_format();
                        let store_bytes_per_sample = binary_format.bytes_per_sample();
                        barrier.wait();
                        debug!("Starting captureloop");
                        let cap_params = CaptureParams {
                            channels,
                            sample_format: binary_format,
                            silence_timeout,
                            silence_threshold,
                            chunksize,
                            store_bytes_per_sample,
                            bytes_per_frame: channels * store_bytes_per_sample,
                            samplerate,
                            capture_samplerate,
                            async_src,
                            capture_status,
                            stop_on_rate_change,
                            rate_measure_interval,
                            stop_on_inactive,
                            link_volume_control,
                            link_mute_control,
                            linked_mute_value: None,
                            linked_volume_value: None,
                        };
                        let cap_channels = CaptureChannels {
                            audio: channel,
                            status: status_channel,
                            command: command_channel,
                        };
                        capture_loop_bytes(
                            cap_channels,
                            &pcmdevice,
                            cap_params,
                            resampler,
                            &mut buf_manager,
                            &processing_params,
                        );
                    }
                    Err(err) => {
                        let send_result =
                            status_channel.send(StatusMessage::CaptureError(err.to_string()));
                        if send_result.is_err() {
                            error!("Capture error: {err}");
                        }
                        barrier.wait();
                    }
                }
            })
            .unwrap();
        Ok(Box::new(handle))
    }
}

#[cfg(test)]
mod protection_tests {
    use super::*;
    use crate::protection::playback::Playback;
    use crate::protection::tests::{chunk, prepared_configuration as configuration};
    use crate::protection::{CHANNELS, FRAMES, Guard, SAMPLE_RATE, Shared, Stamp};
    use std::cell::RefCell;
    use std::collections::VecDeque;

    fn null_pcm() -> (alsa::PCM, PlaybackBufferManager) {
        null_pcm_with_target(0)
    }

    fn null_pcm_with_target(target_level: Frames) -> (alsa::PCM, PlaybackBufferManager) {
        let mut manager = PlaybackBufferManager::new(FRAMES as Frames, target_level);
        // The software null PCM touches no sound card and cannot produce audio.
        let (pcm, _) = open_pcm(
            "null".to_string(),
            SAMPLE_RATE as u32,
            CHANNELS as u32,
            &Some(AlsaSampleFormat::S24_3_LE),
            &mut manager,
            false,
            SAMPLE_RATE,
        )
        .unwrap();
        (pcm, manager)
    }

    fn play_chunks(
        chunks: Vec<crate::audiochunk::AudioChunk>,
        shared: Arc<Shared>,
        expect_meter: bool,
    ) -> Vec<StatusMessage> {
        let (pcm, manager) = null_pcm();
        let (tx_audio, rx_audio) = crossbeam_channel::unbounded();
        let (tx_status, rx_status) = crossbeam_channel::unbounded();
        for chunk in chunks {
            tx_audio.send(AudioMessage::Audio(chunk)).unwrap();
        }
        tx_audio.send(AudioMessage::EndOfStream).unwrap();
        let status = Arc::new(RwLock::new(PlaybackStatus {
            update_interval: 100,
            clipped_samples: 0,
            buffer_level: 0,
            signal_rms: countertimer::ValueHistory::new(10, CHANNELS),
            signal_peak: countertimer::ValueHistory::new(10, CHANNELS),
        }));
        playback_loop_bytes(
            PlaybackChannels {
                audio: rx_audio,
                status: tx_status,
            },
            &pcm,
            PlaybackParams {
                protection: shared,
                channels: CHANNELS,
                target_level: 0,
                adjust_period: 0.0,
                adjust_enabled: false,
                sample_format: crate::config::BinarySampleFormat::S24_3_LE,
                playback_status: status.clone(),
                bytes_per_frame: CHANNELS * 3,
                samplerate: SAMPLE_RATE,
                chunksize: FRAMES,
            },
            &manager,
        );
        let observed = status.read().signal_peak.last().map(|r| r.values.clone());
        assert_eq!(observed, expect_meter.then(|| vec![0.0; CHANNELS]));
        assert_eq!(status.read().clipped_samples, 0);
        rx_status.try_iter().collect()
    }

    #[test]
    fn idle_configuration_becomes_readable_without_more_capture_messages() {
        use std::time::Duration;

        let params = Arc::new(ProcessingParameters::default());
        let (tx_audio, rx_audio) = crossbeam_channel::bounded(1);
        let (_tx_capture, rx_capture) = crossbeam_channel::bounded(1);
        let (tx_config, rx_config) = crossbeam_channel::bounded(1);
        let (tx_stop, rx_stop) = crossbeam_channel::bounded(1);
        let (tx_status, _rx_status) = crossbeam_channel::unbounded();
        let barrier = Arc::new(Barrier::new(2));
        let initial = configuration();
        let processing = crate::processing::run_processing(
            initial.clone(),
            barrier.clone(),
            tx_audio,
            rx_capture,
            rx_config,
            rx_stop,
            params.clone(),
        );
        barrier.wait();
        let shared = params.protection.clone();
        let playback = thread::spawn(move || {
            let (pcm, manager) = null_pcm();
            playback_loop_bytes(
                PlaybackChannels {
                    audio: rx_audio,
                    status: tx_status,
                },
                &pcm,
                PlaybackParams {
                    protection: shared,
                    channels: CHANNELS,
                    target_level: 0,
                    adjust_period: 0.0,
                    adjust_enabled: false,
                    sample_format: crate::config::BinarySampleFormat::S24_3_LE,
                    playback_status: Arc::new(RwLock::new(PlaybackStatus {
                        update_interval: 100,
                        clipped_samples: 0,
                        buffer_level: 0,
                        signal_rms: countertimer::ValueHistory::new(10, CHANNELS),
                        signal_peak: countertimer::ValueHistory::new(10, CHANNELS),
                    })),
                    bytes_per_frame: CHANNELS * 3,
                    samplerate: SAMPLE_RATE,
                    chunksize: FRAMES,
                },
                &manager,
            );
        });
        let wait_status = |after: u64| {
            let start = Instant::now();
            loop {
                let reply: serde_json::Value = serde_json::from_str(
                    &params.protection_reply("\"GetProtectionStatus\"").unwrap(),
                )
                .unwrap();
                let reply = &reply["GetProtectionStatus"];
                if reply["result"] == "Ok"
                    && reply["value"]["epoch"]["pipeline"].as_u64().unwrap() > after
                {
                    return reply["value"].clone();
                }
                // Host deadlock guard, not target timing qualification.
                assert!(start.elapsed() < Duration::from_secs(2), "{reply}");
                thread::sleep(Duration::from_millis(1));
            }
        };
        let before = wait_status(0);
        let mut updated = initial.config().clone();
        let crate::config::Processor::Protection { parameters, .. } = updated
            .processors
            .as_mut()
            .unwrap()
            .get_mut("guard")
            .unwrap()
        else {
            unreachable!()
        };
        let crate::protection::Instance::Peak { limit_dbfs, .. } =
            parameters.policies.get_mut("hf_peak").unwrap()
        else {
            unreachable!()
        };
        *limit_dbfs -= 0.5;
        let updated = crate::config::validate_config(updated, None).unwrap();
        let (installed, _receipt) = crossbeam_channel::unbounded();
        tx_config
            .send(crate::processing::PipelineUpdate {
                diff: crate::config::config_diff(initial.config(), updated.config()),
                config: updated,
                installed,
            })
            .unwrap();
        let after = wait_status(before["epoch"]["pipeline"].as_u64().unwrap());
        assert!(
            after["epoch"]["backend"].as_u64().unwrap()
                > before["epoch"]["backend"].as_u64().unwrap()
        );
        assert_ne!(after["identity"], before["identity"]);
        for owner in ["processing", "playback"] {
            assert_eq!(after[owner]["valid"], false);
        }
        tx_stop.send(()).unwrap();
        processing.join().unwrap();
        playback.join().unwrap();
    }

    #[test]
    fn retired_queued_chunk_does_not_stop_playback_or_clear_trip() {
        let mut guard = Guard::new(Arc::new(Shared::default()));
        let conf = configuration();
        guard.install(&conf);
        let mut retired = chunk();
        retired.waveforms[0][7] = 1.0;
        guard.process(&mut retired);
        let trip = guard.trip();
        guard.install(&conf);
        let mut current = chunk();
        guard.process(&mut current);
        let statuses = play_chunks(vec![retired, current], guard.shared.clone(), true);
        assert!(
            matches!(statuses.as_slice(), [StatusMessage::PlaybackDone]),
            "playback did not reach normal end of stream"
        );
        assert_eq!(guard.trip(), trip);
    }

    #[test]
    fn coverage_fault_does_not_stop_playback_or_clear_trip() {
        let mut guard = Guard::new(Arc::new(Shared::default()));
        guard.install(&configuration());
        let mut incomplete = chunk();
        incomplete.waveforms[1].clear();
        guard.process(&mut incomplete);
        let trip = guard.trip();
        let mut current = chunk();
        guard.process(&mut current);
        // The missing stamp retires this stream. Already queued frames cannot
        // become evidence for its replacement merely because they were safe.
        let backend = guard.expected().backend;
        let statuses = play_chunks(vec![incomplete, current], guard.shared.clone(), false);
        assert!(
            matches!(statuses.as_slice(), [StatusMessage::PlaybackDone]),
            "playback did not reach normal end of stream"
        );
        assert_eq!(guard.trip(), trip);
        guard.backend_wakeup();
        assert!(guard.expected().backend > backend);
        let mut fresh = chunk();
        guard.process(&mut fresh);
        assert!(fresh.protection.as_ref().unwrap().is_current());
        let statuses = play_chunks(vec![fresh], guard.shared.clone(), true);
        assert!(matches!(statuses.as_slice(), [StatusMessage::PlaybackDone]));
        assert_eq!(guard.trip(), trip);
    }

    #[test]
    fn retirement_at_write_boundary_is_a_discard_not_a_device_error() {
        let mut guard = Guard::new(Arc::new(Shared::default()));
        guard.install(&configuration());
        let mut output = chunk();
        guard.process(&mut output);
        let stamp = output.protection.unwrap();
        guard.install(&configuration());
        let (pcm, manager) = null_pcm();
        let result = play_buffer(
            &mut vec![0; FRAMES * CHANNELS * 3],
            &AlsaPlayback {
                pcm: &pcm,
                io: &pcm.io_bytes(),
            },
            1000.0 / SAMPLE_RATE as f32,
            CHANNELS * 3,
            &manager,
            0,
            &stamp,
            &mut Playback::new(guard.shared.clone()),
        );
        assert!(
            matches!(result, Ok(PlaybackResult::Discarded)),
            "retirement was not discarded: {result:?}"
        );
    }

    /// PCM results in call order. Unscripted states stay RUNNING.
    #[derive(Default)]
    struct ScriptedPcm {
        states: RefCell<VecDeque<i32>>,
        waits: RefCell<VecDeque<alsa::Result<bool>>>,
        writes: RefCell<VecDeque<alsa::Result<usize>>>,
        avails: RefCell<VecDeque<alsa::Result<Frames>>>,
        prepare: Option<Errno>,
    }

    impl ScriptedPcm {
        fn new(
            waits: Vec<alsa::Result<bool>>,
            writes: Vec<alsa::Result<usize>>,
            avails: Vec<alsa::Result<Frames>>,
        ) -> Self {
            Self {
                waits: RefCell::new(waits.into()),
                writes: RefCell::new(writes.into()),
                avails: RefCell::new(avails.into()),
                ..Default::default()
            }
        }

        fn exhausted(&self) -> bool {
            self.states.borrow().is_empty()
                && self.waits.borrow().is_empty()
                && self.writes.borrow().is_empty()
                && self.avails.borrow().is_empty()
        }
    }

    impl PlaybackPcm for ScriptedPcm {
        fn state_raw(&self) -> i32 {
            self.states
                .borrow_mut()
                .pop_front()
                .unwrap_or(alsa::pcm::State::Running as i32)
        }

        fn pause(&self, _pause: bool) -> alsa::Result<()> {
            unreachable!("a RUNNING PCM is never resumed")
        }

        fn wait(&self, _timeout_ms: u32) -> alsa::Result<bool> {
            self.waits
                .borrow_mut()
                .pop_front()
                .expect("unscripted wait")
        }

        fn writei(&self, _buffer: &[u8]) -> alsa::Result<usize> {
            self.writes
                .borrow_mut()
                .pop_front()
                .expect("unscripted write")
        }

        fn avail(&self) -> alsa::Result<Frames> {
            self.avails
                .borrow_mut()
                .pop_front()
                .expect("unscripted availability read")
        }

        fn drop(&self) -> alsa::Result<()> {
            Ok(())
        }

        fn prepare(&self) -> alsa::Result<()> {
            self.prepare
                .map_or(Ok(()), |errno| Err(failure("snd_pcm_prepare", errno)))
        }
    }

    fn failure(function: &'static str, errno: Errno) -> alsa::Error {
        alsa::Error::new(function, errno as i32)
    }

    fn discontinuity<T>(function: &'static str, errno: Errno) -> alsa::Result<T> {
        Err(failure(function, errno))
    }

    fn ring_frames() -> Frames {
        let size = null_pcm().1.data().buffersize();
        assert!(
            size >= FRAMES as Frames,
            "null PCM ring is smaller than a chunk"
        );
        size
    }

    /// Play one admitted chunk of a fresh backend through scripted results.
    fn play_scripted(pcm: &ScriptedPcm) -> (Res<PlaybackResult>, Guard, Stamp, Playback) {
        play_scripted_behind(pcm, 0, 0)
    }

    /// As `play_scripted`, with a target delay and audio queued behind the chunk.
    fn play_scripted_behind(
        pcm: &ScriptedPcm,
        target_level: Frames,
        queued_frames: Frames,
    ) -> (Res<PlaybackResult>, Guard, Stamp, Playback) {
        let mut guard = Guard::new(Arc::new(Shared::default()));
        guard.install(&configuration());
        let mut output = chunk();
        guard.process(&mut output);
        let stamp = output.protection.unwrap();
        let mut progress = Playback::new(guard.shared.clone());
        // Only the negotiated ring geometry is used; the null PCM stays idle.
        let (_null, manager) = null_pcm_with_target(target_level);
        let result = play_buffer(
            &mut vec![0; FRAMES * CHANNELS * 3],
            pcm,
            1000.0 / SAMPLE_RATE as f32,
            CHANNELS * 3,
            &manager,
            queued_frames,
            &stamp,
            &mut progress,
        );
        (result, guard, stamp, progress)
    }

    #[test]
    fn healthy_scripted_write_completes_with_playback_credit() {
        let size = ring_frames();
        let pcm = ScriptedPcm::new(
            vec![Ok(true)],
            vec![Ok(FRAMES)],
            vec![Ok(size - FRAMES as Frames)],
        );
        // Dropping the owner would retire its backend before the check.
        let (result, guard, _, _progress) = play_scripted(&pcm);
        assert!(matches!(result, Ok(PlaybackResult::Normal)), "{result:?}");
        assert!(pcm.exhausted());
        assert_eq!(guard.shared.completed_frame_end(), Some(FRAMES as u64));
    }

    #[test]
    fn prepared_start_sleeps_only_for_the_target_not_already_queued() {
        use std::time::Duration;

        let size = ring_frames();
        let prepared = || {
            let mut pcm = ScriptedPcm::new(
                vec![Ok(true)],
                vec![Ok(FRAMES)],
                vec![Ok(size - FRAMES as Frames)],
            );
            pcm.states = RefCell::new(vec![alsa::pcm::State::Prepared as i32].into());
            pcm
        };
        // A cold start has nothing queued and keeps the full 100 ms target
        // sleep (less at most 1 ms of float truncation).
        let target = (SAMPLE_RATE / 10) as Frames;
        let pcm = prepared();
        let start = Instant::now();
        let (result, guard, _, _progress) = play_scripted_behind(&pcm, target, 0);
        assert!(start.elapsed() >= Duration::from_millis(99));
        assert!(matches!(result, Ok(PlaybackResult::Normal)), "{result:?}");
        assert!(pcm.exhausted());
        assert_eq!(guard.shared.completed_frame_end(), Some(FRAMES as u64));
        // A restart whose queue already covers the target adds no sleep. A
        // regression would sleep the whole 2 s target; the bound is loose
        // host slack, not a timing qualification.
        let target = (2 * SAMPLE_RATE) as Frames;
        for queued in [target, target + FRAMES as Frames] {
            let pcm = prepared();
            let start = Instant::now();
            let (result, guard, _, _progress) = play_scripted_behind(&pcm, target, queued);
            assert!(start.elapsed() < Duration::from_secs(1), "{queued}");
            assert!(matches!(result, Ok(PlaybackResult::Normal)), "{result:?}");
            assert!(pcm.exhausted());
            assert_eq!(guard.shared.completed_frame_end(), Some(FRAMES as u64));
        }
    }

    #[test]
    fn xrun_and_suspend_discard_without_retry_before_backend_recovery() {
        let size = ring_frames();
        let partial = 100;
        for errno in [Errno::EPIPE, Errno::ESTRPIPE] {
            // (operation, waits, writes, availability reads, frames accepted first)
            let cases: Vec<(&str, Vec<_>, Vec<_>, Vec<_>, usize)> = vec![
                (
                    "wait",
                    vec![discontinuity("snd_pcm_wait", errno)],
                    vec![],
                    vec![],
                    0,
                ),
                (
                    "write",
                    vec![Ok(true)],
                    vec![discontinuity("snd_pcm_writei", errno)],
                    vec![],
                    0,
                ),
                (
                    "write after a partial write",
                    vec![Ok(true), Ok(true)],
                    vec![Ok(partial), discontinuity("snd_pcm_writei", errno)],
                    vec![Ok(size - partial as Frames)],
                    partial,
                ),
                (
                    "availability read",
                    vec![Ok(true)],
                    vec![Ok(FRAMES)],
                    vec![discontinuity("snd_pcm_avail", errno)],
                    FRAMES,
                ),
            ];
            for (operation, waits, writes, avails, accepted) in cases {
                let pcm = ScriptedPcm::new(waits, writes, avails);
                let (result, mut guard, stamp, mut progress) = play_scripted(&pcm);
                assert!(
                    matches!(result, Ok(PlaybackResult::Discarded)),
                    "{operation}: {errno} was not discarded: {result:?}"
                );
                assert!(pcm.exhausted(), "{operation}: PCM operations after {errno}");
                // A prefix the PCM accepted stays accounted to the old backend,
                // but earns neither consumption nor completed-write credit.
                let old = guard.shared.playback_snapshot().unwrap();
                assert_eq!(old.submitted_frames, accepted as u64, "{operation}");
                assert!(!old.valid && old.source_begin_ns == 0, "{operation}");
                assert_eq!(guard.shared.completed_frame_end(), None, "{operation}");
                // The owner retires the backend before any PCM recovery.
                let trip = guard.trip();
                progress.retire();
                assert!(!stamp.is_stream_current(), "{operation}");
                let (status, statuses) = crossbeam_channel::unbounded();
                assert!(flush_protected_playback(
                    &pcm,
                    &PlaybackChannels {
                        audio: crossbeam_channel::never(),
                        status,
                    }
                ));
                assert!(
                    statuses.is_empty(),
                    "successful recovery must not stop playback"
                );
                guard.backend_wakeup();
                assert!(guard.expected().backend > old.backend, "{operation}");
                let fresh = guard.shared.playback_snapshot().unwrap();
                assert_eq!(
                    (fresh.submitted_frames, fresh.frames),
                    (0, 0),
                    "{operation}"
                );
                assert_eq!(guard.trip(), trip, "{operation}");
                let mut next = chunk();
                guard.process(&mut next);
                assert!(
                    progress.accepts(next.protection.as_ref().unwrap()),
                    "{operation}"
                );
            }
        }
    }

    #[test]
    fn suspension_and_disconnect_at_each_state_check_preserve_write_accounting() {
        let running = alsa::pcm::State::Running as i32;
        for state in [alsa::pcm::State::Suspended as i32, -(Errno::ENODEV as i32)] {
            for states in [
                vec![state],
                vec![running, state],
                vec![running, running, state],
            ] {
                let accepted = if states.len() == 1 { 0 } else { FRAMES };
                let mut pcm = ScriptedPcm::new(
                    if accepted > 0 { vec![Ok(true)] } else { vec![] },
                    if accepted > 0 {
                        vec![Ok(FRAMES)]
                    } else {
                        vec![]
                    },
                    if states.len() == 3 {
                        vec![Ok(ring_frames() - FRAMES as Frames)]
                    } else {
                        vec![]
                    },
                );
                pcm.states = RefCell::new(states.into());
                let (result, guard, stamp, mut progress) = play_scripted(&pcm);
                if state < 0 {
                    let err = result
                        .expect_err("disconnect")
                        .downcast::<alsa::Error>()
                        .unwrap();
                    assert_eq!(
                        (err.func(), err.errno()),
                        ("snd_pcm_state", Errno::ENODEV as i32)
                    );
                } else {
                    assert!(
                        matches!(result, Ok(PlaybackResult::Discarded)),
                        "{result:?}"
                    );
                }
                assert!(pcm.exhausted());
                assert_eq!(
                    guard.shared.playback_snapshot().unwrap().submitted_frames,
                    accepted as u64
                );
                assert_eq!(guard.shared.completed_frame_end(), None);
                progress.retire();
                assert!(!stamp.is_stream_current());
            }
        }
    }

    #[test]
    fn unrelated_pcm_errors_remain_playback_errors() {
        for (operation, errno) in [
            ("snd_pcm_wait", Errno::EIO),
            ("snd_pcm_writei", Errno::ENODEV),
            ("snd_pcm_avail", Errno::EBADFD),
        ] {
            let pcm = match operation {
                "snd_pcm_wait" => {
                    ScriptedPcm::new(vec![Err(failure(operation, errno))], vec![], vec![])
                }
                "snd_pcm_writei" => {
                    ScriptedPcm::new(vec![Ok(true)], vec![Err(failure(operation, errno))], vec![])
                }
                _ => ScriptedPcm::new(
                    vec![Ok(true)],
                    vec![Ok(FRAMES)],
                    vec![Err(failure(operation, errno))],
                ),
            };
            let (result, _, _, _) = play_scripted(&pcm);
            let err = result.expect_err(operation);
            let err = err.downcast_ref::<alsa::Error>().expect("ALSA error");
            assert_eq!(
                (err.func(), err.errno()),
                (operation, errno as i32),
                "{operation} {errno}"
            );
        }
    }

    #[test]
    fn failed_pcm_recovery_after_a_discard_stays_terminal() {
        let (status, statuses) = crossbeam_channel::unbounded();
        let channels = PlaybackChannels {
            audio: crossbeam_channel::never(),
            status,
        };
        assert!(flush_protected_playback(&ScriptedPcm::default(), &channels));
        assert!(statuses.try_recv().is_err());
        let failing = ScriptedPcm {
            prepare: Some(Errno::ENODEV),
            ..Default::default()
        };
        assert!(!flush_protected_playback(&failing, &channels));
        assert!(matches!(
            statuses.try_iter().collect::<Vec<_>>().as_slice(),
            [StatusMessage::PlaybackError(message)] if message.contains("snd_pcm_prepare")
        ));
    }
}

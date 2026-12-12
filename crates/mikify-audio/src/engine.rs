use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crossbeam_channel::{Receiver, Sender};
use parking_lot::RwLock;
use rtrb::RingBuffer;
use tracing::{error, info, warn};

use crate::decoder::AudioDecoderSession;
use crate::dsp::DspProcessor;
use crate::error::{AudioError, AudioErrorPayload};
use crate::pcm::{adapt_pcm, is_lossless_format_mapping, verify_bit_exact_roundtrip, PcmScratch};
use crate::types::{
    AudioDevice, AudioOutputConfig, EnginePlaybackStatus, EqualizerSettings, PipelineReport,
};
use crate::verifier::{build_pipeline_report, VerificationInput};
#[cfg(windows)]
use crate::wasapi_output::{enumerate_render_devices, start_wasapi_stream, ActiveWasapiStream, DeviceWatcher};

#[derive(Debug, Clone)]
pub enum EngineCommand {
    LoadAndPlay {
        path: PathBuf,
        replay_gain_db: f32,
    },
    PreloadNext {
        path: Option<PathBuf>,
        replay_gain_db: f32,
    },
    Pause,
    Resume,
    Stop,
    Seek {
        position_ms: u64,
    },
    SetVolume(f32),
    SetMuted(bool),
    SetEq(EqualizerSettings),
    ConfigureOutput(AudioOutputConfig),
    SelectDevice(Option<String>),
    Shutdown,
}

#[derive(Debug, Clone)]
pub enum EngineEvent {
    StateChanged(EnginePlaybackStatus),
    Position {
        position_ms: u64,
        duration_ms: u64,
        playing: bool,
        emitted_at: u64,
    },
    TrackEnded,
    GaplessTransition,
    FormatChanged(PipelineReport),
    DevicesChanged(Vec<AudioDevice>),
    Error(AudioErrorPayload),
}

pub struct AudioEngine {
    cmd_tx: Sender<EngineCommand>,
    report: Arc<RwLock<PipelineReport>>,
    join_handle: Option<JoinHandle<()>>,
}

impl AudioEngine {
    pub fn start(
        initial_config: AudioOutputConfig,
        event_tx: Sender<EngineEvent>,
    ) -> Result<Self, AudioError> {
        let (cmd_tx, cmd_rx) = crossbeam_channel::unbounded();
        let report = Arc::new(RwLock::new(PipelineReport::default()));
        let report_clone = report.clone();

        let join_handle = thread::Builder::new()
            .name("mikify-audio-engine".into())
            .spawn(move || {
                run_engine_loop(initial_config, cmd_rx, event_tx, report_clone);
            })
            .map_err(|e| AudioError::Wasapi(e.to_string()))?;

        Ok(Self {
            cmd_tx,
            report,
            join_handle: Some(join_handle),
        })
    }

    pub fn send(&self, cmd: EngineCommand) -> Result<(), AudioError> {
        self.cmd_tx.send(cmd).map_err(|_| AudioError::ChannelClosed)
    }

    pub fn pipeline_report(&self) -> PipelineReport {
        self.report.read().clone()
    }

    pub fn list_devices(&self) -> Result<Vec<AudioDevice>, AudioError> {
        #[cfg(windows)]
        {
            enumerate_render_devices()
        }
        #[cfg(not(windows))]
        {
            Ok(Vec::new())
        }
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(EngineCommand::Shutdown);
        if let Some(h) = self.join_handle.take() {
            let _ = h.join();
        }
    }
}

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn run_engine_loop(
    mut config: AudioOutputConfig,
    cmd_rx: Receiver<EngineCommand>,
    event_tx: Sender<EngineEvent>,
    shared_report: Arc<RwLock<PipelineReport>>,
) {
    let (dev_notify_tx, dev_notify_rx) = crossbeam_channel::unbounded::<()>();

    #[cfg(windows)]
    let _watcher = DeviceWatcher::start(move || {
        let _ = dev_notify_tx.send(());
    })
    .ok();

    let mut status = EnginePlaybackStatus::Stopped;
    let mut decoder: Option<AudioDecoderSession> = None;
    let mut next_decoder: Option<(AudioDecoderSession, f32)> = None;
    let mut ring_producer: Option<rtrb::Producer<u8>> = None;
    #[cfg(windows)]
    let mut stream: Option<ActiveWasapiStream> = None;

    let played_frames = Arc::new(AtomicU64::new(0));
    let underruns = Arc::new(AtomicU64::new(0));
    let device_lost = Arc::new(AtomicBool::new(false));

    let mut dsp = DspProcessor::new(48_000, 2);
    let mut scratch = PcmScratch::default();
    let mut pending_offset: usize = 0;

    let mut verified_frames: u64 = 0;
    let mut mismatched_samples: u64 = 0;
    let mut lossless_mapping = false;
    let mut base_position_ms: u64 = 0;
    let mut last_pos_emit = Instant::now();
    let mut last_report_emit = Instant::now();

    let mut emit_report = |ver_input: VerificationInput| {
        let rep = build_pipeline_report(&ver_input);
        *shared_report.write() = rep.clone();
        let _ = event_tx.send(EngineEvent::FormatChanged(rep));
    };

    loop {
        // Check device hot-plug notifications
        if dev_notify_rx.try_recv().is_ok() {
            while dev_notify_rx.try_recv().is_ok() {}
            #[cfg(windows)]
            if let Ok(devs) = enumerate_render_devices() {
                let _ = event_tx.send(EngineEvent::DevicesChanged(devs));
            }
        }

        // Check device-lost flag from render thread
        if device_lost.swap(false, Ordering::AcqRel) {
            warn!("Audio device invalidated; stopping stream and attempting recovery");
            #[cfg(windows)]
            {
                stream.take();
            }
            ring_producer.take();
            let _ = event_tx.send(EngineEvent::Error(AudioError::DeviceLost.to_payload()));
            if let Some(ref dec) = decoder {
                emit_report(VerificationInput {
                    active: false,
                    device_error: Some("Audio device disconnected".into()),
                    unsupported_format: None,
                    source: Some(dec.source_format().clone()),
                    output: None,
                    share_mode: Some(config.share_mode),
                    device_id: config.device_id.clone(),
                    device_name: None,
                    buffer_frames: None,
                    latency_ms: None,
                    dsp_bypassed: dsp.is_bypassed(),
                    lossless_mapping: false,
                    verified_frames: 0,
                    mismatched_samples: 0,
                    underruns: underruns.load(Ordering::Relaxed),
                });
            }
            status = EnginePlaybackStatus::Paused;
            let _ = event_tx.send(EngineEvent::StateChanged(status));
        }

        // Process pending commands (drain all queued commands when playing so slider drags coalesce)
        let first_cmd = if status == EnginePlaybackStatus::Playing {
            cmd_rx.try_recv().ok()
        } else {
            cmd_rx.recv_timeout(Duration::from_millis(50)).ok()
        };

        let mut next_cmd = first_cmd;
        while let Some(cmd) = next_cmd {
            match cmd {
                EngineCommand::Shutdown => return,
                EngineCommand::Stop => {
                    #[cfg(windows)]
                    {
                        stream.take();
                    }
                    ring_producer.take();
                    scratch.out_bytes.clear();
                    pending_offset = 0;
                    decoder = None;
                    next_decoder = None;
                    status = EnginePlaybackStatus::Stopped;
                    base_position_ms = 0;
                    played_frames.store(0, Ordering::Relaxed);
                    let _ = event_tx.send(EngineEvent::StateChanged(status));
                    emit_report(VerificationInput {
                        active: false,
                        device_error: None,
                        unsupported_format: None,
                        source: None,
                        output: None,
                        share_mode: None,
                        device_id: config.device_id.clone(),
                        device_name: None,
                        buffer_frames: None,
                        latency_ms: None,
                        dsp_bypassed: dsp.is_bypassed(),
                        lossless_mapping: false,
                        verified_frames: 0,
                        mismatched_samples: 0,
                        underruns: 0,
                    });
                }
                EngineCommand::Pause => {
                    if status == EnginePlaybackStatus::Playing {
                        #[cfg(windows)]
                        {
                            stream.take();
                        }
                        ring_producer.take();
                        if let Some(ref dec) = decoder {
                            let sr = dec.sample_rate().max(1);
                            base_position_ms +=
                                (played_frames.swap(0, Ordering::Relaxed) * 1000) / sr as u64;
                        }
                        status = EnginePlaybackStatus::Paused;
                        let _ = event_tx.send(EngineEvent::StateChanged(status));
                    }
                }
                EngineCommand::Resume => {
                    if status == EnginePlaybackStatus::Paused {
                        if let Some(ref dec) = decoder {
                            #[cfg(windows)]
                            {
                                let src = dec.source_format().clone();
                                let ring_bytes =
                                    (src.sample_rate as usize) * (src.channels as usize) * 4 / 2;
                                let (prod, cons) = RingBuffer::new(ring_bytes.max(65536));
                                played_frames.store(0, Ordering::Relaxed);
                                underruns.store(0, Ordering::Relaxed);
                                match start_wasapi_stream(
                                    &config,
                                    &src,
                                    cons,
                                    played_frames.clone(),
                                    underruns.clone(),
                                    device_lost.clone(),
                                ) {
                                    Ok(s) => {
                                        ring_producer = Some(prod);
                                        stream = Some(s);
                                        status = EnginePlaybackStatus::Playing;
                                        let _ = event_tx.send(EngineEvent::StateChanged(status));
                                    }
                                    Err(e) => {
                                        let _ = event_tx.send(EngineEvent::Error(e.to_payload()));
                                    }
                                }
                            }
                        }
                    }
                }
                EngineCommand::LoadAndPlay {
                    path,
                    replay_gain_db,
                } => {
                    status = EnginePlaybackStatus::Loading;
                    let _ = event_tx.send(EngineEvent::StateChanged(status));

                    match AudioDecoderSession::open(&path) {
                        Ok(dec) => {
                            let src = dec.source_format().clone();
                            dsp.configure_stream(src.sample_rate, src.channels as usize);
                            dsp.set_replay_gain_db(replay_gain_db);
                            dsp.reset_states();

                            #[cfg(windows)]
                            {
                                stream.take();
                                ring_producer.take();
                                let ring_bytes =
                                    (src.sample_rate as usize) * (src.channels as usize) * 4 / 2;
                                let (prod, cons) = RingBuffer::new(ring_bytes.max(65536));
                                played_frames.store(0, Ordering::Relaxed);
                                underruns.store(0, Ordering::Relaxed);
                                verified_frames = 0;
                                mismatched_samples = 0;
                                base_position_ms = 0;

                                match start_wasapi_stream(
                                    &config,
                                    &src,
                                    cons,
                                    played_frames.clone(),
                                    underruns.clone(),
                                    device_lost.clone(),
                                ) {
                                    Ok(s) => {
                                        info!("Playing {}", path.display());
                                        let dev_id = s.device_id.clone();
                                        let dev_name = s.device_name.clone();
                                        let out_fmt = s.format.clone();
                                        let share_mode = s.share_mode;
                                        let buf_frames = s.buffer_frames;
                                        let lat_ms = s.latency_ms;
                                        stream = Some(s);
                                        ring_producer = Some(prod);
                                        decoder = Some(dec);
                                        next_decoder = None;
                                        scratch.out_bytes.clear();
                                        pending_offset = 0;
                                        status = EnginePlaybackStatus::Playing;
                                        let _ = event_tx.send(EngineEvent::StateChanged(status));
                                        emit_report(VerificationInput {
                                            active: true,
                                            device_error: None,
                                            unsupported_format: None,
                                            source: Some(src),
                                            output: Some(out_fmt),
                                            share_mode: Some(share_mode),
                                            device_id: Some(dev_id),
                                            device_name: Some(dev_name),
                                            buffer_frames: Some(buf_frames),
                                            latency_ms: Some(lat_ms),
                                            dsp_bypassed: dsp.is_bypassed(),
                                            lossless_mapping: false,
                                            verified_frames: 0,
                                            mismatched_samples: 0,
                                            underruns: 0,
                                        });
                                    }
                                    Err(e) => {
                                        let is_unsup =
                                            matches!(e, AudioError::UnsupportedFormat(_));
                                        let msg = e.to_string();
                                        let _ = event_tx.send(EngineEvent::Error(e.to_payload()));
                                        decoder = None;
                                        status = EnginePlaybackStatus::Stopped;
                                        let _ = event_tx.send(EngineEvent::StateChanged(status));
                                        emit_report(VerificationInput {
                                            active: false,
                                            device_error: if is_unsup { None } else { Some(msg.clone()) },
                                            unsupported_format: if is_unsup { Some(msg) } else { None },
                                            source: Some(src),
                                            output: None,
                                            share_mode: Some(config.share_mode),
                                            device_id: config.device_id.clone(),
                                            device_name: None,
                                            buffer_frames: None,
                                            latency_ms: None,
                                            dsp_bypassed: dsp.is_bypassed(),
                                            lossless_mapping: false,
                                            verified_frames: 0,
                                            mismatched_samples: 0,
                                            underruns: 0,
                                        });
                                    }
                                }
                            }
                        }
                        Err(e) => {
                            error!("Failed to open {}: {e}", path.display());
                            let _ = event_tx.send(EngineEvent::Error(e.to_payload()));
                            status = EnginePlaybackStatus::Stopped;
                            let _ = event_tx.send(EngineEvent::StateChanged(status));
                        }
                    }
                }
                EngineCommand::PreloadNext {
                    path,
                    replay_gain_db,
                } => {
                    next_decoder = path.and_then(|p| {
                        AudioDecoderSession::open(&p)
                            .ok()
                            .map(|d| (d, replay_gain_db))
                    });
                }
                EngineCommand::Seek { position_ms } => {
                    if let Some(ref mut dec) = decoder {
                        match dec.seek_ms(position_ms) {
                            Ok(actual_ms) => {
                                base_position_ms = actual_ms;
                                played_frames.store(0, Ordering::Relaxed);
                                scratch.out_bytes.clear();
                                pending_offset = 0;
                                let _ = event_tx.send(EngineEvent::Position {
                                    position_ms: actual_ms,
                                    duration_ms: dec.duration_ms(),
                                    playing: status == EnginePlaybackStatus::Playing,
                                    emitted_at: now_epoch_ms(),
                                });
                            }
                            Err(e) => {
                                let _ = event_tx.send(EngineEvent::Error(e.to_payload()));
                            }
                        }
                    }
                }
                EngineCommand::SetVolume(v) => {
                    dsp.set_volume(v);
                }
                EngineCommand::SetMuted(m) => {
                    dsp.set_muted(m);
                }
                EngineCommand::SetEq(eq) => {
                    dsp.set_eq(eq);
                }
                EngineCommand::ConfigureOutput(new_cfg) => {
                    config = new_cfg;
                    // If currently playing, reopen stream with new config
                    #[cfg(windows)]
                    if status == EnginePlaybackStatus::Playing {
                        if let Some(ref dec) = decoder {
                            let src = dec.source_format().clone();
                            base_position_ms +=
                                (played_frames.swap(0, Ordering::Relaxed) * 1000)
                                    / src.sample_rate.max(1) as u64;
                            stream.take();
                            ring_producer.take();
                            let ring_bytes =
                                (src.sample_rate as usize) * (src.channels as usize) * 4 / 2;
                            let (prod, cons) = RingBuffer::new(ring_bytes.max(65536));
                            if let Ok(s) = start_wasapi_stream(
                                &config,
                                &src,
                                cons,
                                played_frames.clone(),
                                underruns.clone(),
                                device_lost.clone(),
                            ) {
                                ring_producer = Some(prod);
                                stream = Some(s);
                                scratch.out_bytes.clear();
                                pending_offset = 0;
                            }
                        }
                    }
                }
                EngineCommand::SelectDevice(dev_id) => {
                    config.device_id = dev_id;
                }
            }
            next_cmd = cmd_rx.try_recv().ok();
        }

        // Decode and push into ring buffer while playing
        if status == EnginePlaybackStatus::Playing {
            #[cfg(windows)]
            if let (Some(ref mut dec), Some(ref mut prod), Some(ref s)) =
                (&mut decoder, &mut ring_producer, &stream)
            {
                let out_fmt = &s.format;
                let frame_bytes = out_fmt.bytes_per_frame().max(1);

                // Decode next packet only when all pending bytes have been written
                if pending_offset >= scratch.out_bytes.len() && prod.slots() >= 16384 {
                    let src_rate = dec.sample_rate();
                    let src_bits = dec.bits_per_sample();
                    match dec.next_decoded() {
                        Ok(Some(buf)) => {
                            lossless_mapping =
                                is_lossless_format_mapping(&buf, src_bits, out_fmt);

                            adapt_pcm(&buf, src_rate, src_bits, out_fmt, &mut dsp, &mut scratch);
                            pending_offset = 0;

                            if s.share_mode == crate::types::ShareMode::Exclusive
                                && dsp.is_bypassed()
                                && src_rate == out_fmt.sample_rate
                                && lossless_mapping
                            {
                                let (vf, mm) = verify_bit_exact_roundtrip(
                                    &buf,
                                    &scratch.out_bytes,
                                    src_bits,
                                    out_fmt,
                                );
                                verified_frames += vf;
                                mismatched_samples += mm;
                            }
                        }
                        Ok(None) => {
                            // End of current track: check gapless preloaded track
                            if let Some((next_dec, next_rg)) = next_decoder.take() {
                                if next_dec.sample_rate() == out_fmt.sample_rate
                                    && next_dec.channels() == out_fmt.channels
                                {
                                    dsp.set_replay_gain_db(next_rg);
                                    decoder = Some(next_dec);
                                    base_position_ms = 0;
                                    played_frames.store(0, Ordering::Relaxed);
                                    scratch.out_bytes.clear();
                                    pending_offset = 0;
                                    let _ = event_tx.send(EngineEvent::GaplessTransition);
                                    continue;
                                }
                            }
                            let _ = event_tx.send(EngineEvent::TrackEnded);
                            status = EnginePlaybackStatus::Stopped;
                            let _ = event_tx.send(EngineEvent::StateChanged(status));
                        }
                        Err(e) => {
                            let _ = event_tx.send(EngineEvent::Error(e.to_payload()));
                            status = EnginePlaybackStatus::Stopped;
                            let _ = event_tx.send(EngineEvent::StateChanged(status));
                        }
                    }
                }

                // Write any pending bytes to ring buffer (frame-aligned, never dropping on commands)
                if pending_offset < scratch.out_bytes.len() {
                    let avail = (prod.slots() / frame_bytes) * frame_bytes;
                    if avail > 0 {
                        let remaining = scratch.out_bytes.len() - pending_offset;
                        let to_write = avail.min(remaining);
                        if let Ok(mut chunk) = prod.write_chunk(to_write) {
                            let (s1, s2) = chunk.as_mut_slices();
                            let n1 = s1.len();
                            s1.copy_from_slice(&scratch.out_bytes[pending_offset..pending_offset + n1]);
                            if !s2.is_empty() {
                                s2.copy_from_slice(
                                    &scratch.out_bytes[pending_offset + n1..pending_offset + to_write],
                                );
                            }
                            chunk.commit_all();
                            pending_offset += to_write;
                        }
                    } else {
                        thread::sleep(Duration::from_millis(2));
                    }
                } else {
                    thread::sleep(Duration::from_millis(4));
                }

                // Throttled position update (~4 Hz)
                if last_pos_emit.elapsed() >= Duration::from_millis(250) {
                    if let Some(ref dec) = decoder {
                        let sr = out_fmt.sample_rate.max(1) as u64;
                        let pos = base_position_ms
                            + (played_frames.load(Ordering::Relaxed) * 1000) / sr;
                        let _ = event_tx.send(EngineEvent::Position {
                            position_ms: pos.min(dec.duration_ms()),
                            duration_ms: dec.duration_ms(),
                            playing: true,
                            emitted_at: now_epoch_ms(),
                        });
                    }
                    last_pos_emit = Instant::now();
                }

                // Periodic pipeline report refresh (~1 Hz)
                if last_report_emit.elapsed() >= Duration::from_secs(1) {
                    if let Some(ref dec) = decoder {
                        emit_report(VerificationInput {
                            active: true,
                            device_error: None,
                            unsupported_format: None,
                            source: Some(dec.source_format().clone()),
                            output: Some(out_fmt.clone()),
                            share_mode: Some(s.share_mode),
                            device_id: Some(s.device_id.clone()),
                            device_name: Some(s.device_name.clone()),
                            buffer_frames: Some(s.buffer_frames),
                            latency_ms: Some(s.latency_ms),
                            dsp_bypassed: dsp.is_bypassed(),
                            lossless_mapping,
                            verified_frames,
                            mismatched_samples,
                            underruns: underruns.load(Ordering::Relaxed),
                        });
                    }
                    last_report_emit = Instant::now();
                }
            }
        }
    }
}

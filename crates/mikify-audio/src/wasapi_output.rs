#![cfg(windows)]

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use rtrb::Consumer;
use tracing::{debug, error, info, warn};
use wasapi::{
    calculate_period_100ns, initialize_mta, AudioClient, Device, DeviceEnumerator,
    DeviceEventCallbacks, DeviceEventRegistration, Direction, SampleType as WasapiSampleType,
    StreamMode, WasapiError, WaveFormat,
};
use windows::Win32::Foundation::E_INVALIDARG;
use windows::Win32::Media::Audio::{
    AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED, AUDCLNT_E_DEVICE_IN_USE, AUDCLNT_E_DEVICE_INVALIDATED,
    AUDCLNT_E_EXCLUSIVE_MODE_NOT_ALLOWED, AUDCLNT_E_UNSUPPORTED_FORMAT,
};

use crate::error::AudioError;
use crate::types::{AudioDevice, AudioFormat, AudioOutputConfig, SampleType, ShareMode, SourceFormat};

pub fn ensure_com_mta() {
    let _ = initialize_mta();
}

pub fn waveformat_to_audio_format(wf: &WaveFormat) -> AudioFormat {
    let sample_type = match wf.get_subformat() {
        Ok(WasapiSampleType::Float) => SampleType::Float,
        _ => SampleType::Int,
    };
    AudioFormat {
        sample_rate: wf.get_samplespersec(),
        container_bits: wf.get_bitspersample(),
        valid_bits: wf.get_validbitspersample(),
        sample_type,
        channels: wf.get_nchannels(),
    }
}

pub fn enumerate_render_devices() -> Result<Vec<AudioDevice>, AudioError> {
    ensure_com_mta();
    let enumerator = DeviceEnumerator::new().map_err(|e| AudioError::Wasapi(e.to_string()))?;
    let default_id = enumerator
        .get_default_device(Direction::Render)
        .and_then(|d| d.get_id())
        .ok();

    let collection = enumerator
        .get_device_collection(Direction::Render)
        .map_err(|e| AudioError::Wasapi(e.to_string()))?;

    let mut devices = Vec::new();
    for item in &collection {
        let Ok(dev) = item else { continue };
        let Ok(id) = dev.get_id() else { continue };
        let name = dev
            .get_friendlyname()
            .unwrap_or_else(|_| "Audio Output".to_string());
        let mix_format = dev
            .get_iaudioclient()
            .and_then(|c| c.get_mixformat())
            .ok()
            .map(|wf| waveformat_to_audio_format(&wf));
        let is_default = default_id.as_deref() == Some(id.as_str());
        devices.push(AudioDevice {
            id,
            name,
            is_default,
            mix_format,
        });
    }
    Ok(devices)
}

pub struct DeviceWatcher {
    _registration: DeviceEventRegistration,
}

impl DeviceWatcher {
    pub fn start<F>(on_change: F) -> Result<Self, AudioError>
    where
        F: Fn() + Send + Sync + Clone + 'static,
    {
        ensure_com_mta();
        let enumerator = DeviceEnumerator::new().map_err(|e| AudioError::Wasapi(e.to_string()))?;
        let mut callbacks = DeviceEventCallbacks::new();
        let c1 = on_change.clone();
        callbacks.set_device_added_callback(move |_| c1());
        let c2 = on_change.clone();
        callbacks.set_device_removed_callback(move |_| c2());
        let c3 = on_change.clone();
        callbacks.set_default_device_callback(move |_, _, _| c3());
        let c4 = on_change;
        callbacks.set_device_state_callback(move |_, _| c4());

        let reg = enumerator
            .register_notification_callback(callbacks)
            .map_err(|e| AudioError::Wasapi(e.to_string()))?;
        Ok(Self { _registration: reg })
    }
}

fn resolve_device(device_id: Option<&str>) -> Result<(Device, String, String), AudioError> {
    let enumerator = DeviceEnumerator::new().map_err(|e| AudioError::Wasapi(e.to_string()))?;
    let device = match device_id {
        Some(id) => enumerator
            .get_device(id)
            .map_err(|_| AudioError::DeviceNotFound(id.to_string()))?,
        None => enumerator
            .get_default_device(Direction::Render)
            .map_err(|e| AudioError::DeviceNotFound(e.to_string()))?,
    };
    let id = device.get_id().unwrap_or_default();
    let name = device
        .get_friendlyname()
        .unwrap_or_else(|_| "Audio Output".to_string());
    Ok((device, id, name))
}

/// Negotiate an exclusive-mode `WaveFormat` for `source` without resampling.
pub fn negotiate_exclusive_format(
    client: &AudioClient,
    source: &SourceFormat,
) -> Result<WaveFormat, AudioError> {
    let sr = source.sample_rate as usize;
    let ch = source.channels as usize;

    let mut candidates: Vec<WaveFormat> = Vec::new();
    match source.bits_per_sample {
        Some(16) => {
            candidates.push(WaveFormat::new(16, 16, WasapiSampleType::Int, sr, ch, None));
            candidates.push(WaveFormat::new(32, 16, WasapiSampleType::Int, sr, ch, None));
            candidates.push(WaveFormat::new(32, 24, WasapiSampleType::Int, sr, ch, None));
            candidates.push(WaveFormat::new(32, 32, WasapiSampleType::Int, sr, ch, None));
            candidates.push(WaveFormat::new(24, 24, WasapiSampleType::Int, sr, ch, None));
        }
        Some(24) => {
            candidates.push(WaveFormat::new(24, 24, WasapiSampleType::Int, sr, ch, None));
            candidates.push(WaveFormat::new(32, 24, WasapiSampleType::Int, sr, ch, None));
            candidates.push(WaveFormat::new(32, 32, WasapiSampleType::Int, sr, ch, None));
        }
        Some(32) => {
            if source.sample_format == "f32" {
                candidates.push(WaveFormat::new(32, 32, WasapiSampleType::Float, sr, ch, None));
            }
            candidates.push(WaveFormat::new(32, 32, WasapiSampleType::Int, sr, ch, None));
        }
        _ => {
            // Lossy codecs (MP3/AAC/Vorbis) decode to f32 or s16; try 32-bit float, then 24-in-32, then 16-bit int.
            candidates.push(WaveFormat::new(32, 32, WasapiSampleType::Float, sr, ch, None));
            candidates.push(WaveFormat::new(32, 24, WasapiSampleType::Int, sr, ch, None));
            candidates.push(WaveFormat::new(16, 16, WasapiSampleType::Int, sr, ch, None));
        }
    }

    for cand in &candidates {
        if let Ok(accepted) = client.is_supported_exclusive_with_quirks(cand) {
            return Ok(accepted);
        }
    }

    // Fallback: if the DAC/speaker (e.g. Edifier M60) does not support the source sample rate
    // in Exclusive Mode, negotiate Exclusive Mode at a supported hardware rate so we still
    // bypass the Windows Audio Mixer and resample cleanly in Mikify.
    let fallback_rates = [96_000_usize, 48_000, 88_200, 192_000, 44_100];
    for &rate in &fallback_rates {
        if rate == sr {
            continue;
        }
        let fb_cands = [
            WaveFormat::new(32, 24, WasapiSampleType::Int, rate, ch, None),
            WaveFormat::new(24, 24, WasapiSampleType::Int, rate, ch, None),
            WaveFormat::new(32, 32, WasapiSampleType::Int, rate, ch, None),
            WaveFormat::new(16, 16, WasapiSampleType::Int, rate, ch, None),
            WaveFormat::new(32, 32, WasapiSampleType::Float, rate, ch, None),
        ];
        for cand in &fb_cands {
            if let Ok(accepted) = client.is_supported_exclusive_with_quirks(cand) {
                return Ok(accepted);
            }
        }
    }

    Err(AudioError::UnsupportedFormat(format!(
        "Device does not support {} Hz / {} ch ({:?}-bit) in Exclusive Mode",
        source.sample_rate, source.channels, source.bits_per_sample
    )))
}

pub struct ActiveWasapiStream {
    pub format: AudioFormat,
    pub share_mode: ShareMode,
    pub device_id: String,
    pub device_name: String,
    pub buffer_frames: u32,
    pub latency_ms: f64,
    stop_flag: Arc<AtomicBool>,
    join_handle: Option<JoinHandle<()>>,
}

impl ActiveWasapiStream {
    pub fn stop(mut self) {
        self.stop_flag.store(true, Ordering::Release);
        if let Some(h) = self.join_handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for ActiveWasapiStream {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::Release);
        if let Some(h) = self.join_handle.take() {
            let _ = h.join();
        }
    }
}

pub fn start_wasapi_stream(
    config: &AudioOutputConfig,
    source: &SourceFormat,
    mut ring_consumer: Consumer<u8>,
    played_frames: Arc<AtomicU64>,
    underruns: Arc<AtomicU64>,
    device_lost: Arc<AtomicBool>,
) -> Result<ActiveWasapiStream, AudioError> {
    let config = config.clone();
    let source = source.clone();
    let stop_flag = Arc::new(AtomicBool::new(false));
    let thread_stop = stop_flag.clone();
    let (init_tx, init_rx) = crossbeam_channel::bounded::<Result<(AudioFormat, ShareMode, String, String, u32, f64), AudioError>>(1);

    let join_handle = thread::Builder::new()
        .name("mikify-wasapi-render".into())
        .spawn(move || {
            ensure_com_mta();
            let init_res = (|| -> Result<_, AudioError> {
                let (device, device_id, device_name) = resolve_device(config.device_id.as_deref())?;
                let mut audio_client = device
                    .get_iaudioclient()
                    .map_err(|e| AudioError::Wasapi(e.to_string()))?;

                let (wave_format, actual_share_mode) = match config.share_mode {
                    ShareMode::Exclusive => match negotiate_exclusive_format(&audio_client, &source) {
                        Ok(wf) => (wf, ShareMode::Exclusive),
                        Err(err) => {
                            if config.fallback_to_shared {
                                warn!("Exclusive negotiation failed ({err}); falling back to Shared Mode");
                                let mix = audio_client
                                    .get_mixformat()
                                    .map_err(|e| AudioError::Wasapi(e.to_string()))?;
                                (mix, ShareMode::Shared)
                            } else {
                                return Err(err);
                            }
                        }
                    },
                    ShareMode::Shared => {
                        let mix = audio_client
                            .get_mixformat()
                            .map_err(|e| AudioError::Wasapi(e.to_string()))?;
                        (mix, ShareMode::Shared)
                    }
                };

                let (def_period, min_period) = audio_client
                    .get_device_period()
                    .map_err(|e| AudioError::Wasapi(e.to_string()))?;
                let requested_hns = (config.buffer_ms.clamp(20, 500) as i64) * 10_000;

                let use_events = match actual_share_mode {
                    ShareMode::Exclusive => {
                        let aligned_period = audio_client
                            .calculate_aligned_period_near(
                                requested_hns.max(min_period * 2),
                                Some(128),
                                &wave_format,
                            )
                            .unwrap_or(def_period.max(min_period));
                        let mode = StreamMode::EventsExclusive {
                            period_hns: aligned_period,
                        };
                        match audio_client.initialize_client(&wave_format, Direction::Render, mode, None) {
                            Ok(()) => true,
                            Err(WasapiError::Windows(werr))
                                if werr.code() == AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED =>
                            {
                                let buf_frames = audio_client
                                    .get_buffer_size()
                                    .map_err(|e| AudioError::Wasapi(e.to_string()))?;
                                let aligned = calculate_period_100ns(
                                    buf_frames as i64,
                                    wave_format.get_samplespersec() as i64,
                                );
                                audio_client = device
                                    .get_iaudioclient()
                                    .map_err(|e| AudioError::Wasapi(e.to_string()))?;
                                let retry_mode = StreamMode::EventsExclusive {
                                    period_hns: aligned,
                                };
                                audio_client
                                    .initialize_client(&wave_format, Direction::Render, retry_mode, None)
                                    .map_err(map_wasapi_err)?;
                                true
                            }
                            Err(WasapiError::Windows(werr))
                                if werr.code() == AUDCLNT_E_DEVICE_IN_USE
                                    || werr.code() == AUDCLNT_E_EXCLUSIVE_MODE_NOT_ALLOWED
                                    || werr.code() == AUDCLNT_E_UNSUPPORTED_FORMAT =>
                            {
                                return Err(map_wasapi_err(WasapiError::Windows(werr)));
                            }
                            Err(e) => {
                                debug!("EventsExclusive init failed ({e}); trying PollingExclusive");
                                audio_client = device
                                    .get_iaudioclient()
                                    .map_err(|e| AudioError::Wasapi(e.to_string()))?;
                                let poll_mode = StreamMode::PollingExclusive {
                                    buffer_duration_hns: aligned_period,
                                    period_hns: aligned_period,
                                };
                                audio_client
                                    .initialize_client(&wave_format, Direction::Render, poll_mode, None)
                                    .map_err(map_wasapi_err)?;
                                false
                            }
                        }
                    }
                    ShareMode::Shared => {
                        let mode = StreamMode::EventsShared {
                            autoconvert: false,
                            buffer_duration_hns: requested_hns.max(def_period),
                        };
                        match audio_client.initialize_client(&wave_format, Direction::Render, mode, None) {
                            Ok(()) => true,
                            Err(_) => {
                                audio_client = device
                                    .get_iaudioclient()
                                    .map_err(|e| AudioError::Wasapi(e.to_string()))?;
                                let poll_mode = StreamMode::PollingShared {
                                    autoconvert: false,
                                    buffer_duration_hns: requested_hns.max(def_period),
                                };
                                audio_client
                                    .initialize_client(&wave_format, Direction::Render, poll_mode, None)
                                    .map_err(map_wasapi_err)?;
                                false
                            }
                        }
                    }
                };

                let buffer_frames = audio_client
                    .get_buffer_size()
                    .map_err(|e| AudioError::Wasapi(e.to_string()))?;
                let format = waveformat_to_audio_format(&wave_format);
                let latency_ms = (buffer_frames as f64 / format.sample_rate as f64) * 1000.0;
                let event_handle = if use_events {
                    Some(
                        audio_client
                            .set_get_eventhandle()
                            .map_err(|e| AudioError::Wasapi(e.to_string()))?,
                    )
                } else {
                    None
                };
                let render_client = audio_client
                    .get_audiorenderclient()
                    .map_err(|e| AudioError::Wasapi(e.to_string()))?;

                Ok((
                    audio_client,
                    render_client,
                    event_handle,
                    format,
                    actual_share_mode,
                    device_id,
                    device_name,
                    buffer_frames,
                    latency_ms,
                ))
            })();

            let (
                audio_client,
                render_client,
                event_handle,
                format,
                actual_share_mode,
                device_id,
                device_name,
                buffer_frames,
                latency_ms,
            ) = match init_res {
                Ok(v) => v,
                Err(e) => {
                    let _ = init_tx.send(Err(e));
                    return;
                }
            };

            let bytes_per_frame = format.bytes_per_frame();
            let mut scratch = vec![0u8; (buffer_frames as usize) * bytes_per_frame];

            if let Ok(avail) = audio_client.get_available_space_in_frames() {
                let n = (avail as usize).min(buffer_frames as usize) * bytes_per_frame;
                if n > 0 {
                    let _ = render_client.write_to_device(&scratch[..n], None);
                }
            }

            if let Err(e) = audio_client.start_stream() {
                let _ = init_tx.send(Err(AudioError::Wasapi(e.to_string())));
                return;
            }

            info!(
                "WASAPI stream started: {:?} {} Hz {} ch {}({} valid) bits on '{}'",
                actual_share_mode,
                format.sample_rate,
                format.channels,
                format.container_bits,
                format.valid_bits,
                device_name
            );

            let _ = init_tx.send(Ok((
                format.clone(),
                actual_share_mode,
                device_id,
                device_name,
                buffer_frames,
                latency_ms,
            )));

            let poll_sleep = Duration::from_millis((config.buffer_ms / 4).clamp(5, 25) as u64);
            let fade_total_frames = ((format.sample_rate as usize) * 220 / 1000).max(1);
            let mut fade_in_done: usize = 0;
            let mut fading_out = false;
            let mut fade_out_done: usize = 0;

            // Real-time audio render loop: NO file I/O, NO heap allocation, NO blocking locks.
            loop {
                if !fading_out && thread_stop.load(Ordering::Acquire) {
                    fading_out = true;
                }
                if fading_out && fade_out_done >= fade_total_frames {
                    thread::sleep(Duration::from_millis(config.buffer_ms.clamp(20, 80) as u64));
                    break;
                }

                if let Some(ref h_event) = event_handle {
                    if h_event.wait_for_event(500).is_err() {
                        if thread_stop.load(Ordering::Acquire) {
                            break;
                        }
                        continue;
                    }
                } else {
                    thread::sleep(poll_sleep);
                }

                let avail_frames = match audio_client.get_available_space_in_frames() {
                    Ok(f) => f as usize,
                    Err(WasapiError::Windows(w)) if w.code() == AUDCLNT_E_DEVICE_INVALIDATED => {
                        device_lost.store(true, Ordering::Release);
                        break;
                    }
                    Err(_) => break,
                };

                if avail_frames == 0 {
                    continue;
                }

                let frames_to_write = avail_frames.min(buffer_frames as usize);
                let bytes_needed = frames_to_write * bytes_per_frame;
                let avail_bytes = ring_consumer.slots();

                if avail_bytes >= bytes_needed {
                    if let Ok(chunk) = ring_consumer.read_chunk(bytes_needed) {
                        let (s1, s2) = chunk.as_slices();
                        scratch[..s1.len()].copy_from_slice(s1);
                        if !s2.is_empty() {
                            scratch[s1.len()..bytes_needed].copy_from_slice(s2);
                        }
                        chunk.commit_all();
                    }
                } else {
                    if avail_bytes > 0 {
                        if let Ok(chunk) = ring_consumer.read_chunk(avail_bytes) {
                            let (s1, s2) = chunk.as_slices();
                            scratch[..s1.len()].copy_from_slice(s1);
                            if !s2.is_empty() {
                                scratch[s1.len()..avail_bytes].copy_from_slice(s2);
                            }
                            chunk.commit_all();
                        }
                    }
                    scratch[avail_bytes..bytes_needed].fill(0);
                    if !fading_out {
                        underruns.fetch_add(1, Ordering::Relaxed);
                    }
                }

                if fading_out {
                    let start_t = fade_out_done as f32 / fade_total_frames as f32;
                    fade_out_done = (fade_out_done + frames_to_write).min(fade_total_frames);
                    let end_t = fade_out_done as f32 / fade_total_frames as f32;
                    apply_gain_ramp(&mut scratch[..bytes_needed], &format, start_t, end_t, false);
                } else if fade_in_done < fade_total_frames {
                    let start_t = fade_in_done as f32 / fade_total_frames as f32;
                    fade_in_done = (fade_in_done + frames_to_write).min(fade_total_frames);
                    let end_t = fade_in_done as f32 / fade_total_frames as f32;
                    apply_gain_ramp(&mut scratch[..bytes_needed], &format, start_t, end_t, true);
                }

                match render_client.write_to_device(&scratch[..bytes_needed], None) {
                    Ok(()) => {
                        played_frames.fetch_add(frames_to_write as u64, Ordering::Relaxed);
                    }
                    Err(WasapiError::Windows(w)) if w.code() == AUDCLNT_E_DEVICE_INVALIDATED => {
                        device_lost.store(true, Ordering::Release);
                        break;
                    }
                    Err(e) => {
                        error!("WASAPI write_to_device error: {e}");
                        break;
                    }
                }
            }

            let _ = audio_client.stop_stream();
        })
        .map_err(|e| AudioError::Wasapi(e.to_string()))?;

    let (format, share_mode, device_id, device_name, buffer_frames, latency_ms) = init_rx
        .recv()
        .map_err(|_| AudioError::Wasapi("WASAPI render thread exited during init".into()))??;

    Ok(ActiveWasapiStream {
        format,
        share_mode,
        device_id,
        device_name,
        buffer_frames,
        latency_ms,
        stop_flag,
        join_handle: Some(join_handle),
    })
}

fn apply_gain_ramp(buf: &mut [u8], format: &AudioFormat, start_t: f32, end_t: f32, fade_in: bool) {
    let ch = format.channels.max(1) as usize;
    let bps = format.bytes_per_sample();
    if bps == 0 {
        return;
    }
    let total_frames = buf.len() / (ch * bps);
    if total_frames == 0 {
        return;
    }
    let denom = total_frames.max(1) as f32;
    for frame in 0..total_frames {
        let t = (start_t + (end_t - start_t) * (frame as f32 / denom)).clamp(0.0, 1.0);
        let eased = 0.5 - 0.5 * (std::f32::consts::PI * t).cos();
        let g = if fade_in { eased } else { 1.0 - eased };
        let base = frame * ch * bps;
        for c in 0..ch {
            let off = base + c * bps;
            match (format.sample_type, format.container_bits) {
                (SampleType::Int, 16) => {
                    let s = i16::from_le_bytes([buf[off], buf[off + 1]]);
                    let v = (s as f32 * g).round().clamp(i16::MIN as f32, i16::MAX as f32) as i16;
                    buf[off..off + 2].copy_from_slice(&v.to_le_bytes());
                }
                (SampleType::Int, 24) => {
                    let sign = if buf[off + 2] & 0x80 != 0 { 0xFF } else { 0x00 };
                    let s = i32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], sign]);
                    let v = (s as f32 * g).round().clamp(-8_388_608.0, 8_388_607.0) as i32;
                    buf[off..off + 3].copy_from_slice(&v.to_le_bytes()[0..3]);
                }
                (SampleType::Int, 32) => {
                    let s = i32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]]);
                    let v = ((s as f64) * (g as f64)).round().clamp(i32::MIN as f64, i32::MAX as f64) as i32;
                    buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
                }
                (SampleType::Float, 32) => {
                    let s = f32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]]);
                    let v = s * g;
                    buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
                }
                _ => {}
            }
        }
    }
}

fn map_wasapi_err(err: WasapiError) -> AudioError {
    match err {
        WasapiError::UnsupportedFormat => AudioError::UnsupportedFormat(err.to_string()),
        WasapiError::Windows(w) => match w.code() {
            AUDCLNT_E_DEVICE_IN_USE => AudioError::DeviceInUse,
            AUDCLNT_E_DEVICE_INVALIDATED => AudioError::DeviceLost,
            AUDCLNT_E_EXCLUSIVE_MODE_NOT_ALLOWED => AudioError::ExclusiveNotAllowed,
            AUDCLNT_E_UNSUPPORTED_FORMAT => AudioError::UnsupportedFormat(w.message()),
            E_INVALIDARG => AudioError::Wasapi(format!("Invalid argument: {}", w.message())),
            _ => AudioError::Wasapi(w.message()),
        },
        other => AudioError::Wasapi(other.to_string()),
    }
}

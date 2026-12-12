use std::path::PathBuf;

use mikify_audio::{EngineCommand, EnginePlaybackStatus};
use tauri::{AppHandle, Emitter, State};

#[cfg(desktop)]
use crate::media_controls::update_smtc_metadata;
use crate::queue::{QueueState, RepeatMode};
use crate::state::{AppState, PlaybackState};

pub fn start_track_playback(app: &AppHandle, state: &AppState, track: &mikify_library::Track) {
    let rg = state.replay_gain_for(track);
    *state.position_ms.write() = 0;
    let _ = state.engine.send(EngineCommand::LoadAndPlay {
        path: PathBuf::from(&track.path),
        replay_gain_db: rg,
    });
    let _ = state.db.record_play(track.id);

    // Preload next track for gapless playback if enabled
    if state.settings.read().gapless {
        if let Some(next_t) = state.queue.read().peek_next() {
            let next_rg = state.replay_gain_for(next_t);
            let _ = state.engine.send(EngineCommand::PreloadNext {
                path: Some(PathBuf::from(&next_t.path)),
                replay_gain_db: next_rg,
            });
        }
    }

    #[cfg(desktop)]
    update_smtc_metadata(state, Some(track));
    let _ = app.emit("track_changed", Some(track.clone()));
    let _ = app.emit("playback_state_changed", state.playback_state());
}

#[tauri::command]
pub async fn play_track(
    app: AppHandle,
    state: State<'_, AppState>,
    track_id: i64,
    context: Option<Vec<i64>>,
) -> Result<(), String> {
    let track = state
        .db
        .get_track(track_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("Track {track_id} not found"))?;

    let queue_tracks = if let Some(ids) = context {
        let mut list = Vec::with_capacity(ids.len());
        for id in ids {
            if let Ok(Some(t)) = state.db.get_track(id) {
                list.push(t);
            }
        }
        list
    } else {
        vec![track.clone()]
    };

    let start_idx = queue_tracks
        .iter()
        .position(|t| t.id == track_id)
        .unwrap_or(0);

    {
        let mut q = state.queue.write();
        q.set_queue(queue_tracks, start_idx);
        let _ = app.emit("queue_changed", q.snapshot());
    }

    start_track_playback(&app, &state, &track);
    Ok(())
}

#[tauri::command]
pub async fn play_queue_index(
    app: AppHandle,
    state: State<'_, AppState>,
    index: usize,
) -> Result<(), String> {
    let track = {
        let mut q = state.queue.write();
        let t = q.play_index(index).cloned();
        let _ = app.emit("queue_changed", q.snapshot());
        t
    };
    if let Some(t) = track {
        start_track_playback(&app, &state, &t);
    }
    Ok(())
}

#[tauri::command]
pub async fn pause_playback(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    state
        .engine
        .send(EngineCommand::Pause)
        .map_err(|e| e.to_string())?;
    *state.status.write() = EnginePlaybackStatus::Paused;
    let _ = app.emit("playback_state_changed", state.playback_state());
    Ok(())
}

#[tauri::command]
pub async fn resume_playback(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    state
        .engine
        .send(EngineCommand::Resume)
        .map_err(|e| e.to_string())?;
    *state.status.write() = EnginePlaybackStatus::Playing;
    let _ = app.emit("playback_state_changed", state.playback_state());
    Ok(())
}

#[tauri::command]
pub async fn toggle_playback(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let cur = *state.status.read();
    match cur {
        EnginePlaybackStatus::Playing => pause_playback(app, state).await,
        EnginePlaybackStatus::Paused => resume_playback(app, state).await,
        EnginePlaybackStatus::Stopped => {
            let cur_track = state.queue.read().current().cloned();
            if let Some(t) = cur_track {
                start_track_playback(&app, &state, &t);
            }
            Ok(())
        }
        EnginePlaybackStatus::Loading => Ok(()),
    }
}

#[tauri::command]
pub async fn stop_playback(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    state
        .engine
        .send(EngineCommand::Stop)
        .map_err(|e| e.to_string())?;
    *state.status.write() = EnginePlaybackStatus::Stopped;
    *state.position_ms.write() = 0;
    let _ = app.emit("playback_state_changed", state.playback_state());
    Ok(())
}

#[tauri::command]
pub async fn next_track(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let next = {
        let mut q = state.queue.write();
        let t = q.advance_next().cloned();
        let _ = app.emit("queue_changed", q.snapshot());
        t
    };
    if let Some(t) = next {
        start_track_playback(&app, &state, &t);
    } else {
        stop_playback(app, state).await?;
    }
    Ok(())
}

#[tauri::command]
pub async fn previous_track(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    if *state.position_ms.read() > 3000 {
        return seek_track(state, 0).await;
    }
    let prev = {
        let mut q = state.queue.write();
        let t = q.advance_prev().cloned();
        let _ = app.emit("queue_changed", q.snapshot());
        t
    };
    if let Some(t) = prev {
        start_track_playback(&app, &state, &t);
    }
    Ok(())
}

#[tauri::command]
pub async fn seek_track(state: State<'_, AppState>, position_ms: u64) -> Result<(), String> {
    *state.position_ms.write() = position_ms;
    state
        .engine
        .send(EngineCommand::Seek { position_ms })
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn set_volume(
    app: AppHandle,
    state: State<'_, AppState>,
    volume: f32,
) -> Result<(), String> {
    let v = volume.clamp(0.0, 1.0);
    *state.volume.write() = v;
    state
        .engine
        .send(EngineCommand::SetVolume(v))
        .map_err(|e| e.to_string())?;
    let _ = app.emit("playback_state_changed", state.playback_state());
    Ok(())
}

#[tauri::command]
pub async fn set_muted(
    app: AppHandle,
    state: State<'_, AppState>,
    muted: bool,
) -> Result<(), String> {
    *state.muted.write() = muted;
    state
        .engine
        .send(EngineCommand::SetMuted(muted))
        .map_err(|e| e.to_string())?;
    let _ = app.emit("playback_state_changed", state.playback_state());
    Ok(())
}

#[tauri::command]
pub async fn set_shuffle(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<(), String> {
    state.queue.write().set_shuffle(enabled);
    let _ = app.emit("playback_state_changed", state.playback_state());
    Ok(())
}

#[tauri::command]
pub async fn set_repeat(
    app: AppHandle,
    state: State<'_, AppState>,
    mode: RepeatMode,
) -> Result<(), String> {
    state.queue.write().set_repeat(mode);
    let _ = app.emit("playback_state_changed", state.playback_state());
    Ok(())
}

#[tauri::command]
pub async fn get_playback_state(state: State<'_, AppState>) -> Result<PlaybackState, String> {
    Ok(state.playback_state())
}

#[tauri::command]
pub async fn get_queue(state: State<'_, AppState>) -> Result<QueueState, String> {
    Ok(state.queue.read().snapshot())
}

#[tauri::command]
pub async fn enqueue_tracks(
    app: AppHandle,
    state: State<'_, AppState>,
    track_ids: Vec<i64>,
    play_next: bool,
) -> Result<(), String> {
    let mut tracks = Vec::with_capacity(track_ids.len());
    for id in track_ids {
        if let Ok(Some(t)) = state.db.get_track(id) {
            tracks.push(t);
        }
    }
    let mut q = state.queue.write();
    q.enqueue(tracks, play_next);
    let _ = app.emit("queue_changed", q.snapshot());
    Ok(())
}

#[tauri::command]
pub async fn remove_from_queue(
    app: AppHandle,
    state: State<'_, AppState>,
    index: usize,
) -> Result<(), String> {
    let mut q = state.queue.write();
    q.remove(index);
    let _ = app.emit("queue_changed", q.snapshot());
    Ok(())
}

#[tauri::command]
pub async fn move_queue_item(
    app: AppHandle,
    state: State<'_, AppState>,
    from: usize,
    to: usize,
) -> Result<(), String> {
    let mut q = state.queue.write();
    q.move_item(from, to);
    let _ = app.emit("queue_changed", q.snapshot());
    Ok(())
}

#[tauri::command]
pub async fn clear_queue(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let mut q = state.queue.write();
    q.clear();
    let _ = app.emit("queue_changed", q.snapshot());
    Ok(())
}

#[tauri::command]
pub fn update_media_session(
    state: State<'_, AppState>,
    title: Option<String>,
    artist: Option<String>,
    album: Option<String>,
    cover_url: Option<String>,
    is_playing: bool,
    duration_ms: Option<u64>,
) -> Result<(), String> {
    #[cfg(desktop)]
    {
        crate::media_controls::update_smtc_custom(
            &state,
            title.as_deref(),
            artist.as_deref(),
            album.as_deref(),
            cover_url.as_deref(),
            is_playing,
            duration_ms,
        );
    }
    #[cfg(not(desktop))]
    let _ = (state, title, artist, album, cover_url, is_playing, duration_ms);
    Ok(())
}

#[tauri::command]
pub async fn decode_local_for_usb(
    path: String,
    target_bit_depth: Option<u16>,
    on_chunk: tauri::ipc::Channel<Vec<u8>>,
) -> Result<mikify_audio::SourceFormat, String> {
    use mikify_audio::decoder::AudioDecoderSession;
    use mikify_audio::dsp::DspProcessor;
    use mikify_audio::pcm::{adapt_pcm, PcmScratch};
    use mikify_audio::{AudioFormat, SampleType};

    let mut decoder = AudioDecoderSession::open(std::path::Path::new(&path))
        .map_err(|e| format!("Decoder open failed: {e}"))?;
    let src = decoder.source_format().clone();
    let req_bits = target_bit_depth
        .unwrap_or_else(|| src.bits_per_sample.unwrap_or(16))
        .clamp(16, 32);
    let target_fmt = AudioFormat {
        sample_rate: src.sample_rate,
        channels: src.channels.max(1),
        valid_bits: req_bits,
        container_bits: if req_bits <= 16 { 16 } else { 32 },
        sample_type: SampleType::Int,
    };

    tokio::task::spawn_blocking(move || {
        let mut scratch = PcmScratch::default();
        let mut dsp = DspProcessor::new(src.sample_rate, src.channels.max(1) as usize);
        loop {
            match decoder.next_decoded() {
                Ok(Some(buf)) => {
                    adapt_pcm(&buf, src.sample_rate, src.bits_per_sample, &target_fmt, &mut dsp, &mut scratch);
                    if !scratch.out_bytes.is_empty() {
                        if on_chunk.send(scratch.out_bytes.clone()).is_err() {
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(18));
                    }
                }
                Ok(None) | Err(_) => break,
            }
        }
    });

    Ok(src)
}

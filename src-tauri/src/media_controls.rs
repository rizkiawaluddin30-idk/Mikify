use mikify_audio::{EngineCommand, EnginePlaybackStatus};
use mikify_library::Track;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, PlatformConfig};
use tauri::{AppHandle, Emitter, Manager};

use crate::commands::playback::start_track_playback;
use crate::state::AppState;

fn path_to_file_url(path: &str) -> String {
    if path.starts_with("http://") || path.starts_with("https://") || path.starts_with("file://") {
        return path.to_string();
    }
    let normalized = path.replace('\\', "/");
    if normalized.starts_with('/') {
        format!("file://{normalized}")
    } else {
        format!("file:///{normalized}")
    }
}

pub fn init_media_controls(app: &AppHandle) -> Option<MediaControls> {
    let win = app.get_webview_window("main")?;
    let handle = win.window_handle().ok()?;
    let hwnd = match handle.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get() as *mut std::ffi::c_void),
        _ => None,
    };

    let config = PlatformConfig {
        dbus_name: "mikify",
        display_name: "Mikify",
        hwnd,
    };

    let mut controls = MediaControls::new(config).ok()?;
    let app_handle = app.clone();
    controls
        .attach(move |event: MediaControlEvent| {
            let state = app_handle.state::<AppState>();
            let cur = *state.status.read();
            let local_active =
                matches!(cur, EnginePlaybackStatus::Playing | EnginePlaybackStatus::Paused);

            if !local_active {
                let action = match event {
                    MediaControlEvent::Play => Some("play"),
                    MediaControlEvent::Pause => Some("pause"),
                    MediaControlEvent::Toggle => Some("toggle"),
                    MediaControlEvent::Next => Some("next"),
                    MediaControlEvent::Previous => Some("prev"),
                    MediaControlEvent::Stop => Some("pause"),
                    _ => None,
                };
                if let Some(act) = action {
                    let _ = app_handle.emit("media_control_action", act);
                }
                return;
            }

            match event {
                MediaControlEvent::Play => {
                    let _ = state.engine.send(EngineCommand::Resume);
                }
                MediaControlEvent::Pause => {
                    let _ = state.engine.send(EngineCommand::Pause);
                }
                MediaControlEvent::Toggle => match cur {
                    EnginePlaybackStatus::Playing => {
                        let _ = state.engine.send(EngineCommand::Pause);
                    }
                    EnginePlaybackStatus::Paused => {
                        let _ = state.engine.send(EngineCommand::Resume);
                    }
                    _ => {}
                },
                MediaControlEvent::Next => {
                    let next_t = state.queue.write().advance_next().cloned();
                    if let Some(t) = next_t {
                        start_track_playback(&app_handle, &state, &t);
                    }
                }
                MediaControlEvent::Previous => {
                    let prev_t = state.queue.write().advance_prev().cloned();
                    if let Some(t) = prev_t {
                        start_track_playback(&app_handle, &state, &t);
                    }
                }
                MediaControlEvent::Stop => {
                    let _ = state.engine.send(EngineCommand::Stop);
                }
                _ => {}
            }
        })
        .ok()?;

    Some(controls)
}

pub fn update_smtc_metadata(state: &AppState, track: Option<&Track>) {
    let mut guard = state.media_controls.lock();
    if let Some(ref mut controls) = *guard {
        if let Some(t) = track {
            let cover = t
                .artwork_path
                .as_deref()
                .or(t.artwork_thumb_path.as_deref())
                .map(path_to_file_url);
            let _ = controls.set_metadata(MediaMetadata {
                title: Some(&t.title),
                artist: Some(&t.artist_name),
                album: Some(&t.album_title),
                duration: Some(std::time::Duration::from_millis(t.duration_ms)),
                cover_url: cover.as_deref(),
            });
            let _ = controls.set_playback(MediaPlayback::Playing { progress: None });
        } else {
            let _ = controls.set_playback(MediaPlayback::Stopped);
        }
    }
}

pub fn update_smtc_custom(
    state: &AppState,
    title: Option<&str>,
    artist: Option<&str>,
    album: Option<&str>,
    cover_url: Option<&str>,
    is_playing: bool,
    duration_ms: Option<u64>,
) {
    let mut guard = state.media_controls.lock();
    if let Some(ref mut controls) = *guard {
        if let Some(t) = title {
            let cover = cover_url.map(path_to_file_url);
            let _ = controls.set_metadata(MediaMetadata {
                title: Some(t),
                artist,
                album,
                duration: duration_ms.map(std::time::Duration::from_millis),
                cover_url: cover.as_deref(),
            });
            if is_playing {
                let _ = controls.set_playback(MediaPlayback::Playing { progress: None });
            } else {
                let _ = controls.set_playback(MediaPlayback::Paused { progress: None });
            }
        } else {
            let _ = controls.set_playback(MediaPlayback::Stopped);
        }
    }
}

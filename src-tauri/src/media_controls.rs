use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use mikify_audio::{EngineCommand, EnginePlaybackStatus};
use mikify_library::Track;
use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, PlatformConfig};
use tauri::{AppHandle, Manager};

use crate::commands::playback::start_track_playback;
use crate::state::AppState;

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
            match event {
                MediaControlEvent::Play => {
                    let _ = state.engine.send(EngineCommand::Resume);
                }
                MediaControlEvent::Pause => {
                    let _ = state.engine.send(EngineCommand::Pause);
                }
                MediaControlEvent::Toggle => {
                    let cur = *state.status.read();
                    match cur {
                        EnginePlaybackStatus::Playing => {
                            let _ = state.engine.send(EngineCommand::Pause);
                        }
                        EnginePlaybackStatus::Paused => {
                            let _ = state.engine.send(EngineCommand::Resume);
                        }
                        _ => {}
                    }
                }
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
            let _ = controls.set_metadata(MediaMetadata {
                title: Some(&t.title),
                artist: Some(&t.artist_name),
                album: Some(&t.album_title),
                duration: Some(std::time::Duration::from_millis(t.duration_ms)),
                cover_url: None,
            });
            let _ = controls.set_playback(MediaPlayback::Playing { progress: None });
        } else {
            let _ = controls.set_playback(MediaPlayback::Stopped);
        }
    }
}

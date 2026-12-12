pub mod commands;
#[cfg(desktop)]
pub mod media_controls;
pub mod queue;
pub mod state;
#[cfg(desktop)]
pub mod tray;

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use parking_lot::{Mutex, RwLock};
use serde::Serialize;
use mikify_audio::{AudioEngine, EngineCommand, EngineEvent, EnginePlaybackStatus};
use mikify_library::{ArtworkCache, LibraryDb};
use tauri::{Emitter, Manager};

use crate::commands::playback::start_track_playback;
use crate::queue::QueueManager;
use crate::state::AppState;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PositionPayload {
    position_ms: u64,
    duration_ms: u64,
    playing: bool,
    emitted_at: u64,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .try_init();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app
                .path()
                .app_local_data_dir()
                .expect("failed to resolve app local data dir");
            std::fs::create_dir_all(&data_dir)?;

            let db = Arc::new(LibraryDb::open(&data_dir.join("mikify.db"))?);
            let artwork = Arc::new(ArtworkCache::new(data_dir.join("artwork"))?);
            let settings = db.get_settings().unwrap_or_default();

            let (event_tx, event_rx) = crossbeam_channel::unbounded::<EngineEvent>();
            let engine = Arc::new(AudioEngine::start(settings.audio.clone(), event_tx)?);
            let _ = engine.send(EngineCommand::SetEq(settings.equalizer.clone()));

            let app_state = AppState {
                db,
                artwork,
                engine,
                queue: RwLock::new(QueueManager::new()),
                settings: RwLock::new(settings),
                status: RwLock::new(EnginePlaybackStatus::Stopped),
                position_ms: RwLock::new(0),
                volume: RwLock::new(1.0),
                muted: RwLock::new(false),
                scanning: AtomicBool::new(false),
                #[cfg(desktop)]
                media_controls: Mutex::new(None),
            };

            app.manage(app_state);

            #[cfg(desktop)]
            {
                if let Some(controls) = media_controls::init_media_controls(app.handle()) {
                    *app.state::<AppState>().media_controls.lock() = Some(controls);
                }

                let _ = tray::setup_tray(app.handle());
            }

            // Bridge audio engine events -> Tauri frontend events
            let handle = app.handle().clone();
            std::thread::Builder::new()
                .name("mikify-event-bridge".into())
                .spawn(move || {
                    while let Ok(ev) = event_rx.recv() {
                        let state = handle.state::<AppState>();
                        match ev {
                            EngineEvent::StateChanged(st) => {
                                *state.status.write() = st;
                                let _ = handle.emit("playback_state_changed", state.playback_state());
                            }
                            EngineEvent::Position {
                                position_ms,
                                duration_ms,
                                playing,
                                emitted_at,
                            } => {
                                *state.position_ms.write() = position_ms;
                                let _ = handle.emit(
                                    "playback_position_changed",
                                    PositionPayload {
                                        position_ms,
                                        duration_ms,
                                        playing,
                                        emitted_at,
                                    },
                                );
                            }
                            EngineEvent::TrackEnded => {
                                let next_t = state.queue.write().advance_next().cloned();
                                if let Some(t) = next_t {
                                    let _ = handle.emit("queue_changed", state.queue.read().snapshot());
                                    start_track_playback(&handle, &state, &t);
                                } else {
                                    *state.status.write() = EnginePlaybackStatus::Stopped;
                                    *state.position_ms.write() = 0;
                                    let _ = handle.emit("playback_state_changed", state.playback_state());
                                }
                            }
                            EngineEvent::GaplessTransition => {
                                let next_t = state.queue.write().advance_next().cloned();
                                if let Some(t) = next_t {
                                    let _ = state.db.record_play(t.id);
                                    #[cfg(desktop)]
                                    media_controls::update_smtc_metadata(&state, Some(&t));
                                    let _ = handle.emit("queue_changed", state.queue.read().snapshot());
                                    let _ = handle.emit("track_changed", Some(t));
                                    let _ = handle.emit("playback_state_changed", state.playback_state());
                                }
                            }
                            EngineEvent::FormatChanged(report) => {
                                let _ = handle.emit("audio_format_changed", report);
                            }
                            EngineEvent::DevicesChanged(devs) => {
                                let _ = handle.emit("audio_device_changed", devs);
                            }
                            EngineEvent::Error(err) => {
                                let _ = handle.emit("audio_error", err);
                            }
                        }
                    }
                })?;

            Ok(())
        })
        .on_window_event(|_window, _event| {
            #[cfg(desktop)]
            if let tauri::WindowEvent::CloseRequested { api, .. } = _event {
                let state = _window.state::<AppState>();
                if state.settings.read().minimize_to_tray {
                    api.prevent_close();
                    let _ = _window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::library::get_library,
            commands::library::get_tracks,
            commands::library::get_albums,
            commands::library::get_album,
            commands::library::get_artists,
            commands::library::get_artist,
            commands::library::get_genres,
            commands::library::search_library,
            commands::library::get_library_folders,
            commands::library::add_library_folder,
            commands::library::remove_library_folder,
            commands::library::scan_library,
            commands::playlists::toggle_favorite,
            commands::playlists::get_favorites,
            commands::playlists::get_history,
            commands::playlists::get_playlists,
            commands::playlists::create_playlist,
            commands::playlists::rename_playlist,
            commands::playlists::delete_playlist,
            commands::playlists::get_playlist_tracks,
            commands::playlists::get_playlist_items,
            commands::playlists::add_to_playlist,
            commands::playlists::add_youtube_to_playlist,
            commands::playlists::remove_from_playlist,
            commands::playlists::move_playlist_track,
            commands::playback::play_track,
            commands::playback::play_queue_index,
            commands::playback::pause_playback,
            commands::playback::resume_playback,
            commands::playback::toggle_playback,
            commands::playback::stop_playback,
            commands::playback::next_track,
            commands::playback::previous_track,
            commands::playback::seek_track,
            commands::playback::set_volume,
            commands::playback::set_muted,
            commands::playback::set_shuffle,
            commands::playback::set_repeat,
            commands::playback::get_playback_state,
            commands::playback::get_queue,
            commands::playback::enqueue_tracks,
            commands::playback::remove_from_queue,
            commands::playback::move_queue_item,
            commands::playback::clear_queue,
            commands::playback::update_media_session,
            commands::playback::start_android_usb_playback,
            commands::playback::stop_android_usb_playback,
            commands::audio::get_audio_devices,
            commands::audio::select_audio_device,
            commands::audio::configure_audio_output,
            commands::audio::get_audio_status,
            commands::settings::get_settings,
            commands::settings::update_settings,
            commands::settings::set_mini_player,
            commands::youtube::youtube_search,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Mikify");
}

use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager};

use crate::commands::playback::start_track_playback;
use crate::state::AppState;
use mikify_audio::{EngineCommand, EnginePlaybackStatus};

pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Show Mikify", true, None::<&str>)?;
    let play_pause = MenuItem::with_id(app, "play_pause", "Play / Pause", true, None::<&str>)?;
    let next = MenuItem::with_id(app, "next", "Next Track", true, None::<&str>)?;
    let prev = MenuItem::with_id(app, "prev", "Previous Track", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;

    let menu = Menu::with_items(app, &[&show, &play_pause, &next, &prev, &quit])?;

    let mut builder = TrayIconBuilder::new()
        .menu(&menu)
        .tooltip("Mikify")
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            }
            "play_pause" => {
                let state = app.state::<AppState>();
                let cur = *state.status.read();
                match cur {
                    EnginePlaybackStatus::Playing => {
                        let _ = state.engine.send(EngineCommand::Pause);
                    }
                    EnginePlaybackStatus::Paused => {
                        let _ = state.engine.send(EngineCommand::Resume);
                    }
                    EnginePlaybackStatus::Stopped => {
                        if let Some(t) = state.queue.read().current().cloned() {
                            start_track_playback(app, &state, &t);
                        }
                    }
                    EnginePlaybackStatus::Loading => {}
                }
            }
            "next" => {
                let state = app.state::<AppState>();
                let next_t = state.queue.write().advance_next().cloned();
                if let Some(t) = next_t {
                    start_track_playback(app, &state, &t);
                }
            }
            "prev" => {
                let state = app.state::<AppState>();
                let prev_t = state.queue.write().advance_prev().cloned();
                if let Some(t) = prev_t {
                    start_track_playback(app, &state, &t);
                }
            }
            "quit" => {
                app.exit(0);
            }
            _ => {}
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }

    builder.build(app)?;
    Ok(())
}

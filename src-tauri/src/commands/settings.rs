use mikify_audio::EngineCommand;
use mikify_library::AppSettings;
use tauri::{LogicalSize, Manager, Size, State};

use crate::state::AppState;

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    Ok(state.settings.read().clone())
}

#[tauri::command]
pub async fn update_settings(
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<AppSettings, String> {
    state
        .db
        .save_settings(&settings)
        .map_err(|e| e.to_string())?;

    let _ = state
        .engine
        .send(EngineCommand::SetEq(settings.equalizer.clone()));
    let _ = state
        .engine
        .send(EngineCommand::ConfigureOutput(settings.audio.clone()));

    *state.settings.write() = settings.clone();
    Ok(settings)
}

#[tauri::command]
pub async fn set_mini_player(_app: tauri::AppHandle, _enabled: bool) -> Result<(), String> {
    #[cfg(desktop)]
    if let Some(win) = _app.get_webview_window("main") {
        if _enabled {
            let _ = win.set_min_size(Some(Size::Logical(LogicalSize::new(360.0, 140.0))));
            let _ = win.set_size(Size::Logical(LogicalSize::new(400.0, 160.0)));
            let _ = win.set_always_on_top(true);
        } else {
            let _ = win.set_always_on_top(false);
            let _ = win.set_min_size(Some(Size::Logical(LogicalSize::new(960.0, 640.0))));
            let _ = win.set_size(Size::Logical(LogicalSize::new(1280.0, 820.0)));
        }
    }
    Ok(())
}

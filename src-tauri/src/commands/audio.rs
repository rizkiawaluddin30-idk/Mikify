use mikify_audio::{AudioDevice, AudioOutputConfig, EngineCommand, PipelineReport};
use tauri::{AppHandle, Emitter, State};

use crate::state::AppState;

#[tauri::command]
pub async fn get_audio_devices(state: State<'_, AppState>) -> Result<Vec<AudioDevice>, String> {
    state.engine.list_devices().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn select_audio_device(
    app: AppHandle,
    state: State<'_, AppState>,
    device_id: Option<String>,
) -> Result<(), String> {
    let mut cfg = {
        let mut s = state.settings.write();
        s.audio.device_id = device_id.clone();
        let _ = state.db.save_settings(&s);
        s.audio.clone()
    };
    cfg.device_id = device_id;
    state
        .engine
        .send(EngineCommand::ConfigureOutput(cfg))
        .map_err(|e| e.to_string())?;
    let _ = app.emit("audio_format_changed", state.engine.pipeline_report());
    Ok(())
}

#[tauri::command]
pub async fn configure_audio_output(
    app: AppHandle,
    state: State<'_, AppState>,
    config: AudioOutputConfig,
) -> Result<(), String> {
    {
        let mut s = state.settings.write();
        s.audio = config.clone();
        let _ = state.db.save_settings(&s);
    }
    state
        .engine
        .send(EngineCommand::ConfigureOutput(config))
        .map_err(|e| e.to_string())?;
    let _ = app.emit("audio_format_changed", state.engine.pipeline_report());
    Ok(())
}

#[tauri::command]
pub async fn get_audio_status(state: State<'_, AppState>) -> Result<PipelineReport, String> {
    Ok(state.engine.pipeline_report())
}

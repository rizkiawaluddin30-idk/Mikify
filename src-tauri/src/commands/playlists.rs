use serde::Serialize;
use mikify_library::{HistoryEntry, Playlist, PlaylistItem, Track, YoutubePlaylistTrack};
use tauri::{AppHandle, Emitter, State};

use crate::state::AppState;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct FavoriteChangedPayload {
    track_id: i64,
    favorite: bool,
}

#[tauri::command]
pub async fn toggle_favorite(
    app: AppHandle,
    state: State<'_, AppState>,
    track_id: i64,
) -> Result<bool, String> {
    let fav = state.db.toggle_favorite(track_id).map_err(|e| e.to_string())?;
    let _ = app.emit(
        "favorites_changed",
        FavoriteChangedPayload {
            track_id,
            favorite: fav,
        },
    );
    Ok(fav)
}

#[tauri::command]
pub async fn get_favorites(state: State<'_, AppState>) -> Result<Vec<Track>, String> {
    state.db.get_favorites().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_history(
    state: State<'_, AppState>,
    limit: Option<i64>,
) -> Result<Vec<HistoryEntry>, String> {
    state
        .db
        .get_history(limit.unwrap_or(50))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_playlists(state: State<'_, AppState>) -> Result<Vec<Playlist>, String> {
    state.db.get_playlists().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn create_playlist(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
) -> Result<Playlist, String> {
    let pl = state.db.create_playlist(&name).map_err(|e| e.to_string())?;
    if let Ok(all) = state.db.get_playlists() {
        let _ = app.emit("playlists_changed", all);
    }
    Ok(pl)
}

#[tauri::command]
pub async fn rename_playlist(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
    name: String,
) -> Result<(), String> {
    state.db.rename_playlist(id, &name).map_err(|e| e.to_string())?;
    if let Ok(all) = state.db.get_playlists() {
        let _ = app.emit("playlists_changed", all);
    }
    Ok(())
}

#[tauri::command]
pub async fn delete_playlist(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
) -> Result<(), String> {
    state.db.delete_playlist(id).map_err(|e| e.to_string())?;
    if let Ok(all) = state.db.get_playlists() {
        let _ = app.emit("playlists_changed", all);
    }
    Ok(())
}

#[tauri::command]
pub async fn get_playlist_tracks(
    state: State<'_, AppState>,
    id: i64,
) -> Result<Vec<Track>, String> {
    state.db.get_playlist_tracks(id).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_playlist_items(
    state: State<'_, AppState>,
    id: i64,
) -> Result<Vec<PlaylistItem>, String> {
    state.db.get_playlist_items(id).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn add_youtube_to_playlist(
    app: AppHandle,
    state: State<'_, AppState>,
    playlist_id: i64,
    youtube: YoutubePlaylistTrack,
) -> Result<(), String> {
    state
        .db
        .add_youtube_to_playlist(playlist_id, &youtube)
        .map_err(|e| e.to_string())?;
    if let Ok(all) = state.db.get_playlists() {
        let _ = app.emit("playlists_changed", all);
    }
    Ok(())
}

#[tauri::command]
pub async fn add_to_playlist(
    app: AppHandle,
    state: State<'_, AppState>,
    playlist_id: i64,
    track_ids: Vec<i64>,
) -> Result<(), String> {
    state
        .db
        .add_to_playlist(playlist_id, &track_ids)
        .map_err(|e| e.to_string())?;
    if let Ok(all) = state.db.get_playlists() {
        let _ = app.emit("playlists_changed", all);
    }
    Ok(())
}

#[tauri::command]
pub async fn remove_from_playlist(
    app: AppHandle,
    state: State<'_, AppState>,
    playlist_id: i64,
    position: i64,
) -> Result<(), String> {
    state
        .db
        .remove_from_playlist(playlist_id, position)
        .map_err(|e| e.to_string())?;
    if let Ok(all) = state.db.get_playlists() {
        let _ = app.emit("playlists_changed", all);
    }
    Ok(())
}

#[tauri::command]
pub async fn move_playlist_track(
    app: AppHandle,
    state: State<'_, AppState>,
    playlist_id: i64,
    from: usize,
    to: usize,
) -> Result<(), String> {
    state
        .db
        .move_playlist_track(playlist_id, from, to)
        .map_err(|e| e.to_string())?;
    if let Ok(all) = state.db.get_playlists() {
        let _ = app.emit("playlists_changed", all);
    }
    Ok(())
}

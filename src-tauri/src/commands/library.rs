use std::sync::atomic::Ordering;

use mikify_library::{
    scan_all_folders, Album, AlbumDetail, AlbumSort, Artist, ArtistDetail, Genre, LibraryFolder,
    LibraryOverview, Page, SearchResults, Track, TrackQuery,
};
use tauri::{AppHandle, Emitter, State};

use crate::state::AppState;

#[tauri::command]
pub async fn get_library(state: State<'_, AppState>) -> Result<LibraryOverview, String> {
    state.db.get_overview().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_tracks(state: State<'_, AppState>, query: TrackQuery) -> Result<Page<Track>, String> {
    state.db.get_tracks(&query).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_albums(
    state: State<'_, AppState>,
    sort: Option<AlbumSort>,
    search: Option<String>,
) -> Result<Vec<Album>, String> {
    state
        .db
        .get_albums(sort.unwrap_or_default(), search.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_album(state: State<'_, AppState>, id: i64) -> Result<AlbumDetail, String> {
    state.db.get_album(id).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_artists(
    state: State<'_, AppState>,
    search: Option<String>,
) -> Result<Vec<Artist>, String> {
    state
        .db
        .get_artists(search.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_artist(state: State<'_, AppState>, id: i64) -> Result<ArtistDetail, String> {
    state.db.get_artist(id).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_genres(state: State<'_, AppState>) -> Result<Vec<Genre>, String> {
    state.db.get_genres().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn search_library(
    state: State<'_, AppState>,
    query: String,
    limit: Option<i64>,
) -> Result<SearchResults, String> {
    state
        .db
        .search_library(&query, limit.unwrap_or(20))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_library_folders(state: State<'_, AppState>) -> Result<Vec<LibraryFolder>, String> {
    state.db.get_folders().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn add_library_folder(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<LibraryFolder, String> {
    let folder = state.db.add_folder(&path).map_err(|e| e.to_string())?;
    if let Ok(stats) = state.db.get_stats() {
        let _ = app.emit("library_changed", stats);
    }
    Ok(folder)
}

#[tauri::command]
pub async fn remove_library_folder(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
) -> Result<(), String> {
    state.db.remove_folder(id).map_err(|e| e.to_string())?;
    if let Ok(stats) = state.db.get_stats() {
        let _ = app.emit("library_changed", stats);
    }
    Ok(())
}

#[tauri::command]
pub async fn scan_library(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    if state
        .scanning
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Ok(());
    }

    let db = state.db.clone();
    let artwork = state.artwork.clone();
    let app_handle = app.clone();

    tokio::task::spawn_blocking(move || {
        let res = scan_all_folders(&db, &artwork, |progress| {
            let _ = app_handle.emit("library_scan_progress", progress);
        });
        match res {
            Ok(summary) => {
                let _ = app_handle.emit("library_scan_completed", summary);
                if let Ok(stats) = db.get_stats() {
                    let _ = app_handle.emit("library_changed", stats);
                }
            }
            Err(e) => {
                tracing::error!("Library scan failed: {e}");
            }
        }
    })
    .await
    .map_err(|e| e.to_string())?;

    state.scanning.store(false, Ordering::SeqCst);
    Ok(())
}

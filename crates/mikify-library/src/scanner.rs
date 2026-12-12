use std::collections::HashSet;
use std::path::PathBuf;
use std::time::{Instant, UNIX_EPOCH};

use walkdir::WalkDir;

use crate::artwork::ArtworkCache;
use crate::db::LibraryDb;
use crate::error::LibraryError;
use crate::metadata::extract_metadata;
use crate::models::{ScanPhase, ScanProgress, ScanSummary};

const AUDIO_EXTENSIONS: &[&str] = &[
    "flac", "wav", "mp3", "m4a", "aac", "alac", "ogg", "oga", "aiff", "aif", "opus",
];

fn is_audio_file(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| AUDIO_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

pub fn scan_all_folders<F>(
    db: &LibraryDb,
    artwork_cache: &ArtworkCache,
    mut on_progress: F,
) -> Result<ScanSummary, LibraryError>
where
    F: FnMut(ScanProgress),
{
    let started = Instant::now();
    let folders = db.get_folders()?;

    let mut total_added = 0usize;
    let mut total_updated = 0usize;
    let mut total_removed = 0usize;
    let mut total_unchanged = 0usize;
    let mut total_failed = 0usize;

    for folder in folders {
        on_progress(ScanProgress {
            phase: ScanPhase::Discovering,
            processed: 0,
            total: 0,
            current_path: Some(folder.path.clone()),
        });

        let existing = db.get_existing_file_mtimes(folder.id)?;
        let mut discovered: Vec<(PathBuf, i64, i64)> = Vec::new();

        for entry in WalkDir::new(&folder.path).follow_links(false).into_iter().flatten() {
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.path();
            if !is_audio_file(path) {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                total_failed += 1;
                continue;
            };
            let size = meta.len() as i64;
            let mtime = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            discovered.push((path.to_path_buf(), size, mtime));
        }

        let total = discovered.len();
        let mut seen_paths = HashSet::with_capacity(total);
        let mut batch = Vec::with_capacity(64);

        for (idx, (path, size, mtime)) in discovered.into_iter().enumerate() {
            let path_str = path.to_string_lossy().into_owned();
            seen_paths.insert(path_str.clone());

            if let Some(&(_id, prev_size, prev_mtime)) = existing.get(&path_str) {
                if prev_size == size && prev_mtime == mtime {
                    total_unchanged += 1;
                    if idx % 50 == 0 {
                        on_progress(ScanProgress {
                            phase: ScanPhase::Reading,
                            processed: idx + 1,
                            total,
                            current_path: Some(path_str),
                        });
                    }
                    continue;
                }
            }

            let meta = extract_metadata(&path, artwork_cache);
            batch.push((path_str.clone(), size, mtime, meta));

            if batch.len() >= 64 {
                let (a, u) = db.upsert_tracks_batch(folder.id, &batch)?;
                total_added += a;
                total_updated += u;
                batch.clear();
                on_progress(ScanProgress {
                    phase: ScanPhase::Reading,
                    processed: idx + 1,
                    total,
                    current_path: Some(path_str),
                });
            }
        }

        if !batch.is_empty() {
            let (a, u) = db.upsert_tracks_batch(folder.id, &batch)?;
            total_added += a;
            total_updated += u;
        }

        on_progress(ScanProgress {
            phase: ScanPhase::Finalizing,
            processed: total,
            total,
            current_path: None,
        });

        let to_remove: Vec<i64> = existing
            .into_iter()
            .filter(|(p, _)| !seen_paths.contains(p))
            .map(|(_, (id, _, _))| id)
            .collect();
        total_removed += db.remove_tracks_by_ids(&to_remove)?;
        db.mark_folder_scanned(folder.id)?;
    }

    Ok(ScanSummary {
        added: total_added,
        updated: total_updated,
        removed: total_removed,
        unchanged: total_unchanged,
        failed: total_failed,
        duration_ms: started.elapsed().as_millis() as u64,
    })
}

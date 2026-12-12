use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use parking_lot::{Mutex, RwLock};
use serde::Serialize;
use mikify_audio::{AudioEngine, EnginePlaybackStatus, ReplayGainMode};
use mikify_library::{AppSettings, ArtworkCache, LibraryDb, Track};
#[cfg(desktop)]
use souvlaki::MediaControls;

use crate::queue::QueueManager;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackState {
    pub status: EnginePlaybackStatus,
    pub track: Option<Track>,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub volume: f32,
    pub muted: bool,
    pub shuffle: bool,
    pub repeat: crate::queue::RepeatMode,
    pub queue_index: Option<usize>,
    pub queue_length: usize,
}

pub struct AppState {
    pub db: Arc<LibraryDb>,
    pub artwork: Arc<ArtworkCache>,
    pub engine: Arc<AudioEngine>,
    pub queue: RwLock<QueueManager>,
    pub settings: RwLock<AppSettings>,
    pub status: RwLock<EnginePlaybackStatus>,
    pub position_ms: RwLock<u64>,
    pub volume: RwLock<f32>,
    pub muted: RwLock<bool>,
    pub scanning: AtomicBool,
    #[cfg(desktop)]
    pub media_controls: Mutex<Option<MediaControls>>,
}

impl AppState {
    pub fn playback_state(&self) -> PlaybackState {
        let q = self.queue.read();
        let track = q.current().cloned();
        let duration_ms = track.as_ref().map(|t| t.duration_ms).unwrap_or(0);
        PlaybackState {
            status: *self.status.read(),
            track,
            position_ms: *self.position_ms.read(),
            duration_ms,
            volume: *self.volume.read(),
            muted: *self.muted.read(),
            shuffle: q.shuffle(),
            repeat: q.repeat(),
            queue_index: q.current_index(),
            queue_length: q.len(),
        }
    }

    pub fn replay_gain_for(&self, track: &Track) -> f32 {
        match self.settings.read().replay_gain {
            ReplayGainMode::Off => 0.0,
            ReplayGainMode::Track => track.replay_gain_track_db.unwrap_or(0.0),
            ReplayGainMode::Album => track
                .replay_gain_album_db
                .or(track.replay_gain_track_db)
                .unwrap_or(0.0),
        }
    }
}

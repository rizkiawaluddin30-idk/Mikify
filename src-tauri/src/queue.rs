use serde::{Deserialize, Serialize};
use mikify_library::Track;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueState {
    pub tracks: Vec<Track>,
    pub current_index: Option<usize>,
}

#[derive(Debug, Default)]
pub struct QueueManager {
    tracks: Vec<Track>,
    current_index: Option<usize>,
    shuffle: bool,
    repeat: RepeatMode,
    shuffle_seed: u64,
}

impl QueueManager {
    pub fn new() -> Self {
        Self {
            shuffle_seed: 0x9e37_79b9_7f4a_7c15,
            ..Default::default()
        }
    }

    pub fn snapshot(&self) -> QueueState {
        QueueState {
            tracks: self.tracks.clone(),
            current_index: self.current_index,
        }
    }

    pub fn current(&self) -> Option<&Track> {
        self.current_index.and_then(|i| self.tracks.get(i))
    }

    pub fn current_index(&self) -> Option<usize> {
        self.current_index
    }

    pub fn len(&self) -> usize {
        self.tracks.len()
    }

    pub fn shuffle(&self) -> bool {
        self.shuffle
    }

    pub fn repeat(&self) -> RepeatMode {
        self.repeat
    }

    pub fn set_shuffle(&mut self, enabled: bool) {
        self.shuffle = enabled;
    }

    pub fn set_repeat(&mut self, mode: RepeatMode) {
        self.repeat = mode;
    }

    pub fn set_queue(&mut self, tracks: Vec<Track>, start_index: usize) {
        self.tracks = tracks;
        self.current_index = if start_index < self.tracks.len() {
            Some(start_index)
        } else if !self.tracks.is_empty() {
            Some(0)
        } else {
            None
        };
    }

    pub fn play_index(&mut self, index: usize) -> Option<&Track> {
        if index < self.tracks.len() {
            self.current_index = Some(index);
            self.tracks.get(index)
        } else {
            None
        }
    }

    pub fn enqueue(&mut self, items: Vec<Track>, play_next: bool) {
        if items.is_empty() {
            return;
        }
        if play_next {
            let insert_at = self
                .current_index
                .map(|i| (i + 1).min(self.tracks.len()))
                .unwrap_or(self.tracks.len());
            for (offset, t) in items.into_iter().enumerate() {
                self.tracks.insert(insert_at + offset, t);
            }
        } else {
            self.tracks.extend(items);
        }
    }

    pub fn remove(&mut self, index: usize) {
        if index >= self.tracks.len() {
            return;
        }
        self.tracks.remove(index);
        if let Some(cur) = self.current_index {
            if self.tracks.is_empty() {
                self.current_index = None;
            } else if index < cur {
                self.current_index = Some(cur - 1);
            } else if index == cur && cur >= self.tracks.len() {
                self.current_index = Some(self.tracks.len() - 1);
            }
        }
    }

    pub fn move_item(&mut self, from: usize, to: usize) {
        if from >= self.tracks.len() || to >= self.tracks.len() || from == to {
            return;
        }
        let item = self.tracks.remove(from);
        self.tracks.insert(to, item);
        if let Some(cur) = self.current_index {
            self.current_index = Some(if cur == from {
                to
            } else if from < cur && to >= cur {
                cur - 1
            } else if from > cur && to <= cur {
                cur + 1
            } else {
                cur
            });
        }
    }

    pub fn clear(&mut self) {
        self.tracks.clear();
        self.current_index = None;
    }

    pub fn peek_next(&self) -> Option<&Track> {
        let cur = self.current_index?;
        match self.repeat {
            RepeatMode::One => self.tracks.get(cur),
            RepeatMode::All => {
                if self.tracks.is_empty() {
                    None
                } else if cur + 1 < self.tracks.len() {
                    self.tracks.get(cur + 1)
                } else {
                    self.tracks.get(0)
                }
            }
            RepeatMode::Off => self.tracks.get(cur + 1),
        }
    }

    pub fn advance_next(&mut self) -> Option<&Track> {
        let cur = self.current_index?;
        if self.tracks.is_empty() {
            return None;
        }
        let next_idx = match self.repeat {
            RepeatMode::One => Some(cur),
            RepeatMode::All => {
                if self.shuffle && self.tracks.len() > 1 {
                    Some(self.next_random_index(cur))
                } else {
                    Some((cur + 1) % self.tracks.len())
                }
            }
            RepeatMode::Off => {
                if self.shuffle && self.tracks.len() > 1 {
                    Some(self.next_random_index(cur))
                } else if cur + 1 < self.tracks.len() {
                    Some(cur + 1)
                } else {
                    None
                }
            }
        };
        self.current_index = next_idx;
        self.current()
    }

    pub fn advance_prev(&mut self) -> Option<&Track> {
        let cur = self.current_index?;
        if self.tracks.is_empty() {
            return None;
        }
        let prev_idx = if cur > 0 {
            cur - 1
        } else if self.repeat == RepeatMode::All {
            self.tracks.len() - 1
        } else {
            0
        };
        self.current_index = Some(prev_idx);
        self.current()
    }

    fn next_random_index(&mut self, exclude: usize) -> usize {
        self.shuffle_seed ^= self.shuffle_seed << 13;
        self.shuffle_seed ^= self.shuffle_seed >> 7;
        self.shuffle_seed ^= self.shuffle_seed << 17;
        let len = self.tracks.len();
        let mut idx = (self.shuffle_seed as usize) % len;
        if idx == exclude && len > 1 {
            idx = (idx + 1) % len;
        }
        idx
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_track(id: i64) -> Track {
        Track {
            id,
            path: format!("t{id}.flac"),
            title: format!("Track {id}"),
            artist_id: None,
            artist_name: "Artist".into(),
            album_id: None,
            album_title: "Album".into(),
            album_artist_name: "Artist".into(),
            genre: None,
            track_number: None,
            disc_number: None,
            year: None,
            duration_ms: 180_000,
            codec: "FLAC".into(),
            sample_rate: Some(44100),
            bit_depth: Some(16),
            channels: Some(2),
            bitrate_kbps: None,
            artwork_path: None,
            artwork_thumb_path: None,
            favorite: false,
            play_count: 0,
            replay_gain_track_db: None,
            replay_gain_album_db: None,
        }
    }

    #[test]
    fn test_queue_navigation_and_move() {
        let mut q = QueueManager::new();
        q.set_queue(vec![dummy_track(1), dummy_track(2), dummy_track(3)], 0);
        assert_eq!(q.current().unwrap().id, 1);
        assert_eq!(q.advance_next().unwrap().id, 2);
        q.move_item(2, 0);
        assert_eq!(q.current().unwrap().id, 2);
        assert_eq!(q.current_index(), Some(2));
        q.set_repeat(RepeatMode::All);
        assert_eq!(q.advance_next().unwrap().id, 3);
    }
}

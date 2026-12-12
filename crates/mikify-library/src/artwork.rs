use std::fs;
use std::path::{Path, PathBuf};

use image::imageops::FilterType;
use sha2::{Digest, Sha256};

use crate::error::LibraryError;

pub struct ArtworkCache {
    dir: PathBuf,
}

impl ArtworkCache {
    pub fn new(dir: PathBuf) -> Result<Self, LibraryError> {
        fs::create_dir_all(&dir)?;
        Ok(Self { dir })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Store raw image bytes in the content-addressed cache and generate a 320px thumbnail.
    /// Returns `(full_path, thumb_path)` as strings.
    pub fn store(&self, data: &[u8], ext_hint: Option<&str>) -> Result<(String, String), LibraryError> {
        let mut hasher = Sha256::new();
        hasher.update(data);
        let digest = hasher.finalize();
        let hash: String = digest.iter().map(|b| format!("{b:02x}")).collect();

        let ext = match ext_hint {
            Some("png") => "png",
            Some("webp") => "webp",
            _ => "jpg",
        };

        let full_path = self.dir.join(format!("{hash}.{ext}"));
        let thumb_path = self.dir.join(format!("{hash}_thumb.jpg"));

        if !full_path.exists() {
            fs::write(&full_path, data)?;
        }

        if !thumb_path.exists() {
            if let Ok(img) = image::load_from_memory(data) {
                let thumb = img.resize(320, 320, FilterType::Triangle);
                let _ = thumb.to_rgb8().save(&thumb_path);
            } else {
                let _ = fs::write(&thumb_path, data);
            }
        }

        Ok((
            full_path.to_string_lossy().into_owned(),
            thumb_path.to_string_lossy().into_owned(),
        ))
    }
}

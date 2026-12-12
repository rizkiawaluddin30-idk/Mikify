use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AudioError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Decode error: {0}")]
    Decode(String),

    #[error("Unsupported audio format: {0}")]
    UnsupportedFormat(String),

    #[error("Audio device not found: {0}")]
    DeviceNotFound(String),

    #[error("Audio device is currently in use by another application")]
    DeviceInUse,

    #[error("Audio device was disconnected or invalidated")]
    DeviceLost,

    #[error("WASAPI exclusive mode is not allowed on this device")]
    ExclusiveNotAllowed,

    #[error("WASAPI error: {0}")]
    Wasapi(String),

    #[error("No playable audio track found in file")]
    NoAudioTrack,

    #[error("Seek failed: {0}")]
    SeekFailed(String),

    #[error("Audio engine channel closed")]
    ChannelClosed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AudioErrorKind {
    DeviceLost,
    DeviceInUse,
    UnsupportedFormat,
    Decode,
    Io,
    Other,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioErrorPayload {
    pub kind: AudioErrorKind,
    pub message: String,
    pub recoverable: bool,
}

impl AudioError {
    pub fn to_payload(&self) -> AudioErrorPayload {
        match self {
            AudioError::DeviceLost => AudioErrorPayload {
                kind: AudioErrorKind::DeviceLost,
                message: self.to_string(),
                recoverable: true,
            },
            AudioError::DeviceInUse => AudioErrorPayload {
                kind: AudioErrorKind::DeviceInUse,
                message: self.to_string(),
                recoverable: true,
            },
            AudioError::UnsupportedFormat(_) => AudioErrorPayload {
                kind: AudioErrorKind::UnsupportedFormat,
                message: self.to_string(),
                recoverable: false,
            },
            AudioError::Decode(_) | AudioError::NoAudioTrack => AudioErrorPayload {
                kind: AudioErrorKind::Decode,
                message: self.to_string(),
                recoverable: false,
            },
            AudioError::Io(_) => AudioErrorPayload {
                kind: AudioErrorKind::Io,
                message: self.to_string(),
                recoverable: false,
            },
            _ => AudioErrorPayload {
                kind: AudioErrorKind::Other,
                message: self.to_string(),
                recoverable: false,
            },
        }
    }
}

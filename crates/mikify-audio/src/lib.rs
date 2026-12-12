pub mod decoder;
pub mod dsp;
pub mod engine;
pub mod error;
pub mod pcm;
pub mod types;
pub mod verifier;
#[cfg(windows)]
pub mod wasapi_output;

pub use engine::{AudioEngine, EngineCommand, EngineEvent};
pub use error::{AudioError, AudioErrorKind, AudioErrorPayload};
pub use types::{
    AudioDevice, AudioFormat, AudioOutputConfig, BitPerfectState, EnginePlaybackStatus, EqMode,
    EqualizerSettings, PeqBand, PeqFilterType, PipelineCheck, PipelineReport, ReplayGainMode,
    SampleType, ShareMode, SourceFormat,
};

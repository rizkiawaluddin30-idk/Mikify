use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ShareMode {
    Shared,
    Exclusive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SampleType {
    Int,
    Float,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioFormat {
    pub sample_rate: u32,
    pub container_bits: u16,
    pub valid_bits: u16,
    pub sample_type: SampleType,
    pub channels: u16,
}

impl AudioFormat {
    pub fn bytes_per_sample(&self) -> usize {
        (self.container_bits as usize) / 8
    }

    pub fn bytes_per_frame(&self) -> usize {
        self.bytes_per_sample() * (self.channels as usize)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceFormat {
    pub codec: String,
    pub sample_rate: u32,
    pub bits_per_sample: Option<u16>,
    pub sample_format: String,
    pub channels: u16,
    pub lossless: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioDevice {
    pub id: String,
    pub name: String,
    pub is_default: bool,
    pub mix_format: Option<AudioFormat>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioOutputConfig {
    pub device_id: Option<String>,
    pub share_mode: ShareMode,
    pub fallback_to_shared: bool,
    pub buffer_ms: u32,
}

impl Default for AudioOutputConfig {
    fn default() -> Self {
        Self {
            device_id: None,
            share_mode: ShareMode::Shared,
            fallback_to_shared: true,
            buffer_ms: 100,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BitPerfectState {
    Inactive,
    BitPerfectVerified,
    ExclusiveUnverified,
    Shared,
    DspActive,
    Resampling,
    UnsupportedFormat,
    DeviceError,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PipelineCheck {
    pub id: String,
    pub label: String,
    pub passed: Option<bool>,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PipelineReport {
    pub state: BitPerfectState,
    pub source: Option<SourceFormat>,
    pub output: Option<AudioFormat>,
    pub share_mode: Option<ShareMode>,
    pub device_id: Option<String>,
    pub device_name: Option<String>,
    pub buffer_frames: Option<u32>,
    pub latency_ms: Option<f64>,
    pub verified_frames: u64,
    pub mismatched_samples: u64,
    pub underruns: u64,
    pub checks: Vec<PipelineCheck>,
    pub notes: Vec<String>,
}

impl Default for PipelineReport {
    fn default() -> Self {
        Self {
            state: BitPerfectState::Inactive,
            source: None,
            output: None,
            share_mode: None,
            device_id: None,
            device_name: None,
            buffer_frames: None,
            latency_ms: None,
            verified_frames: 0,
            mismatched_samples: 0,
            underruns: 0,
            checks: Vec::new(),
            notes: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum EqMode {
    #[default]
    Off,
    Graphic,
    Parametric,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum PeqFilterType {
    #[default]
    Peaking,
    LowShelf,
    HighShelf,
    LowPass,
    HighPass,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeqBand {
    pub enabled: bool,
    pub filter_type: PeqFilterType,
    pub frequency: f32,
    pub gain_db: f32,
    pub q: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EqualizerSettings {
    pub enabled: bool,
    #[serde(default)]
    pub mode: EqMode,
    #[serde(default)]
    pub preset: Option<String>,
    pub preamp_db: f32,
    pub bands: Vec<f32>,
    #[serde(default)]
    pub peq_bands: Vec<PeqBand>,
}

impl Default for EqualizerSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: EqMode::Off,
            preset: Some("Flat".into()),
            preamp_db: 0.0,
            bands: vec![0.0; 10],
            peq_bands: vec![
                PeqBand { enabled: true, filter_type: PeqFilterType::LowShelf, frequency: 80.0, gain_db: 0.0, q: 0.71 },
                PeqBand { enabled: true, filter_type: PeqFilterType::Peaking, frequency: 250.0, gain_db: 0.0, q: 1.0 },
                PeqBand { enabled: true, filter_type: PeqFilterType::Peaking, frequency: 1000.0, gain_db: 0.0, q: 1.0 },
                PeqBand { enabled: true, filter_type: PeqFilterType::Peaking, frequency: 4000.0, gain_db: 0.0, q: 1.2 },
                PeqBand { enabled: true, filter_type: PeqFilterType::HighShelf, frequency: 10000.0, gain_db: 0.0, q: 0.71 },
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReplayGainMode {
    Off,
    Track,
    Album,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EnginePlaybackStatus {
    Stopped,
    Loading,
    Playing,
    Paused,
}

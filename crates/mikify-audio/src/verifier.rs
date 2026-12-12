use crate::types::{
    AudioFormat, BitPerfectState, PipelineCheck, PipelineReport, ShareMode, SourceFormat,
};

#[derive(Debug, Clone)]
pub struct VerificationInput {
    pub active: bool,
    pub device_error: Option<String>,
    pub unsupported_format: Option<String>,
    pub source: Option<SourceFormat>,
    pub output: Option<AudioFormat>,
    pub share_mode: Option<ShareMode>,
    pub device_id: Option<String>,
    pub device_name: Option<String>,
    pub buffer_frames: Option<u32>,
    pub latency_ms: Option<f64>,
    pub dsp_bypassed: bool,
    pub lossless_mapping: bool,
    pub verified_frames: u64,
    pub mismatched_samples: u64,
    pub underruns: u64,
}

pub fn build_pipeline_report(input: &VerificationInput) -> PipelineReport {
    if let Some(err) = &input.device_error {
        return PipelineReport {
            state: BitPerfectState::DeviceError,
            source: input.source.clone(),
            output: input.output.clone(),
            share_mode: input.share_mode,
            device_id: input.device_id.clone(),
            device_name: input.device_name.clone(),
            buffer_frames: input.buffer_frames,
            latency_ms: input.latency_ms,
            verified_frames: input.verified_frames,
            mismatched_samples: input.mismatched_samples,
            underruns: input.underruns,
            checks: vec![PipelineCheck {
                id: "device".into(),
                label: "Audio endpoint".into(),
                passed: Some(false),
                detail: err.clone(),
            }],
            notes: vec![
                "Audio device error prevented playback initialization.".into(),
            ],
        };
    }

    if let Some(reason) = &input.unsupported_format {
        return PipelineReport {
            state: BitPerfectState::UnsupportedFormat,
            source: input.source.clone(),
            output: input.output.clone(),
            share_mode: input.share_mode,
            device_id: input.device_id.clone(),
            device_name: input.device_name.clone(),
            buffer_frames: input.buffer_frames,
            latency_ms: input.latency_ms,
            verified_frames: 0,
            mismatched_samples: 0,
            underruns: input.underruns,
            checks: vec![PipelineCheck {
                id: "format".into(),
                label: "Endpoint format negotiation".into(),
                passed: Some(false),
                detail: reason.clone(),
            }],
            notes: vec![
                "The selected device rejected the source format in Exclusive Mode and Shared Mode fallback is disabled.".into(),
            ],
        };
    }

    if !input.active || input.source.is_none() || input.output.is_none() {
        return PipelineReport {
            state: BitPerfectState::Inactive,
            device_id: input.device_id.clone(),
            device_name: input.device_name.clone(),
            ..Default::default()
        };
    }

    let src = input.source.as_ref().unwrap();
    let out = input.output.as_ref().unwrap();
    let is_exclusive = input.share_mode == Some(ShareMode::Exclusive);
    let rate_match = src.sample_rate == out.sample_rate;
    let channel_match = src.channels == out.channels;

    let checks = vec![
        PipelineCheck {
            id: "share_mode".into(),
            label: "WASAPI Exclusive Mode".into(),
            passed: Some(is_exclusive),
            detail: if is_exclusive {
                "Direct hardware endpoint access (bypasses Windows mixer)".into()
            } else {
                "WASAPI Shared Mode (routed through Windows audio mixer)".into()
            },
        },
        PipelineCheck {
            id: "sample_rate".into(),
            label: "Sample rate match".into(),
            passed: Some(rate_match),
            detail: if rate_match {
                format!("{} Hz -> {} Hz (no resampling)", src.sample_rate, out.sample_rate)
            } else {
                format!("{} Hz -> {} Hz (resampling active)", src.sample_rate, out.sample_rate)
            },
        },
        PipelineCheck {
            id: "channels".into(),
            label: "Channel count match".into(),
            passed: Some(channel_match),
            detail: format!("{} ch -> {} ch", src.channels, out.channels),
        },
        PipelineCheck {
            id: "dsp_bypass".into(),
            label: "DSP & software volume bypass".into(),
            passed: Some(input.dsp_bypassed),
            detail: if input.dsp_bypassed {
                "Unity gain (100%), EQ off, ReplayGain inactive".into()
            } else {
                "Software gain, EQ, or ReplayGain is modifying samples".into()
            },
        },
        PipelineCheck {
            id: "pcm_integrity".into(),
            label: "PCM buffer round-trip check".into(),
            passed: if !is_exclusive || !input.dsp_bypassed || !rate_match {
                None
            } else if input.verified_frames == 0 {
                None
            } else {
                Some(input.mismatched_samples == 0)
            },
            detail: if input.verified_frames > 0 {
                format!(
                    "{} frames verified, {} mismatched samples",
                    input.verified_frames, input.mismatched_samples
                )
            } else {
                "Awaiting verified frames".into()
            },
        },
    ];

    let state = if !is_exclusive {
        BitPerfectState::Shared
    } else if !rate_match {
        BitPerfectState::Resampling
    } else if !input.dsp_bypassed {
        BitPerfectState::DspActive
    } else if !input.lossless_mapping || !channel_match {
        BitPerfectState::ExclusiveUnverified
    } else if input.verified_frames > 0 && input.mismatched_samples == 0 {
        BitPerfectState::BitPerfectVerified
    } else {
        BitPerfectState::ExclusiveUnverified
    };

    let mut notes = vec![
        "Software verification confirms bit-exact PCM delivery into the WASAPI exclusive endpoint buffer.".into(),
        "Downstream hardware behavior (external DAC clock, digital volume, or analog stage) cannot be measured by software.".into(),
    ];
    if input.underruns > 0 {
        notes.push(format!("Detected {} buffer underrun(s) during playback.", input.underruns));
    }

    PipelineReport {
        state,
        source: Some(src.clone()),
        output: Some(out.clone()),
        share_mode: input.share_mode,
        device_id: input.device_id.clone(),
        device_name: input.device_name.clone(),
        buffer_frames: input.buffer_frames,
        latency_ms: input.latency_ms,
        verified_frames: input.verified_frames,
        mismatched_samples: input.mismatched_samples,
        underruns: input.underruns,
        checks,
        notes,
    }
}

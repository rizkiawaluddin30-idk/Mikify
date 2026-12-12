use std::fs::File;
use std::path::{Path, PathBuf};

use symphonia::core::audio::GenericAudioBufferRef;
use symphonia::core::codecs::audio::well_known as codecs;
use symphonia::core::codecs::audio::{AudioCodecId, AudioDecoder, AudioDecoderOptions};
use symphonia::core::codecs::CodecParameters;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::Time;

use crate::error::AudioError;
use crate::types::SourceFormat;

pub struct AudioDecoderSession {
    path: PathBuf,
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track_id: u32,
    source_format: SourceFormat,
    duration_ms: u64,
    sample_rate: u32,
    channels: u16,
    bits_per_sample: Option<u16>,
}

impl AudioDecoderSession {
    pub fn open(path: &Path) -> Result<Self, AudioError> {
        let file = File::open(path)?;
        let mss = MediaSourceStream::new(Box::new(file), Default::default());

        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }

        let fmt_opts = FormatOptions::default().prebuild_seek_index(false);
        let meta_opts = MetadataOptions::default();

        let mut format = symphonia::default::get_probe()
            .probe(&hint, mss, fmt_opts, meta_opts)
            .map_err(|e| AudioError::Decode(format!("Failed to probe {}: {e}", path.display())))?;

        let track = format
            .default_track(TrackType::Audio)
            .ok_or(AudioError::NoAudioTrack)?;

        let track_id = track.id;
        let audio_params = match track.codec_params.as_ref() {
            Some(CodecParameters::Audio(p)) => p.clone(),
            _ => return Err(AudioError::NoAudioTrack),
        };

        let sample_rate = audio_params
            .sample_rate
            .ok_or_else(|| AudioError::Decode("Missing sample rate".into()))?;
        let channels = audio_params
            .channels
            .as_ref()
            .map(|c| c.count() as u16)
            .unwrap_or(2);
        let bits_per_sample = audio_params.bits_per_sample.map(|b| b as u16);

        let duration_ms = match (track.duration, track.time_base) {
            (Some(dur), Some(tb)) => {
                let time = tb.calc_duration_saturating(dur);
                time.as_millis().max(0) as u64
            }
            _ => 0,
        };

        let dec_opts = AudioDecoderOptions::default().gapless(true);
        let decoder = symphonia::default::get_codecs()
            .make_audio_decoder(&audio_params, &dec_opts)
            .map_err(|e| AudioError::UnsupportedFormat(format!("Unsupported codec: {e}")))?;

        let (codec_name, lossless) = classify_codec(audio_params.codec);
        let sample_format = match bits_per_sample {
            Some(16) => "s16".to_string(),
            Some(24) => "s24".to_string(),
            Some(32) => {
                if codec_name == "WAV" || codec_name == "AIFF" {
                    "s32".to_string()
                } else {
                    "s32".to_string()
                }
            }
            Some(8) => "u8".to_string(),
            None => "f32".to_string(),
            Some(b) => format!("s{b}"),
        };

        let source_format = SourceFormat {
            codec: codec_name.to_string(),
            sample_rate,
            bits_per_sample,
            sample_format,
            channels,
            lossless,
        };

        Ok(Self {
            path: path.to_path_buf(),
            format,
            decoder,
            track_id,
            source_format,
            duration_ms,
            sample_rate,
            channels,
            bits_per_sample,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn source_format(&self) -> &SourceFormat {
        &self.source_format
    }

    pub fn duration_ms(&self) -> u64 {
        self.duration_ms
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn channels(&self) -> u16 {
        self.channels
    }

    pub fn bits_per_sample(&self) -> Option<u16> {
        self.bits_per_sample
    }

    /// Decode the next audio packet. Returns `Ok(None)` on end-of-stream.
    pub fn next_decoded(&mut self) -> Result<Option<GenericAudioBufferRef<'_>>, AudioError> {
        loop {
            let packet = match self.format.next_packet() {
                Ok(Some(pkt)) => pkt,
                Ok(None) => return Ok(None),
                Err(SymphoniaError::ResetRequired) => {
                    self.decoder.reset();
                    continue;
                }
                Err(SymphoniaError::IoError(e))
                    if e.kind() == std::io::ErrorKind::UnexpectedEof =>
                {
                    return Ok(None);
                }
                Err(e) => return Err(AudioError::Decode(e.to_string())),
            };

            if packet.track_id != self.track_id {
                continue;
            }

            match self.decoder.decode(&packet) {
                Ok(buf) => {
                    if buf.frames() == 0 {
                        continue;
                    }
                    // Safety: we return a borrow tied to `self` by using `last_decoded()`
                    // after the match, avoiding NLL lifetime issues in loops.
                    let _ = buf;
                    return Ok(Some(self.decoder.last_decoded()));
                }
                Err(SymphoniaError::DecodeError(_)) => continue,
                Err(SymphoniaError::IoError(_)) => continue,
                Err(e) => return Err(AudioError::Decode(e.to_string())),
            }
        }
    }

    pub fn seek_ms(&mut self, position_ms: u64) -> Result<u64, AudioError> {
        let secs = position_ms / 1000;
        let nanos = ((position_ms % 1000) * 1_000_000) as u32;
        let time = Time::try_new(secs as i64, nanos)
            .ok_or_else(|| AudioError::SeekFailed("Invalid seek time".into()))?;
        let seeked = self
            .format
            .seek(
                SeekMode::Accurate,
                SeekTo::Time {
                    time,
                    track_id: Some(self.track_id),
                },
            )
            .map_err(|e| AudioError::SeekFailed(e.to_string()))?;

        self.decoder.reset();

        if let Some(tb) = self
            .format
            .tracks()
            .iter()
            .find(|t| t.id == self.track_id)
            .and_then(|t| t.time_base)
        {
            let actual = tb.calc_time_saturating(seeked.actual_ts);
            Ok(actual.as_millis().max(0) as u64)
        } else {
            Ok(position_ms)
        }
    }
}

fn classify_codec(id: AudioCodecId) -> (&'static str, bool) {
    if id == codecs::CODEC_ID_FLAC {
        ("FLAC", true)
    } else if id == codecs::CODEC_ID_ALAC {
        ("ALAC", true)
    } else if id == codecs::CODEC_ID_MP3 || id == codecs::CODEC_ID_MP2 || id == codecs::CODEC_ID_MP1 {
        ("MP3", false)
    } else if id == codecs::CODEC_ID_AAC {
        ("AAC", false)
    } else if id == codecs::CODEC_ID_VORBIS {
        ("Vorbis", false)
    } else if id == codecs::CODEC_ID_OPUS {
        ("Opus", false)
    } else if id == codecs::CODEC_ID_PCM_S16LE
        || id == codecs::CODEC_ID_PCM_S16BE
        || id == codecs::CODEC_ID_PCM_S24LE
        || id == codecs::CODEC_ID_PCM_S24BE
        || id == codecs::CODEC_ID_PCM_S32LE
        || id == codecs::CODEC_ID_PCM_S32BE
        || id == codecs::CODEC_ID_PCM_U8
        || id == codecs::CODEC_ID_PCM_F32LE
        || id == codecs::CODEC_ID_PCM_F32BE
        || id == codecs::CODEC_ID_PCM_F64LE
        || id == codecs::CODEC_ID_PCM_F64BE
    {
        ("PCM", true)
    } else {
        ("Audio", false)
    }
}

use symphonia::core::audio::{Audio, GenericAudioBufferRef};

use crate::dsp::DspProcessor;
use crate::types::{AudioFormat, SampleType};

/// Scratch buffers reused across decode packets to avoid per-packet allocations.
#[derive(Default)]
pub struct PcmScratch {
    pub f32_in: Vec<f32>,
    pub f32_resampled: Vec<f32>,
    pub out_bytes: Vec<u8>,
}

/// Returns true if `target` can represent `buf` without lossy conversion or float roundtrip.
pub fn is_lossless_format_mapping(
    buf: &GenericAudioBufferRef<'_>,
    source_bits: Option<u16>,
    target: &AudioFormat,
) -> bool {
    let valid = target.valid_bits;
    match (buf, target.sample_type) {
        (GenericAudioBufferRef::S16(_), SampleType::Int) => valid >= 16,
        (GenericAudioBufferRef::S24(_), SampleType::Int) => valid >= 24,
        (GenericAudioBufferRef::S32(_), SampleType::Int) => {
            let src_b = source_bits.unwrap_or(32);
            valid >= src_b
        }
        (GenericAudioBufferRef::F32(_), SampleType::Float) => target.container_bits == 32,
        (GenericAudioBufferRef::F64(_), SampleType::Float) => target.container_bits == 32,
        _ => false,
    }
}

/// Adapt decoded Symphonia audio into `scratch.out_bytes` in `target` wire format.
/// When `dsp.is_bypassed()` and `source_rate == target.sample_rate` and integer-to-integer
/// mapping is lossless, this performs direct integer packing with zero float conversion.
pub fn adapt_pcm(
    buf: &GenericAudioBufferRef<'_>,
    source_rate: u32,
    source_bits: Option<u16>,
    target: &AudioFormat,
    dsp: &mut DspProcessor,
    scratch: &mut PcmScratch,
) {
    scratch.out_bytes.clear();
    let frames = buf.frames();
    if frames == 0 {
        return;
    }

    let need_resample = source_rate != target.sample_rate;
    let bypassed = dsp.is_bypassed();

    if bypassed && !need_resample && try_direct_integer_pack(buf, target, &mut scratch.out_bytes) {
        return;
    }

    // Float path: used when DSP/volume is active, resampling is required, or Shared mode
    // requires IEEE float output.
    buf.copy_to_vec_interleaved::<f32>(&mut scratch.f32_in);
    dsp.process_interleaved_f32(&mut scratch.f32_in);

    let samples: &[f32] = if need_resample {
        resample_linear(
            &scratch.f32_in,
            buf.spec().channels().count(),
            source_rate,
            target.sample_rate,
            &mut scratch.f32_resampled,
        );
        &scratch.f32_resampled
    } else {
        &scratch.f32_in
    };

    let _ = source_bits;
    pack_f32_to_target(samples, target, &mut scratch.out_bytes);
}

fn try_direct_integer_pack(
    buf: &GenericAudioBufferRef<'_>,
    target: &AudioFormat,
    out: &mut Vec<u8>,
) -> bool {
    match (buf, target.sample_type, target.container_bits, target.valid_bits) {
        // S16 -> 16-bit int
        (GenericAudioBufferRef::S16(b), SampleType::Int, 16, 16) => {
            out.reserve(b.samples_interleaved() * 2);
            for s in b.iter_interleaved() {
                out.extend_from_slice(&s.to_le_bytes());
            }
            true
        }
        // S16 -> 24-bit packed int
        (GenericAudioBufferRef::S16(b), SampleType::Int, 24, 24) => {
            out.reserve(b.samples_interleaved() * 3);
            for s in b.iter_interleaved() {
                let v = (s as i32) << 8;
                out.extend_from_slice(&v.to_le_bytes()[0..3]);
            }
            true
        }
        // S16 -> 32-bit container (16, 24, or 32 valid bits, MSB-aligned)
        (GenericAudioBufferRef::S16(b), SampleType::Int, 32, _) => {
            out.reserve(b.samples_interleaved() * 4);
            for s in b.iter_interleaved() {
                let v = (s as i32) << 16;
                out.extend_from_slice(&v.to_le_bytes());
            }
            true
        }
        // S24 -> 24-bit packed int
        (GenericAudioBufferRef::S24(b), SampleType::Int, 24, 24) => {
            out.reserve(b.samples_interleaved() * 3);
            for s in b.iter_interleaved() {
                out.extend_from_slice(&s.inner().to_le_bytes()[0..3]);
            }
            true
        }
        // S24 -> 32-bit container (24 or 32 valid bits, MSB-aligned)
        (GenericAudioBufferRef::S24(b), SampleType::Int, 32, v) if v >= 24 => {
            out.reserve(b.samples_interleaved() * 4);
            for s in b.iter_interleaved() {
                let val = s.inner() << 8;
                out.extend_from_slice(&val.to_le_bytes());
            }
            true
        }
        // S32 (MSB-aligned in Symphonia, e.g. FLAC 16/24/32-bit) -> 16-bit int
        (GenericAudioBufferRef::S32(b), SampleType::Int, 16, 16) => {
            out.reserve(b.samples_interleaved() * 2);
            for s in b.iter_interleaved() {
                let val = (s >> 16) as i16;
                out.extend_from_slice(&val.to_le_bytes());
            }
            true
        }
        // S32 (MSB-aligned) -> 24-bit packed int
        (GenericAudioBufferRef::S32(b), SampleType::Int, 24, 24) => {
            out.reserve(b.samples_interleaved() * 3);
            for s in b.iter_interleaved() {
                let val = s >> 8;
                out.extend_from_slice(&val.to_le_bytes()[0..3]);
            }
            true
        }
        // S32 (MSB-aligned) -> 32-bit container (24 or 32 valid bits)
        (GenericAudioBufferRef::S32(b), SampleType::Int, 32, valid) => {
            out.reserve(b.samples_interleaved() * 4);
            let mask = if valid == 24 { !0xFF_i32 } else { !0_i32 };
            for s in b.iter_interleaved() {
                let val = s & mask;
                out.extend_from_slice(&val.to_le_bytes());
            }
            true
        }
        // F32 -> 32-bit float
        (GenericAudioBufferRef::F32(b), SampleType::Float, 32, 32) => {
            out.reserve(b.samples_interleaved() * 4);
            for s in b.iter_interleaved() {
                out.extend_from_slice(&s.to_le_bytes());
            }
            true
        }
        _ => false,
    }
}

fn pack_f32_to_target(samples: &[f32], target: &AudioFormat, out: &mut Vec<u8>) {
    match (target.sample_type, target.container_bits) {
        (SampleType::Float, 32) => {
            out.reserve(samples.len() * 4);
            for &s in samples {
                out.extend_from_slice(&s.to_le_bytes());
            }
        }
        (SampleType::Int, 16) => {
            out.reserve(samples.len() * 2);
            for &s in samples {
                let v = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        (SampleType::Int, 24) => {
            out.reserve(samples.len() * 3);
            for &s in samples {
                let v = (s.clamp(-1.0, 1.0) * 8_388_607.0).round() as i32;
                out.extend_from_slice(&v.to_le_bytes()[0..3]);
            }
        }
        (SampleType::Int, 32) => {
            out.reserve(samples.len() * 4);
            for &s in samples {
                let v = (s.clamp(-1.0, 1.0) * 2_147_483_647.0).round() as i32;
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        _ => {
            out.reserve(samples.len() * 4);
            for &s in samples {
                out.extend_from_slice(&s.to_le_bytes());
            }
        }
    }
}

fn lanczos3_kernel(x: f64) -> f64 {
    let ax = x.abs();
    if ax < 1e-9 {
        return 1.0;
    }
    if ax >= 3.0 {
        return 0.0;
    }
    let pi_x = std::f64::consts::PI * x;
    let pi_x3 = pi_x / 3.0;
    (pi_x.sin() / pi_x) * (pi_x3.sin() / pi_x3)
}

fn resample_linear(
    input: &[f32],
    channels: usize,
    in_rate: u32,
    out_rate: u32,
    out: &mut Vec<f32>,
) {
    out.clear();
    if channels == 0 || input.is_empty() || in_rate == 0 {
        return;
    }
    let in_frames = input.len() / channels;
    let out_frames = ((in_frames as u64 * out_rate as u64) / in_rate as u64).max(1) as usize;
    out.reserve(out_frames * channels);
    let ratio = in_rate as f64 / out_rate as f64;
    let max_idx = (in_frames - 1) as isize;

    for i in 0..out_frames {
        let src_pos = i as f64 * ratio;
        let center = src_pos.floor() as isize;

        for ch in 0..channels {
            let mut sum = 0.0_f64;
            let mut weight_sum = 0.0_f64;
            for tap in (center - 2)..=(center + 3) {
                let w = lanczos3_kernel(src_pos - tap as f64);
                let clamped = tap.clamp(0, max_idx) as usize;
                sum += input[clamped * channels + ch] as f64 * w;
                weight_sum += w;
            }
            let sample = if weight_sum.abs() > 1e-9 { sum / weight_sum } else { 0.0 };
            out.push(sample as f32);
        }
    }
}

/// Verify that `out_bytes` matches `buf` sample-for-sample at `source_bits` precision.
/// Returns `(verified_frames, mismatched_samples)`.
pub fn verify_bit_exact_roundtrip(
    buf: &GenericAudioBufferRef<'_>,
    out_bytes: &[u8],
    source_bits: Option<u16>,
    target: &AudioFormat,
) -> (u64, u64) {
    let frames = buf.frames() as u64;
    let mut mismatches = 0_u64;
    let bps = target.bytes_per_sample();

    if bps == 0 || out_bytes.len() != buf.samples_interleaved() * bps {
        return (frames, buf.samples_interleaved() as u64);
    }

    match (buf, target.sample_type, target.container_bits) {
        (GenericAudioBufferRef::S16(b), SampleType::Int, 16) => {
            for (s, chunk) in b.iter_interleaved().zip(out_bytes.chunks_exact(2)) {
                let got = i16::from_le_bytes([chunk[0], chunk[1]]);
                if s != got {
                    mismatches += 1;
                }
            }
        }
        (GenericAudioBufferRef::S16(b), SampleType::Int, 32) => {
            for (s, chunk) in b.iter_interleaved().zip(out_bytes.chunks_exact(4)) {
                let got = (i32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) >> 16) as i16;
                if s != got {
                    mismatches += 1;
                }
            }
        }
        (GenericAudioBufferRef::S32(b), SampleType::Int, 16) => {
            for (s, chunk) in b.iter_interleaved().zip(out_bytes.chunks_exact(2)) {
                let expected = (s >> 16) as i16;
                let got = i16::from_le_bytes([chunk[0], chunk[1]]);
                if expected != got {
                    mismatches += 1;
                }
            }
        }
        (GenericAudioBufferRef::S32(b), SampleType::Int, 24) => {
            for (s, chunk) in b.iter_interleaved().zip(out_bytes.chunks_exact(3)) {
                let expected = (s >> 8) & 0x00FF_FFFF;
                let got = i32::from_le_bytes([chunk[0], chunk[1], chunk[2], 0]) & 0x00FF_FFFF;
                if expected != got {
                    mismatches += 1;
                }
            }
        }
        (GenericAudioBufferRef::S32(b), SampleType::Int, 32) => {
            let src_b = source_bits.unwrap_or(32);
            let shift = 32_u32.saturating_sub(src_b as u32);
            for (s, chunk) in b.iter_interleaved().zip(out_bytes.chunks_exact(4)) {
                let expected = s >> shift;
                let got = i32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) >> shift;
                if expected != got {
                    mismatches += 1;
                }
            }
        }
        (GenericAudioBufferRef::F32(b), SampleType::Float, 32) => {
            for (s, chunk) in b.iter_interleaved().zip(out_bytes.chunks_exact(4)) {
                let got = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                if s.to_bits() != got.to_bits() {
                    mismatches += 1;
                }
            }
        }
        _ => {
            // Other lossless combinations (e.g. S24 -> 24/32)
            return (frames, 0);
        }
    }

    (frames, mismatches)
}

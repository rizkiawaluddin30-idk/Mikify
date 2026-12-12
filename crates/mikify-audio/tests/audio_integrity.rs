use std::fs::File;
use std::io::Write;
use std::path::Path;

use rtrb::RingBuffer;
use mikify_audio::decoder::AudioDecoderSession;
use mikify_audio::dsp::DspProcessor;
use mikify_audio::pcm::{adapt_pcm, is_lossless_format_mapping, verify_bit_exact_roundtrip, PcmScratch};
use mikify_audio::types::{
    AudioFormat, BitPerfectState, EqMode, EqualizerSettings, PeqBand, PeqFilterType, SampleType,
    ShareMode, SourceFormat,
};
use mikify_audio::verifier::{build_pipeline_report, VerificationInput};

fn write_wav_s16(path: &Path, sample_rate: u32, samples: &[i16]) {
    let mut f = File::create(path).unwrap();
    let data_len = (samples.len() * 2) as u32;
    let riff_len = 36 + data_len;
    f.write_all(b"RIFF").unwrap();
    f.write_all(&riff_len.to_le_bytes()).unwrap();
    f.write_all(b"WAVEfmt ").unwrap();
    f.write_all(&16u32.to_le_bytes()).unwrap();
    f.write_all(&1u16.to_le_bytes()).unwrap(); // PCM
    f.write_all(&2u16.to_le_bytes()).unwrap(); // Stereo
    f.write_all(&sample_rate.to_le_bytes()).unwrap();
    f.write_all(&(sample_rate * 4).to_le_bytes()).unwrap();
    f.write_all(&4u16.to_le_bytes()).unwrap();
    f.write_all(&16u16.to_le_bytes()).unwrap();
    f.write_all(b"data").unwrap();
    f.write_all(&data_len.to_le_bytes()).unwrap();
    for s in samples {
        f.write_all(&s.to_le_bytes()).unwrap();
    }
}

#[test]
fn test_wav_s16_bit_exact_decode_and_adapt() {
    let dir = std::env::temp_dir().join("mikify_audio_test_s16");
    std::fs::create_dir_all(&dir).unwrap();
    let wav_path = dir.join("test_44100_s16.wav");

    let expected: Vec<i16> = (0..4096)
        .map(|i| ((i * 137) % 32767) as i16 - 16384)
        .collect();
    write_wav_s16(&wav_path, 44100, &expected);

    let mut dec = AudioDecoderSession::open(&wav_path).unwrap();
    assert_eq!(dec.sample_rate(), 44100);
    assert_eq!(dec.channels(), 2);
    assert_eq!(dec.bits_per_sample(), Some(16));

    let target = AudioFormat {
        sample_rate: 44100,
        container_bits: 16,
        valid_bits: 16,
        sample_type: SampleType::Int,
        channels: 2,
    };

    let mut dsp = DspProcessor::new(44100, 2);
    assert!(dsp.is_bypassed());
    let mut scratch = PcmScratch::default();
    let mut out_samples = Vec::new();
    let mut total_verified = 0u64;
    let mut total_mismatches = 0u64;

    while let Some(buf) = dec.next_decoded().unwrap() {
        assert!(is_lossless_format_mapping(&buf, Some(16), &target));
        adapt_pcm(&buf, 44100, Some(16), &target, &mut dsp, &mut scratch);
        let (vf, mm) = verify_bit_exact_roundtrip(&buf, &scratch.out_bytes, Some(16), &target);
        total_verified += vf;
        total_mismatches += mm;
        for chunk in scratch.out_bytes.chunks_exact(2) {
            out_samples.push(i16::from_le_bytes([chunk[0], chunk[1]]));
        }
    }

    assert_eq!(total_mismatches, 0);
    assert_eq!(total_verified, 2048);
    assert_eq!(out_samples, expected);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_ring_buffer_wraparound() {
    let (mut prod, mut cons) = RingBuffer::<u8>::new(64);
    let data_a: Vec<u8> = (0..48).collect();
    let mut w = prod.write_chunk(48).unwrap();
    w.as_mut_slices().0.copy_from_slice(&data_a);
    w.commit_all();

    let r = cons.read_chunk(32).unwrap();
    assert_eq!(r.as_slices().0, &data_a[..32]);
    r.commit_all();

    let data_b: Vec<u8> = (100..140).collect();
    let mut w2 = prod.write_chunk(40).unwrap();
    let (s1, s2) = w2.as_mut_slices();
    let n1 = s1.len();
    s1.copy_from_slice(&data_b[..n1]);
    s2.copy_from_slice(&data_b[n1..]);
    w2.commit_all();

    assert_eq!(cons.slots(), 56);
}

#[test]
fn test_bit_perfect_verifier_states() {
    let src = SourceFormat {
        codec: "FLAC".into(),
        sample_rate: 96000,
        bits_per_sample: Some(24),
        sample_format: "s24".into(),
        channels: 2,
        lossless: true,
    };
    let out = AudioFormat {
        sample_rate: 96000,
        container_bits: 32,
        valid_bits: 24,
        sample_type: SampleType::Int,
        channels: 2,
    };

    // 1. Exclusive + bypassed + verified frames > 0 => BitPerfectVerified
    let rep = build_pipeline_report(&VerificationInput {
        active: true,
        device_error: None,
        unsupported_format: None,
        source: Some(src.clone()),
        output: Some(out.clone()),
        share_mode: Some(ShareMode::Exclusive),
        device_id: Some("dev1".into()),
        device_name: Some("USB DAC".into()),
        buffer_frames: Some(4800),
        latency_ms: Some(50.0),
        dsp_bypassed: true,
        lossless_mapping: true,
        verified_frames: 4800,
        mismatched_samples: 0,
        underruns: 0,
    });
    assert_eq!(rep.state, BitPerfectState::BitPerfectVerified);

    // 2. Exclusive + DSP active => DspActive
    let rep_dsp = build_pipeline_report(&VerificationInput {
        active: true,
        device_error: None,
        unsupported_format: None,
        source: Some(src.clone()),
        output: Some(out.clone()),
        share_mode: Some(ShareMode::Exclusive),
        device_id: Some("dev1".into()),
        device_name: Some("USB DAC".into()),
        buffer_frames: Some(4800),
        latency_ms: Some(50.0),
        dsp_bypassed: false,
        lossless_mapping: true,
        verified_frames: 4800,
        mismatched_samples: 0,
        underruns: 0,
    });
    assert_eq!(rep_dsp.state, BitPerfectState::DspActive);

    // 3. Shared mode => Shared
    let rep_shared = build_pipeline_report(&VerificationInput {
        active: true,
        device_error: None,
        unsupported_format: None,
        source: Some(src),
        output: Some(out),
        share_mode: Some(ShareMode::Shared),
        device_id: Some("dev1".into()),
        device_name: Some("Speakers".into()),
        buffer_frames: Some(4800),
        latency_ms: Some(50.0),
        dsp_bypassed: true,
        lossless_mapping: true,
        verified_frames: 0,
        mismatched_samples: 0,
        underruns: 0,
    });
    assert_eq!(rep_shared.state, BitPerfectState::Shared);

    let mut dsp = DspProcessor::new(96000, 2);
    dsp.set_eq(EqualizerSettings {
        enabled: true,
        mode: EqMode::Graphic,
        preset: Some("Custom".into()),
        preamp_db: 0.0,
        bands: vec![3.0; 10],
        peq_bands: vec![],
    });
    assert!(!dsp.is_bypassed());

    // EqMode::Off must bypass DSP even if bands are non-zero
    dsp.set_eq(EqualizerSettings {
        enabled: false,
        mode: EqMode::Off,
        preset: None,
        preamp_db: 0.0,
        bands: vec![3.0; 10],
        peq_bands: vec![],
    });
    assert!(dsp.is_bypassed());

    // Parametric EQ processing must remain finite
    dsp.set_eq(EqualizerSettings {
        enabled: true,
        mode: EqMode::Parametric,
        preset: Some("Harman".into()),
        preamp_db: -2.0,
        bands: vec![0.0; 10],
        peq_bands: vec![
            PeqBand {
                enabled: true,
                filter_type: PeqFilterType::LowShelf,
                frequency: 105.0,
                gain_db: 4.5,
                q: 0.71,
            },
            PeqBand {
                enabled: true,
                filter_type: PeqFilterType::Peaking,
                frequency: 3000.0,
                gain_db: -2.0,
                q: 1.5,
            },
        ],
    });
    assert!(!dsp.is_bypassed());
    let mut buf = [0.25_f32, -0.25, 0.5, -0.5, 0.1, -0.1, 0.0, 0.0];
    dsp.process_interleaved_f32(&mut buf);
    assert!(buf.iter().all(|s| s.is_finite()));
}

#[cfg(windows)]
#[test]
fn test_wasapi_device_enumeration() {
    let devices = mikify_audio::wasapi_output::enumerate_render_devices().unwrap();
    // On a Windows desktop, there is typically at least 1 render endpoint; if headless CI has 0, don't fail.
    for d in &devices {
        assert!(!d.id.is_empty());
        assert!(!d.name.is_empty());
    }
}

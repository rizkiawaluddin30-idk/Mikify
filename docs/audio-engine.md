# Mikify Audio Engine

## Pipeline

`Audio File → Symphonia Decoder → PCM Format Adapter → Bounded rtrb Ring Buffer → WASAPI Render Thread → Audio Endpoint`

## Bit-Perfect Verification Model

Bit-perfect status is never inferred from Exclusive Mode alone. `verifier::build_pipeline_report` evaluates:

1. **WASAPI Exclusive Mode** active.
2. **Sample rate match** (no resampling).
3. **Channel count match**.
4. **DSP & software volume bypass** (EQ off, ReplayGain inactive, volume = 100%, unmuted).
5. **Lossless PCM format mapping** (e.g., Symphonia FLAC `S32` MSB-aligned samples packed directly to `S16`, `S24`, or `S24in32` without float conversion).
6. **Runtime PCM round-trip check** (`verify_bit_exact_roundtrip`) confirming `verified_frames > 0` and `mismatched_samples == 0`.

Software verification proves bit-exact PCM delivery into the WASAPI exclusive endpoint buffer; downstream hardware behavior (external DAC clock, digital volume, or analog stage) cannot be measured by software.

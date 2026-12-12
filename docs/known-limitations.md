# Known Limitations

1. **Downstream Hardware**: Software verification confirms bit-exact PCM delivery to the Windows WASAPI exclusive endpoint buffer. It cannot verify downstream DAC analog conversion or external hardware volume/DSP.
2. **DSD / DoP**: DSD and SACD ISO formats are not supported in this release; PCM formats (`FLAC`, `WAV`, `ALAC`, `MP3`, `AAC`, `OGG Vorbis`, `Opus`, `AIFF`) are prioritized.
3. **Exclusive Mode Device Sharing**: When WASAPI Exclusive Mode is active, other Windows applications cannot play audio to the same endpoint simultaneously.
4. **Hardware-Specific Exclusive Quirks**: Some USB/HDMI audio drivers reject event-driven exclusive mode; Mikify automatically falls back to polling exclusive mode, and optionally to Shared Mode if `fallbackToShared` is enabled.

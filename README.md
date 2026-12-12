# Mikify

Mikify is a local-first Windows desktop music player built with **Rust**, **Tauri 2**, **Svelte 5**, **Tailwind CSS 4**, **Symphonia**, **WASAPI**, and **SQLite**.

## Key Features

- **Native Windows WASAPI Audio**: Supports both Shared Mode and Exclusive Mode with automatic sample-rate switching and hot-plug device detection.
- **Bit-Perfect Verification Pipeline**: Explicitly verifies WASAPI Exclusive Mode, sample-rate match, channel match, DSP/volume bypass, and runtime PCM round-trip integrity (`BitPerfectVerified` vs `ExclusiveUnverified`, `Shared`, `DspActive`, `Resampling`, `UnsupportedFormat`, `DeviceError`).
- **Local Music Library**: Recursive folder scanning (`FLAC`, `WAV`, `MP3`, `AAC`/`M4A`, `ALAC`, `OGG Vorbis`, `Opus`, `AIFF`), `lofty` metadata extraction, content-addressed SHA-256 artwork caching with 320px thumbnails, and SQLite + FTS5 full-text search.
- **Playback & Desktop Integration**: Gapless playback, ReplayGain (Track/Album), 10-band biquad peaking EQ, queue management, playlists, favorites, playback history, mini-player, system tray, and Windows SMTC media key integration.

## Development

```powershell
npm install
cargo test --workspace
npm run check
npm run tauri dev
```

## Building the Windows Installer

```powershell
npx tauri build
```

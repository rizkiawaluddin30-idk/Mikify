# Mikify Architecture

Mikify is organized as a Rust workspace paired with a Svelte 5 SPA frontend:

- `crates/mikify-audio`: Independent real-time audio engine (Symphonia decoder, PCM adapter, 10-band biquad DSP, `rtrb` ring buffer, WASAPI Shared/Exclusive output, bit-perfect verifier).
- `crates/mikify-library`: SQLite persistence (`rusqlite` bundled with FTS5), `lofty` metadata extraction, SHA-256 filesystem artwork cache, and incremental `walkdir` folder scanner.
- `src-tauri`: Tauri 2 host application (`AppState`, `QueueManager`, IPC commands, event bridge, system tray, Windows SMTC via `souvlaki`).
- `src/`: Svelte 5 (runes) + TypeScript + Tailwind CSS 4 frontend with virtualized track tables, dynamic artwork color extraction, and `requestAnimationFrame` progress interpolation.

## Threading & Real-Time Isolation

1. **WASAPI Render Thread (`mikify-wasapi-render`)**: Runs on a dedicated OS thread with COM MTA initialized. Performs zero file I/O, zero heap allocations, and zero blocking locks inside the render loop—only reading from the `rtrb` ring buffer into a pre-allocated scratch buffer.
2. **Audio Engine Thread (`mikify-audio-engine`)**: Handles Symphonia decoding, PCM adaptation, DSP, stream lifecycle, and throttled (~4 Hz) position updates.
3. **Background Scanner**: Runs on `tokio::task::spawn_blocking` so library scanning and artwork caching never interrupt audio playback.

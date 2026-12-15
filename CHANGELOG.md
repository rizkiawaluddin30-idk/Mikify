# Changelog

## [2.0.2] - 2026-12-15

### Windows Desktop Updates
- **WASAPI Exclusive Mode + Lanczos-3 Resampling**: Keeps WASAPI Exclusive Mode active (bypassing Windows Audio Mixer/APO) with 6-tap Lanczos-3 sinc resampling for DACs/speakers that do not expose 44.1 kHz (e.g. Edifier M60 48/96 kHz), while preserving Bit-Perfect Verified for native sample rates.
- **Smooth 220ms Cosine Play/Pause Fade**: Added click-free 220ms cosine S-curve fade-in/fade-out on Windows WASAPI and YouTube Music without altering steady-state Bit-Perfect PCM samples.
- **Mini Player & Search UX**: Kept YouTube Music playing seamlessly inside Mini Player (with full YouTube metadata & transport controls), swapped Mini Player icons, made Mini Player freely draggable, removed duplicate sidebar Settings button, and auto-focused Search input on open.
- **Windows OS Media Controls (SMTC) Sync**: Routed all SMTC actions through the unified playback coordinator and added a loopback HTTP artwork server so local track cover art and metadata stay 100% synchronized across Local ↔ YouTube Music.

### Android
- **Adaptive Mobile UI**: Fixed header search pill overlap, YouTube Music search button clipping, and Albums/Tracks/Artists filter & sort overflow across narrow viewports, aspect ratios, and large Display/Screen Zoom settings (e.g. Samsung A24).
- Updated Android `versionCode` to `20002` and `versionName` to `2.0.2`.

## [2.0.1] - 2026-12-13

### Bug Fixes
- **Android YouTube Music (~1-Minute Cutoff & Distant Seek Error)**: Removed the spoofed Windows Desktop User-Agent from `BackgroundWebView` so Chromium uses the native Android WebView User-Agent, and enabled third-party cookies (`CookieManager.setAcceptThirdPartyCookies`) to prevent YouTube BotGuard 403 blocks on subsequent DASH chunks.
- **Windows Desktop Mixed-Source Playlist & SMTC Sync**: Kept `#mikify-yt-player` permanently mounted in `App.svelte`, validated `iframe.isConnected` before reusing `YT.Player`, and guarded inactive YouTube callbacks (`if (!this.active) return;`) so `Local → YouTube → Local → YouTube` transitions work seamlessly without overwriting Windows SMTC metadata.

## [2.0.0] - 2026-12-13

### Android Overhaul & Major Fixes
- **Android USB DAC Bit-Perfect Engine (UAC1 & UAC2)**:
  - Fixed UAC2 High-Speed `bInterval` timing (`8,000 microframes/sec` vs UAC1 `1,000 frames/sec`) in `usb_audio.cpp` and `UsbAudioHelper.kt`, eliminating 8x-speed distortion.
  - Added `GET_CUR` sample-rate readback verification so `Bit-Perfect Verified` is only reported when the DAC confirms the requested rate.
  - Added frame-aligned ring buffer reads/writes, `nativeSetPaused`, `nativeFlush`, seek support, and graceful USB DAC disconnect fallback.
- **YouTube Music Background Playback**:
  - Added `MikifyPlaybackService` (`foregroundServiceType="mediaPlayback"`) with `MediaSession`, `MediaStyle` notification, `AudioFocusRequest`, `PARTIAL_WAKE_LOCK`, and WebView `visibilitychange` recovery so streaming continues across Home, app-switching, and screen-lock.
- **Two-Tier Navigation Stack & System Back**:
  - Implemented `baseRoute` + `navStack` in `AppStore` so Android Back button, swipe-back gesture, and in-app Back buttons pop nested pages (`Home → Album → Back → Home`, `Artists → Artist → Album → Back → Artist → Back → Artists`, `Search → Detail → Back → Search`, `Base → Settings → Back → Base`) before exiting.
- **Native Android Folder Selection (SAF)**:
  - Replaced hardcoded folder buttons with `ACTION_OPEN_DOCUMENT_TREE` (`Select Music Folders` pill) and persistent URI permissions.
- **UI/UX & 4 Complete Themes**:
  - Static 6-column bottom navigation (`Home, YouTube, Albums, Artists, Tracks, Playlists`) with all items visible simultaneously.
  - Larger search bar in `TitleBar`.
  - Four complete visual identities: **Black Liquid Glass** (default), **Classic Black** (Material You tonal surfaces, no blur), **Retro** (pixel/monospace typography, warm brown, selective rainbow accents), and **Spotify** (`#1DB954`, `#1ED760`, `#191414`, `#535353`, `#B3B3B3`).
  - Added contextual descriptions in Settings, removed Output Device selector on Android, and updated Android Audio Output terminology.
- **Mixed-Source Playlist Queue & MediaSession Sync**:
  - Unified Local and YouTube Music tracks into one sequential queue (`mixedQueue`) supporting Next, Previous, Shuffle, Repeat One, Repeat All, and Android MediaSession timeline/seek controls.

### Known Limitations
- **Android YouTube Music Distant Seeking**: Distant forward/backward seeking on background YouTube Music streams may occasionally stall due to YouTube IFrame MSE buffering in headless WebView and is tracked for future maintenance.

import { invoke as tauriInvoke } from '@tauri-apps/api/core';
import { artworkUrl, invoke, isTauri, listen } from '../services/ipc';
import type {
  Album,
  AppSettings,
  Artist,
  AudioDevice,
  AudioErrorPayload,
  Genre,
  HistoryEntry,
  LibraryOverview,
  PipelineReport,
  PlaybackState,
  Playlist,
  PlaylistItem,
  PositionPayload,
  QueueState,
  RepeatMode,
  ScanProgress,
  Track,
} from '../types/ipc';
import { applyTheme, extractColorsFromUrl, resetTheme } from '../utils/color';
import { syncSystemMediaSession } from '../utils/mediaSession';
import { applyAppTheme, applyRetroStyle, getSavedRetroStyle, getSavedThemeId, type AppThemeId, type RetroStyle } from '../utils/theme';

export type Route =
  | { name: 'home' }
  | { name: 'albums' }
  | { name: 'album'; id: number }
  | { name: 'artists' }
  | { name: 'artist'; id: number }
  | { name: 'tracks' }
  | { name: 'playlists' }
  | { name: 'playlist'; id: number }
  | { name: 'favorites' }
  | { name: 'youtube' }
  | { name: 'nowPlaying' }
  | { name: 'settings' };

export type MixedQueueItem =
  | { kind: 'local'; track: Track }
  | {
      kind: 'youtube';
      track: {
        videoId: string;
        title: string;
        artist: string;
        album: string;
        durationText: string;
        durationMs: number;
        thumbnailUrl: string | null;
      };
    };

export interface Toast {
  id: number;
  message: string;
  kind: 'info' | 'error' | 'success';
}

const BASE_ROUTES = new Set<Route['name']>([
  'home',
  'youtube',
  'albums',
  'artists',
  'tracks',
  'playlists',
]);

function sameRouteTarget(a: Route, b: Route): boolean {
  if (a.name !== b.name) return false;
  const aid = 'id' in a ? a.id : undefined;
  const bid = 'id' in b ? b.id : undefined;
  return aid === bid;
}

class AppStore {
  baseRoute = $state<Route>({ name: 'home' });
  navStack = $state<Route[]>([]);
  get route(): Route {
    return this.navStack.length > 0 ? this.navStack[this.navStack.length - 1] : this.baseRoute;
  }
  private searchReopenOnBack = false;
  private usbSeekBaseMs = 0;
  overview = $state<LibraryOverview | null>(null);
  albums = $state<Album[]>([]);
  artists = $state<Artist[]>([]);
  genres = $state<Genre[]>([]);
  playlists = $state<Playlist[]>([]);
  favorites = $state<Track[]>([]);
  history = $state<HistoryEntry[]>([]);

  playback = $state<PlaybackState>({
    status: 'stopped',
    track: null,
    positionMs: 0,
    durationMs: 0,
    volume: 1.0,
    muted: false,
    shuffle: false,
    repeat: 'off',
    queueIndex: null,
    queueLength: 0,
  });

  interpolatedPositionMs = $state(0);
  private lastPosPayload: PositionPayload | null = null;
  private rafId: number | null = null;

  queue = $state<QueueState>({ tracks: [], currentIndex: null });
  mixedQueue = $state<MixedQueueItem[]>([]);
  mixedQueueIndex = $state<number | null>(null);
  get isMixedQueueActive(): boolean {
    return this.mixedQueue.length > 0 && this.mixedQueueIndex !== null;
  }
  devices = $state<AudioDevice[]>([]);
  pipeline = $state<PipelineReport>({
    state: 'inactive',
    source: null,
    output: null,
    shareMode: null,
    deviceId: null,
    deviceName: null,
    bufferFrames: null,
    latencyMs: null,
    verifiedFrames: 0,
    mismatchedSamples: 0,
    underruns: 0,
    checks: [],
    notes: [],
  });

  settings = $state<AppSettings>({
    dynamicArtwork: true,
    motion: 'system',
    replayGain: 'off',
    gapless: true,
    minimizeToTray: false,
    equalizer: {
      enabled: false,
      mode: 'off',
      preset: 'Flat',
      preampDb: 0,
      bands: Array(10).fill(0),
      peqBands: [
        { enabled: true, filterType: 'lowShelf', frequency: 80, gainDb: 0, q: 0.71 },
        { enabled: true, filterType: 'peaking', frequency: 250, gainDb: 0, q: 1.0 },
        { enabled: true, filterType: 'peaking', frequency: 1000, gainDb: 0, q: 1.0 },
        { enabled: true, filterType: 'peaking', frequency: 4000, gainDb: 0, q: 1.2 },
        { enabled: true, filterType: 'highShelf', frequency: 10000, gainDb: 0, q: 0.71 },
      ],
    },
    audio: { deviceId: null, shareMode: 'shared', fallbackToShared: true, bufferMs: 100 },
  });

  scanProgress = $state<ScanProgress | null>(null);
  queueOpen = $state(false);
  pipelineOpen = $state(false);
  searchOpen = $state(false);
  miniPlayer = $state(false);
  playlistPickerTarget = $state<
    | { kind: 'local'; trackId: number; title: string }
    | {
        kind: 'youtube';
        youtube: {
          videoId: string;
          title: string;
          artist: string;
          album: string;
          durationMs: number;
          thumbnailUrl: string | null;
        };
      }
    | null
  >(null);
  toasts = $state<Toast[]>([]);
  themeId = $state<AppThemeId>(getSavedThemeId());
  retroStyle = $state<RetroStyle>(getSavedRetroStyle());
  private nextToastId = 1;
  readonly isPreview = !isTauri();

  syncRetroDisplayMode() {
    const mode = this.themeId === 'retro' ? this.retroStyle : 'default';
    try {
      (window as any).MikifyMedia?.setRetroDisplayMode?.(mode);
    } catch {
      // Desktop / non-Android WebView
    }
  }

  setTheme(id: AppThemeId) {
    this.themeId = id;
    applyAppTheme(id);
    this.syncRetroDisplayMode();
  }

  setRetroStyle(style: RetroStyle) {
    this.retroStyle = style;
    applyRetroStyle(style);
    this.syncRetroDisplayMode();
  }

  switchTab(route: Route) {
    this.baseRoute = route;
    this.navStack = [];
    this.searchReopenOnBack = false;
  }

  navigate(route: Route) {
    if (BASE_ROUTES.has(route.name)) {
      this.switchTab(route);
      return;
    }
    if (!sameRouteTarget(this.route, route)) {
      this.navStack = [...this.navStack, route];
    }
  }

  navigateFromSearch(route: Route) {
    this.searchReopenOnBack = true;
    this.searchOpen = false;
    this.navigate(route);
  }

  closeNowPlaying() {
    if (this.navStack.length > 0 && this.navStack[this.navStack.length - 1].name === 'nowPlaying') {
      this.navStack = this.navStack.slice(0, -1);
    }
  }

  goBack(): boolean {
    if ((window as any).__mikifyRetroBack?.()) {
      return true;
    }
    if (this.playlistPickerTarget) {
      this.playlistPickerTarget = null;
      return true;
    }
    if (this.queueOpen) {
      this.queueOpen = false;
      return true;
    }
    if (this.pipelineOpen) {
      this.pipelineOpen = false;
      return true;
    }
    if (this.searchOpen) {
      this.searchOpen = false;
      this.searchReopenOnBack = false;
      return true;
    }
    if (this.navStack.length > 0) {
      this.navStack = this.navStack.slice(0, -1);
      if (this.navStack.length === 0 && this.searchReopenOnBack) {
        this.searchReopenOnBack = false;
        this.searchOpen = true;
      }
      return true;
    }
    return false;
  }

  private onPopState = () => {
    if (this.goBack()) {
      window.history.pushState({ mikifyGuard: true }, '');
    }
  };

  toast(message: string, kind: Toast['kind'] = 'info') {
    const id = this.nextToastId++;
    this.toasts = [...this.toasts, { id, message, kind }];
    setTimeout(() => {
      this.toasts = this.toasts.filter((t) => t.id !== id);
    }, 4000);
  }

  private get androidAudio(): any {
    return typeof window !== 'undefined' ? (window as any).MikifyMedia : null;
  }

  private async playAndroidLocalTrack(track: Track, startMs = 0) {
    const bridge = this.androidAudio;
    if (!bridge) return;
    void tauriInvoke('stop_android_usb_playback').catch(() => {});

    const wantExclusive = this.settings.audio.shareMode === 'exclusive';
    if (wantExclusive) {
      try {
        const infoRaw = bridge.getUsbDacInfo?.();
        const info = infoRaw ? JSON.parse(infoRaw) : { connected: false };
        if (info.connected && info.permitted && bridge.startUsbStream) {
          const sr = track.sampleRate || 48000;
          const ch = track.channels || 2;
          const bits = track.bitDepth || 16;
          if (bridge.startUsbStream(sr, ch, bits)) {
            const targetBits = bridge.getUsbActiveBitDepth?.() || bits;
            const targetBytes = bridge.getUsbActiveBytesPerSample?.() || (targetBits <= 16 ? 2 : 4);
            const postInfoRaw = bridge.getUsbDacInfo?.();
            const postInfo = postInfoRaw ? JSON.parse(postInfoRaw) : {};
            const verified = Boolean(bridge.isUsbSampleRateVerified?.());
            await tauriInvoke('start_android_usb_playback', {
              path: track.path,
              targetBitDepth: targetBits,
              targetBytesPerSample: targetBytes,
              startPositionMs: startMs > 0 ? Math.round(startMs) : null,
            });
            this.usbSeekBaseMs = startMs;
            this.interpolatedPositionMs = startMs;
            this.playback = { ...this.playback, status: 'playing', durationMs: track.durationMs };

            const eqActive = this.settings.equalizer.mode !== 'off';
            const rgActive = this.settings.replayGain !== 'off';
            const volReduced = this.playback.volume < 0.999;
            const state: PipelineReport['state'] =
              eqActive || rgActive || volReduced
                ? 'dspActive'
                : verified
                  ? 'bitPerfectVerified'
                  : 'exclusiveUnverified';

            this.pipeline = {
              ...this.pipeline,
              state,
              deviceName: `${info.name} (USB Direct)`,
              shareMode: 'exclusive',
              notes: postInfo.debug ? [String(postInfo.debug)] : [],
              source: {
                codec: track.codec,
                sampleRate: sr,
                bitsPerSample: bits,
                sampleFormat: `${bits}-bit`,
                channels: ch,
                lossless: ['FLAC', 'WAV', 'ALAC'].includes(track.codec.toUpperCase()),
              },
              output: {
                sampleRate: sr,
                channels: ch,
                validBits: targetBits,
                containerBits: targetBits <= 16 ? 16 : 32,
                sampleType: 'int',
              },
            };
            this.syncAndroidLocalMetadata(track, true);
            return;
          }
        }
      } catch {
        // Fall through to Shared AudioFlinger
      }
    }

    bridge.stopUsbStream?.();
    bridge.playLocal(track.path);
    if (startMs > 0) {
      setTimeout(() => bridge.seekLocal?.(Math.round(startMs)), 120);
    }
    this.pipeline = {
      ...this.pipeline,
      state: 'shared',
      deviceName: 'Android AudioFlinger (System Mixer)',
      shareMode: 'shared',
      source: {
        codec: track.codec,
        sampleRate: track.sampleRate ?? 48000,
        bitsPerSample: track.bitDepth ?? 16,
        sampleFormat: `${track.bitDepth ?? 16}-bit`,
        channels: track.channels ?? 2,
        lossless: ['FLAC', 'WAV', 'ALAC'].includes(track.codec.toUpperCase()),
      },
      output: {
        sampleRate: 48000,
        channels: track.channels || 2,
        validBits: 16,
        containerBits: 16,
        sampleType: 'int',
      },
    };
    this.syncAndroidLocalMetadata(track, true);
  }

  private syncAndroidLocalMetadata(track: Track | null, isPlaying: boolean) {
    if (!track || !this.androidAudio) return;
    syncSystemMediaSession({
      title: track.title,
      artist: track.artistName,
      album: track.albumTitle,
      artworkUrl: track.artworkPath ?? track.artworkThumbPath,
      isPlaying,
      durationMs: this.playback.durationMs || track.durationMs,
      positionMs: Math.round(this.interpolatedPositionMs),
    });
  }

  private syncDesktopLocalMetadata(track: Track | null, isPlaying: boolean) {
    if (!track || this.androidAudio) return;
    syncSystemMediaSession({
      title: track.title,
      artist: track.artistName,
      album: track.albumTitle,
      artworkUrl: track.artworkPath ?? track.artworkThumbPath,
      isPlaying,
      durationMs: this.playback.durationMs || track.durationMs,
    });
  }

  async stopLocalForSourceSwitch() {
    if (this.androidAudio) {
      await tauriInvoke('stop_android_usb_playback').catch(() => {});
      try {
        this.androidAudio.stopUsbStream?.();
      } catch {
        // ignore
      }
      try {
        this.androidAudio.stopLocal?.();
      } catch {
        // ignore
      }
    } else if (this.playback.status === 'playing') {
      await invoke('pause_playback').catch(() => {});
    }
    this.playback = { ...this.playback, status: 'paused' };
  }

  async init() {
    applyAppTheme(this.themeId);
    applyRetroStyle(this.retroStyle);
    this.syncRetroDisplayMode();
    if (typeof window !== 'undefined') {
      window.history.replaceState({ mikifyRoot: true }, '');
      window.history.pushState({ mikifyGuard: true }, '');
      window.addEventListener('popstate', this.onPopState);
      (window as any).__mikifyHandleBack = () => this.goBack();
      (window as any).__mikifyLocalEnded = () => {
        void this.next();
      };
      (window as any).__mikifyLocalState = (st: string, dur: number) => {
        this.playback = {
          ...this.playback,
          status: st === 'playing' ? 'playing' : 'paused',
          durationMs: dur > 0 ? dur : this.playback.durationMs,
        };
        this.syncAndroidLocalMetadata(this.playback.track, st === 'playing');
      };
      (window as any).__mikifyLocalError = (msg: string) => {
        this.toast(msg, 'error');
      };
      (window as any).__mikifyUsbPermission = (granted: boolean) => {
        if (granted) {
          this.toast('USB DAC connected', 'success');
          if (this.playback.track && this.settings.audio.shareMode === 'exclusive') {
            void this.playAndroidLocalTrack(this.playback.track, this.interpolatedPositionMs);
          }
        }
      };
      (window as any).__mikifyUsbDetached = () => {
        void tauriInvoke('stop_android_usb_playback').catch(() => {});
        this.toast('USB DAC disconnected — switched to AudioFlinger', 'info');
        if (this.playback.track) {
          void this.playAndroidLocalTrack(this.playback.track, this.interpolatedPositionMs);
        }
      };
    }
    try {
      const [overview, playback, queue, devices, pipeline, settings, playlists, favorites] =
        await Promise.all([
          invoke('get_library'),
          invoke('get_playback_state'),
          invoke('get_queue'),
          invoke('get_audio_devices'),
          invoke('get_audio_status'),
          invoke('get_settings'),
          invoke('get_playlists'),
          invoke('get_favorites'),
        ]);
      this.overview = overview;
      this.playback = playback;
      this.interpolatedPositionMs = playback.positionMs;
      this.queue = queue;
      this.devices = devices;
      this.pipeline = pipeline;
      this.settings = settings;
      this.playlists = playlists;
      this.favorites = favorites;
      this.applyMotionPreference(settings.motion);
      this.updateDynamicTheme(playback.track);
    } catch (e) {
      this.toast(`Failed to load initial state: ${e}`, 'error');
    }

    await this.setupListeners();
    this.startPositionLoop();
  }

  private async setupListeners() {
    await listen('playback_state_changed', (st) => {
      this.playback = st;
      if (st.status !== 'playing') {
        this.interpolatedPositionMs = st.positionMs;
        this.lastPosPayload = null;
      }
      if (!this.androidAudio && st.track && (st.status === 'playing' || st.status === 'paused')) {
        void import('./youtube.svelte').then(({ youtube }) => {
          if (!youtube.active) {
            this.syncDesktopLocalMetadata(st.track, st.status === 'playing');
          }
        });
      }
    });
    await listen('playback_position_changed', (pos) => {
      this.lastPosPayload = pos;
      this.interpolatedPositionMs = pos.positionMs;
    });
    await listen('track_changed', (track) => {
      this.playback = { ...this.playback, track };
      this.interpolatedPositionMs = 0;
      this.lastPosPayload = null;
      this.updateDynamicTheme(track);
      if (track?.path && this.androidAudio?.playLocal) {
        void this.playAndroidLocalTrack(track);
      } else if (track && !this.androidAudio) {
        void import('./youtube.svelte').then(({ youtube }) => {
          if (!youtube.active) {
            this.syncDesktopLocalMetadata(track, this.playback.status === 'playing');
          }
        });
      }
    });
    await listen('queue_changed', (q) => {
      this.queue = q;
    });
    await listen('audio_device_changed', (devs) => {
      this.devices = devs;
    });
    await listen('audio_format_changed', (rep) => {
      this.pipeline = rep;
    });
    await listen('audio_error', (err: AudioErrorPayload) => {
      this.toast(err.message, 'error');
    });
    await listen('library_scan_progress', (p) => {
      this.scanProgress = p;
    });
    await listen('library_scan_completed', (s) => {
      this.scanProgress = null;
      this.toast(
        `Scan complete: +${s.added} added, ${s.updated} updated, ${s.removed} removed`,
        'success',
      );
      void this.refreshLibrary();
    });
    await listen('library_changed', () => {
      void this.refreshLibrary();
    });
    await listen('favorites_changed', () => {
      void invoke('get_favorites').then((f) => (this.favorites = f));
    });
    await listen('playlists_changed', (pls) => {
      this.playlists = pls;
    });
  }

  private startPositionLoop() {
    const tick = () => {
      if (this.androidAudio?.isUsbStreamActive?.() && this.playback.status === 'playing' && this.playback.track) {
        try {
          const frames = Number(this.androidAudio.getUsbPlayedFrames?.() ?? 0);
          const sr = this.playback.track.sampleRate || 48000;
          this.interpolatedPositionMs = this.usbSeekBaseMs + Math.round((frames * 1000) / sr);
        } catch {
          // ignore
        }
      } else if (this.androidAudio?.getPositionMs && this.playback.status === 'playing') {
        try {
          this.interpolatedPositionMs = this.androidAudio.getPositionMs();
        } catch {
          // ignore
        }
      } else if (this.playback.status === 'playing' && this.lastPosPayload?.playing) {
        const elapsed = Date.now() - this.lastPosPayload.emittedAt;
        this.interpolatedPositionMs = Math.min(
          this.lastPosPayload.durationMs,
          this.lastPosPayload.positionMs + Math.max(0, elapsed),
        );
      }
      this.rafId = requestAnimationFrame(tick);
    };
    this.rafId = requestAnimationFrame(tick);
  }

  destroy() {
    if (typeof window !== 'undefined') {
      window.removeEventListener('popstate', this.onPopState);
    }
    if (this.rafId !== null) {
      cancelAnimationFrame(this.rafId);
    }
  }

  async refreshLibrary() {
    const [overview, albums, artists, genres] = await Promise.all([
      invoke('get_library'),
      invoke('get_albums', {}),
      invoke('get_artists', {}),
      invoke('get_genres'),
    ]);
    this.overview = overview;
    this.albums = albums;
    this.artists = artists;
    this.genres = genres;
  }

  async updateDynamicTheme(track: Track | null) {
    if (getSavedThemeId() !== 'liquid-glass') {
      return;
    }
    if (!this.settings.dynamicArtwork || !track) {
      resetTheme();
      return;
    }
    const url = artworkUrl(track.artworkThumbPath ?? track.artworkPath);
    const theme = await extractColorsFromUrl(url);
    applyTheme(theme);
  }

  applyMotionPreference(pref: AppSettings['motion']) {
    if (pref === 'reduced') {
      document.documentElement.setAttribute('data-motion', 'reduced');
    } else {
      document.documentElement.removeAttribute('data-motion');
    }
  }

  clearMixedQueue() {
    this.mixedQueue = [];
    this.mixedQueueIndex = null;
  }

  removeFromMixedQueue(index: number) {
    if (index < 0 || index >= this.mixedQueue.length) return;
    const nextList = this.mixedQueue.filter((_, i) => i !== index);
    if (nextList.length === 0) {
      this.clearMixedQueue();
      return;
    }
    let nextIdx = this.mixedQueueIndex;
    if (nextIdx !== null) {
      if (index < nextIdx) nextIdx -= 1;
      else if (index === nextIdx) nextIdx = Math.min(nextIdx, nextList.length - 1);
    }
    this.mixedQueue = nextList;
    this.mixedQueueIndex = nextIdx;
  }

  async playMixedPlaylist(items: PlaylistItem[], startIndex: number) {
    const built: MixedQueueItem[] = [];
    let mappedStart = 0;
    items.forEach((it, idx) => {
      if (idx === startIndex) {
        mappedStart = built.length;
      }
      if (it.sourceType === 'local' && it.track) {
        built.push({ kind: 'local', track: it.track });
      } else if (it.sourceType === 'youtube' && it.youtube) {
        built.push({
          kind: 'youtube',
          track: {
            videoId: it.youtube.videoId,
            title: it.youtube.title,
            artist: it.youtube.artist,
            album: it.youtube.album,
            durationText: '',
            durationMs: it.youtube.durationMs,
            thumbnailUrl: it.youtube.thumbnailUrl,
          },
        });
      }
    });
    if (built.length === 0) return;
    this.mixedQueue = built;
    await this.playMixedQueueIndex(Math.min(mappedStart, built.length - 1));
  }

  async playMixedQueueIndex(index: number) {
    if (index < 0 || index >= this.mixedQueue.length) return;
    this.mixedQueueIndex = index;
    const entry = this.mixedQueue[index];
    const { youtube } = await import('./youtube.svelte');
    if (entry.kind === 'local') {
      youtube.stopForSourceSwitch();
      await invoke('play_track', { trackId: entry.track.id, context: [entry.track.id] });
    } else {
      await youtube.playTrack(entry.track, undefined, true);
    }
  }

  async playTrack(trackId: number, context?: number[]) {
    this.clearMixedQueue();
    const { youtube } = await import('./youtube.svelte');
    youtube.stopForSourceSwitch();
    await invoke('play_track', { trackId, context: context ?? null });
  }

  async togglePlay() {
    if (this.androidAudio && this.playback.track) {
      if (this.androidAudio.isUsbStreamActive?.()) {
        if (this.playback.status === 'playing') {
          this.androidAudio.pauseUsbStream?.();
          this.playback = { ...this.playback, status: 'paused' };
          this.syncAndroidLocalMetadata(this.playback.track, false);
        } else {
          this.androidAudio.resumeUsbStream?.();
          this.playback = { ...this.playback, status: 'playing' };
          this.syncAndroidLocalMetadata(this.playback.track, true);
        }
        return;
      }
      if (this.playback.status === 'playing') {
        this.androidAudio.pauseLocal();
      } else {
        this.androidAudio.resumeLocal();
      }
      return;
    }
    await invoke('toggle_playback');
  }

  async next() {
    if (this.isMixedQueueActive && this.mixedQueueIndex !== null) {
      const len = this.mixedQueue.length;
      if (len === 0) return;
      if (this.playback.repeat === 'one') {
        await this.playMixedQueueIndex(this.mixedQueueIndex);
        return;
      }
      if (this.playback.shuffle && len > 1) {
        let rnd = this.mixedQueueIndex;
        while (rnd === this.mixedQueueIndex) {
          rnd = Math.floor(Math.random() * len);
        }
        await this.playMixedQueueIndex(rnd);
        return;
      }
      const nextIdx = this.mixedQueueIndex + 1;
      if (nextIdx < len) {
        await this.playMixedQueueIndex(nextIdx);
      } else if (this.playback.repeat === 'all') {
        await this.playMixedQueueIndex(0);
      } else {
        await this.stopLocalForSourceSwitch();
        const { youtube } = await import('./youtube.svelte');
        youtube.stopForSourceSwitch();
      }
      return;
    }
    const { youtube } = await import('./youtube.svelte');
    if (youtube.active) {
      await youtube.next();
      return;
    }
    await invoke('next_track');
  }

  async prev() {
    if (this.isMixedQueueActive && this.mixedQueueIndex !== null) {
      const { youtube } = await import('./youtube.svelte');
      const posMs = youtube.active ? youtube.positionMs : this.interpolatedPositionMs;
      if (posMs > 3000) {
        if (youtube.active) youtube.seek(0);
        else await this.seek(0);
        return;
      }
      const len = this.mixedQueue.length;
      if (len === 0) return;
      if (this.playback.repeat === 'one') {
        if (youtube.active) youtube.seek(0);
        else await this.seek(0);
        return;
      }
      if (this.playback.shuffle && len > 1) {
        let rnd = this.mixedQueueIndex;
        while (rnd === this.mixedQueueIndex) {
          rnd = Math.floor(Math.random() * len);
        }
        await this.playMixedQueueIndex(rnd);
        return;
      }
      const prevIdx = this.mixedQueueIndex - 1;
      if (prevIdx >= 0) {
        await this.playMixedQueueIndex(prevIdx);
      } else if (this.playback.repeat === 'all') {
        await this.playMixedQueueIndex(len - 1);
      } else {
        if (youtube.active) youtube.seek(0);
        else await this.seek(0);
      }
      return;
    }
    const { youtube } = await import('./youtube.svelte');
    if (youtube.active) {
      await youtube.prev();
      return;
    }
    await invoke('previous_track');
  }

  async seek(ms: number) {
    this.interpolatedPositionMs = ms;
    if (this.androidAudio?.isUsbStreamActive?.() && this.playback.track) {
      await this.playAndroidLocalTrack(this.playback.track, ms);
      return;
    }
    if (this.androidAudio?.seekLocal) {
      this.androidAudio.seekLocal(Math.round(ms));
    }
    await invoke('seek_track', { positionMs: Math.round(ms) });
  }

  async setVolume(v: number) {
    if (this.androidAudio?.setVolumeLocal) {
      this.androidAudio.setVolumeLocal(v);
    }
    await invoke('set_volume', { volume: v });
  }

  async toggleMute() {
    await invoke('set_muted', { muted: !this.playback.muted });
  }

  async toggleShuffle() {
    await invoke('set_shuffle', { enabled: !this.playback.shuffle });
  }

  async cycleRepeat() {
    const order: RepeatMode[] = ['off', 'all', 'one'];
    const next = order[(order.indexOf(this.playback.repeat) + 1) % order.length];
    await invoke('set_repeat', { mode: next });
  }

  async toggleFavorite(trackId: number) {
    const newFav = await invoke('toggle_favorite', { trackId });
    if (this.playback.track?.id === trackId) {
      this.playback = {
        ...this.playback,
        track: { ...this.playback.track, favorite: newFav },
      };
    }
    this.favorites = await invoke('get_favorites');
  }

  async saveSettings(next: AppSettings) {
    const saved = await invoke('update_settings', { settings: next });
    this.settings = saved;
    this.applyMotionPreference(saved.motion);
    this.updateDynamicTheme(this.playback.track);
  }

  async toggleMiniPlayer() {
    const next = !this.miniPlayer;
    this.miniPlayer = next;
    await invoke('set_mini_player', { enabled: next });
  }
}

export const app = new AppStore();

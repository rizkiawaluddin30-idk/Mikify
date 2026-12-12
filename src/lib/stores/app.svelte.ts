import { Channel, invoke as tauriInvoke } from '@tauri-apps/api/core';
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
  PositionPayload,
  QueueState,
  RepeatMode,
  ScanProgress,
  Track,
} from '../types/ipc';
import { applyTheme, extractColorsFromUrl, resetTheme } from '../utils/color';
import { syncSystemMediaSession } from '../utils/mediaSession';
import { applyMobileTheme, getSavedMobileThemeId } from '../utils/theme';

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

export interface Toast {
  id: number;
  message: string;
  kind: 'info' | 'error' | 'success';
}

class AppStore {
  route = $state<Route>({ name: 'home' });
  previousRoute = $state<Route>({ name: 'home' });
  private routeHistory: Route[] = [];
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
  private nextToastId = 1;
  readonly isPreview = !isTauri();

  navigate(route: Route) {
    const sameRoute =
      route.name === this.route.name &&
      ('id' in route ? route.id : undefined) === ('id' in this.route ? this.route.id : undefined);
    if (!sameRoute) {
      this.routeHistory = [...this.routeHistory.slice(-29), this.route];
    }
    if (route.name === 'nowPlaying' && this.route.name !== 'nowPlaying') {
      this.previousRoute = this.route;
    }
    this.route = route;
  }

  closeNowPlaying() {
    this.route = this.previousRoute.name === 'nowPlaying' ? { name: 'home' } : this.previousRoute;
  }

  private onPopState = () => {
    if (this.searchOpen) {
      this.searchOpen = false;
      window.history.pushState({ mikifyGuard: true }, '');
      return;
    }
    if (this.playlistPickerTarget) {
      this.playlistPickerTarget = null;
      window.history.pushState({ mikifyGuard: true }, '');
      return;
    }
    if (this.queueOpen) {
      this.queueOpen = false;
      window.history.pushState({ mikifyGuard: true }, '');
      return;
    }
    if (this.pipelineOpen) {
      this.pipelineOpen = false;
      window.history.pushState({ mikifyGuard: true }, '');
      return;
    }
    if (this.route.name === 'nowPlaying') {
      this.closeNowPlaying();
      window.history.pushState({ mikifyGuard: true }, '');
      return;
    }
    if (this.routeHistory.length > 0) {
      const prev = this.routeHistory.pop()!;
      this.route = prev;
      window.history.pushState({ mikifyGuard: true }, '');
      return;
    }
    if (this.route.name !== 'home') {
      this.route = { name: 'home' };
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

  private async playAndroidLocalTrack(track: Track) {
    const bridge = this.androidAudio;
    if (!bridge) return;
    try {
      const infoRaw = bridge.getUsbDacInfo?.();
      const info = infoRaw ? JSON.parse(infoRaw) : { connected: false };
      if (info.connected && info.permitted && bridge.startUsbStream) {
        const started = bridge.startUsbStream(
          track.sampleRate || 48000,
          track.channels || 2,
          track.bitDepth || 16,
        );
        if (started) {
          this.playback = { ...this.playback, status: 'playing', durationMs: track.durationMs };
          this.pipeline = {
            ...this.pipeline,
            state: 'bitPerfectVerified',
            deviceName: `${info.name} (USB Direct)`,
            shareMode: 'exclusive',
            output: {
              sampleRate: track.sampleRate || 48000,
              channels: track.channels || 2,
              validBits: track.bitDepth || 16,
              containerBits: (track.bitDepth || 16) <= 16 ? 16 : 32,
              sampleType: 'int',
            },
          };
          this.syncAndroidLocalMetadata(track, true);

          const onChunk = new Channel<number[]>();
          onChunk.onmessage = (bytes) => {
            const u8 = new Uint8Array(bytes);
            let bin = '';
            const step = 8192;
            for (let i = 0; i < u8.length; i += step) {
              bin += String.fromCharCode(...u8.subarray(i, i + step));
            }
            bridge.writeUsbPcmBase64?.(btoa(bin));
          };
          const targetBits = bridge.getUsbActiveBitDepth?.() || track.bitDepth || 16;
          void tauriInvoke('decode_local_for_usb', {
            path: track.path,
            targetBitDepth: targetBits,
            onChunk,
          });
          return;
        }
      }
    } catch {
      // fall back to MediaPlayer
    }
    bridge.stopUsbStream?.();
    bridge.playLocal(track.path);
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
    });
  }

  async init() {
    applyMobileTheme(getSavedMobileThemeId());
    if (typeof window !== 'undefined') {
      window.history.replaceState({ mikifyRoot: true }, '');
      window.history.pushState({ mikifyGuard: true }, '');
      window.addEventListener('popstate', this.onPopState);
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
          this.toast('USB DAC connected — switching to Bit-Perfect', 'success');
          if (this.playback.track) {
            void this.playAndroidLocalTrack(this.playback.track);
          }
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
      if (this.androidAudio?.getPositionMs && this.playback.status === 'playing') {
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

  async playTrack(trackId: number, context?: number[]) {
    const { youtube } = await import('./youtube.svelte');
    if (youtube.active && !youtube.paused) {
      youtube.togglePlay();
    }
    youtube.active = false;
    await invoke('play_track', { trackId, context: context ?? null });
  }

  async togglePlay() {
    if (this.androidAudio?.playLocal && this.playback.track) {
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
    await invoke('next_track');
  }

  async prev() {
    await invoke('previous_track');
  }

  async seek(ms: number) {
    this.interpolatedPositionMs = ms;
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

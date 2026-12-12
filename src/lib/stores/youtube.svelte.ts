import { invoke as tauriInvoke } from '@tauri-apps/api/core';
import { invoke, isTauri } from '../services/ipc';
import { applyTheme, extractColorsFromUrl } from '../utils/color';
import { clearSystemMediaSession, syncSystemMediaSession } from '../utils/mediaSession';
import { app } from './app.svelte';

export interface YoutubeTrack {
  videoId: string;
  title: string;
  artist: string;
  album: string;
  durationText: string;
  durationMs: number;
  thumbnailUrl: string | null;
}

const API_KEY_STORAGE = 'mikify_yt_api_key';
const HISTORY_STORAGE = 'mikify_yt_history';

function loadHistory(): YoutubeTrack[] {
  try {
    const raw = localStorage.getItem(HISTORY_STORAGE);
    return raw ? (JSON.parse(raw) as YoutubeTrack[]) : [];
  } catch {
    return [];
  }
}

function loadYoutubeIframeApi(): Promise<void> {
  return new Promise((resolve, reject) => {
    if ((window as any).YT?.Player) {
      resolve();
      return;
    }
    const prev = (window as any).onYouTubeIframeAPIReady;
    (window as any).onYouTubeIframeAPIReady = () => {
      if (typeof prev === 'function') prev();
      resolve();
    };
    if (document.getElementById('yt-iframe-api')) return;
    const s = document.createElement('script');
    s.id = 'yt-iframe-api';
    s.src = 'https://www.youtube.com/iframe_api';
    s.async = true;
    s.onerror = () => reject(new Error('Failed to load YouTube IFrame Player API'));
    document.head.appendChild(s);
  });
}

class YoutubeStore {
  apiKey = $state(localStorage.getItem(API_KEY_STORAGE) ?? '');
  results = $state<YoutubeTrack[]>([]);
  history = $state<YoutubeTrack[]>(loadHistory());
  searching = $state(false);
  active = $state(false);
  paused = $state(true);
  positionMs = $state(0);
  durationMs = $state(0);
  currentTrack = $state<YoutubeTrack | null>(null);
  queue = $state<YoutubeTrack[]>([]);
  queueIndex = $state(0);

  private player: any = null;
  private tickTimer: ReturnType<typeof setInterval> | null = null;
  private containerId = 'mikify-yt-player';

  setApiKey(key: string) {
    this.apiKey = key.trim();
    localStorage.setItem(API_KEY_STORAGE, this.apiKey);
  }

  async search(query: string) {
    const q = query.trim();
    if (!q) {
      this.results = [];
      return;
    }
    this.searching = true;
    try {
      if (!isTauri()) {
        app.toast('YouTube Music search requires Mikify desktop app', 'error');
        return;
      }
      this.results = await tauriInvoke<YoutubeTrack[]>('youtube_search', {
        query: q,
        apiKey: this.apiKey || null,
      });
    } catch (e) {
      app.toast(`Search failed: ${e}`, 'error');
    } finally {
      this.searching = false;
    }
  }

  private async ensurePlayer(videoId: string) {
    await loadYoutubeIframeApi();
    const YT = (window as any).YT;
    if (!YT?.Player) throw new Error('YouTube IFrame API unavailable');

    if (this.player) {
      this.player.loadVideoById(videoId);
      this.player.playVideo?.();
      return;
    }

    await new Promise<void>((resolve) => {
      this.player = new YT.Player(this.containerId, {
        width: '240',
        height: '135',
        videoId,
        playerVars: {
          autoplay: 1,
          controls: 1,
          rel: 0,
          modestbranding: 1,
          playsinline: 1,
        },
        events: {
          onReady: (ev: any) => {
            ev.target.setVolume(Math.round(app.playback.volume * 100));
            ev.target.playVideo();
            resolve();
          },
          onStateChange: (ev: any) => {
            const st = ev.data;
            if (st === YT.PlayerState.PLAYING) {
              this.paused = false;
              const d = ev.target.getDuration?.() ?? 0;
              if (d > 0) this.durationMs = Math.round(d * 1000);
              if (this.currentTrack) {
                syncSystemMediaSession({
                  title: this.currentTrack.title,
                  artist: this.currentTrack.artist,
                  album: this.currentTrack.album || 'YouTube Music',
                  artworkUrl: this.currentTrack.thumbnailUrl,
                  isPlaying: true,
                  durationMs: this.durationMs,
                });
              }
            } else if (st === YT.PlayerState.PAUSED) {
              this.paused = true;
              if (this.currentTrack) {
                syncSystemMediaSession({
                  title: this.currentTrack.title,
                  artist: this.currentTrack.artist,
                  album: this.currentTrack.album || 'YouTube Music',
                  artworkUrl: this.currentTrack.thumbnailUrl,
                  isPlaying: false,
                  durationMs: this.durationMs,
                });
              }
            } else if (st === YT.PlayerState.ENDED) {
              this.paused = true;
              void this.next();
            }
          },
          onError: () => {
            app.toast('This YouTube track cannot be embedded; skipping…', 'error');
            void this.next();
          },
        },
      });
    });

    if (this.tickTimer) clearInterval(this.tickTimer);
    this.tickTimer = setInterval(() => {
      if (this.active && this.player && !this.paused) {
        const cur = this.player.getCurrentTime?.() ?? 0;
        const dur = this.player.getDuration?.() ?? 0;
        this.positionMs = Math.round(cur * 1000);
        if (dur > 0) this.durationMs = Math.round(dur * 1000);
      }
    }, 250);
  }

  async playTrack(track: YoutubeTrack, list?: YoutubeTrack[]) {
    if (typeof window !== 'undefined') {
      (window as any).MikifyMedia?.stopLocal?.();
    }
    if (app.playback.status === 'playing') {
      await invoke('pause_playback');
    }

    if (list && list.length > 0) {
      this.queue = list;
      const idx = list.findIndex((t) => t.videoId === track.videoId);
      this.queueIndex = idx >= 0 ? idx : 0;
    } else {
      this.queue = [track];
      this.queueIndex = 0;
    }

    this.currentTrack = track;
    this.active = true;
    this.paused = false;
    this.positionMs = 0;
    this.durationMs = track.durationMs;

    // Save to recent history
    this.history = [track, ...this.history.filter((t) => t.videoId !== track.videoId)].slice(
      0,
      30,
    );
    localStorage.setItem(HISTORY_STORAGE, JSON.stringify(this.history));

    if (app.settings.dynamicArtwork && track.thumbnailUrl) {
      void extractColorsFromUrl(track.thumbnailUrl).then(applyTheme);
    }

    // Wait a microtask so the player container mounts in App.svelte
    await new Promise((r) => setTimeout(r, 20));
    await this.ensurePlayer(track.videoId);
  }

  togglePlay() {
    if (!this.player) return;
    if (this.paused) {
      this.player.playVideo();
    } else {
      this.player.pauseVideo();
    }
  }

  async next() {
    if (this.queue.length === 0) return;
    const nextIdx = this.queueIndex + 1;
    if (nextIdx < this.queue.length) {
      await this.playTrack(this.queue[nextIdx], this.queue);
    } else {
      this.paused = true;
    }
  }

  async prev() {
    if (this.positionMs > 3000) {
      this.seek(0);
      return;
    }
    if (this.queueIndex > 0) {
      await this.playTrack(this.queue[this.queueIndex - 1], this.queue);
    }
  }

  seek(ms: number) {
    this.positionMs = ms;
    if (this.player) {
      this.player.seekTo(ms / 1000, true);
    }
  }

  setVolume(v: number) {
    if (this.player) {
      this.player.setVolume(Math.round(v * 100));
    }
  }

  stop() {
    if (this.player) {
      this.player.stopVideo();
    }
    this.active = false;
    this.paused = true;
    this.positionMs = 0;
    clearSystemMediaSession();
  }
}

export const youtube = new YoutubeStore();

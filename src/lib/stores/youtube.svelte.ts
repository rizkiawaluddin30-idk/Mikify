import { invoke as tauriInvoke } from '@tauri-apps/api/core';
import { isTauri } from '../services/ipc';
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
  private fadeTimer: ReturnType<typeof setInterval> | null = null;
  private containerId = 'mikify-yt-player';

  private get androidYt(): any {
    if (typeof window === 'undefined') return null;
    const bridge = (window as any).MikifyMedia;
    return bridge?.ytPlay ? bridge : null;
  }

  constructor() {
    if (typeof window !== 'undefined') {
      (window as any).__mikifyYtBgState = (state: string, posMs: number, durMs: number) => {
        if (!this.active) return;
        this.paused = state !== 'playing';
        if (posMs > 0) this.positionMs = posMs;
        if (durMs > 0) this.durationMs = durMs;
        if (this.currentTrack) {
          syncSystemMediaSession({
            title: this.currentTrack.title,
            artist: this.currentTrack.artist,
            album: this.currentTrack.album || 'YouTube Music',
            artworkUrl: this.currentTrack.thumbnailUrl,
            isPlaying: state === 'playing',
            durationMs: this.durationMs,
            positionMs: this.positionMs,
            isWebAudio: true,
          });
        }
      };
      (window as any).__mikifyYtBgProgress = (posMs: number, durMs: number) => {
        if (this.active && !this.paused) {
          this.positionMs = posMs;
          if (durMs > 0) this.durationMs = durMs;
        }
      };
      (window as any).__mikifyYtBgEnded = () => {
        if (!this.active) return;
        this.paused = true;
        if (app.isMixedQueueActive) {
          void app.next();
        } else {
          void this.next();
        }
      };
      (window as any).__mikifyYtBgError = (code: number) => {
        if (!this.active) return;
        const msg =
          code === 101 || code === 150 || code === 153
            ? 'This YouTube track cannot be embedded; skipping…'
            : `YouTube playback error (${code}); skipping…`;
        app.toast(msg, 'error');
        if (app.isMixedQueueActive) {
          void app.next();
        } else {
          void this.next();
        }
      };
    }
    if (typeof document !== 'undefined') {
      document.addEventListener('visibilitychange', () => {
        if (this.active && !this.paused && this.player?.playVideo) {
          setTimeout(() => {
            if (this.active && !this.paused) {
              this.player?.playVideo?.();
            }
          }, 120);
        }
      });
    }
  }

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

    const iframeConnected = Boolean(this.player?.getIframe?.()?.isConnected);
    if (this.player && iframeConnected) {
      this.player.loadVideoById(videoId);
      this.player.playVideo?.();
      return;
    }
    if (this.player) {
      try {
        this.player.destroy?.();
      } catch {
        // ignore
      }
      this.player = null;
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
            if (!this.active) return;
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
                  isWebAudio: true,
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
                  isWebAudio: true,
                });
              }
            } else if (st === YT.PlayerState.ENDED) {
              this.paused = true;
              if (app.isMixedQueueActive) {
                void app.next();
              } else {
                void this.next();
              }
            }
          },
          onError: (ev: any) => {
            if (!this.active) return;
            const code = ev?.data ?? 0;
            const msg =
              code === 101 || code === 150 || code === 153
                ? 'This YouTube track cannot be embedded; skipping…'
                : `YouTube playback error (${code}); skipping…`;
            app.toast(msg, 'error');
            if (app.isMixedQueueActive) {
              void app.next();
            } else {
              void this.next();
            }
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

  async playTrack(track: YoutubeTrack, list?: YoutubeTrack[], preserveMixedQueue = false) {
    if (!preserveMixedQueue) {
      app.clearMixedQueue();
    }
    await app.stopLocalForSourceSwitch();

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
    if (this.androidYt) {
      syncSystemMediaSession({
        title: track.title,
        artist: track.artist,
        album: track.album || 'YouTube Music',
        artworkUrl: track.thumbnailUrl,
        isPlaying: true,
        durationMs: this.durationMs,
        positionMs: 0,
        isWebAudio: true,
      });
      this.androidYt.ytPlay(track.videoId, Math.round(app.playback.volume * 100));
      return;
    }
    await this.ensurePlayer(track.videoId);
  }

  togglePlay() {
    if (this.androidYt) {
      if (this.paused) {
        this.androidYt.ytResume();
      } else {
        this.androidYt.ytPause();
      }
      return;
    }
    if (!this.player) return;
    if (this.fadeTimer) {
      clearInterval(this.fadeTimer);
      this.fadeTimer = null;
    }
    const targetVol = Math.round(app.playback.volume * 100);
    const durationMs = 220;
    const stepMs = 15;
    const steps = Math.max(1, Math.round(durationMs / stepMs));
    let step = 0;

    if (this.paused) {
      this.player.setVolume?.(0);
      this.player.playVideo();
      this.fadeTimer = setInterval(() => {
        step += 1;
        const t = Math.min(1, step / steps);
        const eased = 0.5 - 0.5 * Math.cos(Math.PI * t);
        this.player?.setVolume?.(Math.round(targetVol * eased));
        if (step >= steps && this.fadeTimer) {
          clearInterval(this.fadeTimer);
          this.fadeTimer = null;
        }
      }, stepMs);
    } else {
      this.fadeTimer = setInterval(() => {
        step += 1;
        const t = Math.min(1, step / steps);
        const eased = 0.5 - 0.5 * Math.cos(Math.PI * t);
        this.player?.setVolume?.(Math.round(targetVol * (1 - eased)));
        if (step >= steps) {
          if (this.fadeTimer) {
            clearInterval(this.fadeTimer);
            this.fadeTimer = null;
          }
          this.player?.pauseVideo?.();
          this.player?.setVolume?.(targetVol);
        }
      }, stepMs);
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
    const maxMs = this.durationMs > 0 ? this.durationMs : ms;
    const clamped = Math.max(0, Math.min(ms, maxMs));
    const prevMs = this.positionMs;
    this.positionMs = clamped;
    if (this.androidYt) {
      this.androidYt.ytSeek(Math.round(clamped));
      return;
    }
    if (this.player) {
      if (Math.abs(clamped - prevMs) > 15000 && this.currentTrack && !this.paused && this.player.loadVideoById) {
        this.player.loadVideoById({
          videoId: this.currentTrack.videoId,
          startSeconds: Math.floor(clamped / 1000),
        });
      } else {
        this.player.seekTo(clamped / 1000, true);
      }
    }
  }

  stopForSourceSwitch() {
    if (this.androidYt) {
      this.androidYt.ytStop();
    }
    if (this.player) {
      this.player.stopVideo?.();
    }
    this.active = false;
    this.paused = true;
    if (typeof navigator !== 'undefined' && 'mediaSession' in navigator) {
      try {
        navigator.mediaSession.metadata = null;
        navigator.mediaSession.playbackState = 'none';
      } catch {
        // ignore
      }
    }
  }

  setVolume(v: number) {
    if (this.androidYt) {
      this.androidYt.ytSetVolume(Math.round(v * 100));
      return;
    }
    if (this.player) {
      this.player.setVolume(Math.round(v * 100));
    }
  }

  stop() {
    if (this.androidYt) {
      this.androidYt.ytStop();
    }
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

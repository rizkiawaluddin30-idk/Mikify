import { invoke as tauriInvoke } from '@tauri-apps/api/core';
import { isTauri } from '../services/ipc';

export interface MediaSessionPayload {
  title: string;
  artist: string;
  album: string;
  artworkUrl?: string | null;
  isPlaying: boolean;
  durationMs?: number;
  positionMs?: number;
  isWebAudio?: boolean;
}

export interface MediaActionHandlers {
  onPlay: () => void;
  onPause: () => void;
  onToggle: () => void;
  onNext: () => void;
  onPrev: () => void;
  onSeek?: (positionMs: number) => void;
}

export function syncSystemMediaSession(opts: MediaSessionPayload): void {
  const androidBridge = (window as any).MikifyMedia;
  if ((!isTauri() || Boolean(androidBridge)) && typeof navigator !== 'undefined' && 'mediaSession' in navigator) {
    try {
      const artwork = opts.artworkUrl
        ? [{ src: opts.artworkUrl, sizes: '512x512', type: 'image/jpeg' }]
        : [];
      navigator.mediaSession.metadata = new MediaMetadata({
        title: opts.title,
        artist: opts.artist,
        album: opts.album,
        artwork,
      });
      navigator.mediaSession.playbackState = opts.isPlaying ? 'playing' : 'paused';
    } catch {
      // ignore webview mediaSession errors
    }
  }

  if (androidBridge?.updateMetadata) {
    try {
      androidBridge.updateMetadata(
        opts.title,
        opts.artist,
        opts.album,
        opts.artworkUrl ?? '',
        opts.isPlaying,
        Math.round(opts.durationMs ?? 0),
        Boolean(opts.isWebAudio),
        Math.round(opts.positionMs ?? -1),
      );
    } catch {
      // ignore bridge errors
    }
  }

  if (isTauri()) {
    void tauriInvoke('update_media_session', {
      title: opts.title,
      artist: opts.artist,
      album: opts.album,
      coverUrl: opts.artworkUrl ?? null,
      isPlaying: opts.isPlaying,
      durationMs: opts.durationMs ? Math.round(opts.durationMs) : null,
    }).catch(() => {});
  }
}

export function clearSystemMediaSession(): void {
  if (typeof navigator !== 'undefined' && 'mediaSession' in navigator) {
    try {
      navigator.mediaSession.metadata = null;
      navigator.mediaSession.playbackState = 'none';
    } catch {
      // ignore
    }
  }

  const androidBridge = (window as any).MikifyMedia;
  if (androidBridge?.clear) {
    try {
      androidBridge.clear();
    } catch {
      // ignore
    }
  }

  if (isTauri()) {
    void tauriInvoke('update_media_session', {
      title: null,
      artist: null,
      album: null,
      coverUrl: null,
      isPlaying: false,
      durationMs: null,
    }).catch(() => {});
  }
}

export function registerMediaSessionHandlers(handlers: MediaActionHandlers): void {
  (window as any).__mikifyMediaAction = (action: string) => {
    if (action.startsWith('seek:')) {
      const ms = Number(action.slice(5));
      if (!Number.isNaN(ms) && ms >= 0) {
        handlers.onSeek?.(ms);
      }
      return;
    }
    switch (action) {
      case 'play':
        handlers.onPlay();
        break;
      case 'pause':
        handlers.onPause();
        break;
      case 'toggle':
        handlers.onToggle();
        break;
      case 'next':
        handlers.onNext();
        break;
      case 'prev':
        handlers.onPrev();
        break;
    }
  };

  if (typeof navigator !== 'undefined' && 'mediaSession' in navigator) {
    try {
      navigator.mediaSession.setActionHandler('play', handlers.onPlay);
      navigator.mediaSession.setActionHandler('pause', handlers.onPause);
      navigator.mediaSession.setActionHandler('nexttrack', handlers.onNext);
      navigator.mediaSession.setActionHandler('previoustrack', handlers.onPrev);
    } catch {
      // ignore unsupported action handlers
    }
  }
}

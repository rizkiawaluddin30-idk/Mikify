import { invoke as tauriInvoke, convertFileSrc } from '@tauri-apps/api/core';
import { listen as tauriListen, type UnlistenFn } from '@tauri-apps/api/event';
import type { Commands, Events } from '../types/ipc';
import { devInvoke, devListen } from './dev-preview';

export function isTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export async function invoke<K extends keyof Commands>(
  cmd: K,
  args?: Commands[K][0],
): Promise<Commands[K][1]> {
  if (!isTauri()) {
    return devInvoke(cmd, args);
  }
  return tauriInvoke<Commands[K][1]>(cmd, (args ?? {}) as Record<string, unknown>);
}

export async function listen<K extends keyof Events>(
  event: K,
  handler: (payload: Events[K]) => void,
): Promise<UnlistenFn> {
  if (!isTauri()) {
    return devListen(event, handler);
  }
  return tauriListen<Events[K]>(event, (e) => handler(e.payload));
}

export function artworkUrl(path: string | null | undefined): string | null {
  if (!path) return null;
  if (path.startsWith('http://') || path.startsWith('https://')) return path;
  if (!isTauri()) return path;
  return convertFileSrc(path);
}

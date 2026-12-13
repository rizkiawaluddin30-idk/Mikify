export type AppThemeId = 'liquid-glass' | 'classic-black' | 'retro' | 'spotify';

export interface AppTheme {
  id: AppThemeId;
  name: string;
  description: string;
  previewBg: string;
  previewSurface: string;
  previewAccent: string;
}

export const APP_THEMES: AppTheme[] = [
  {
    id: 'liquid-glass',
    name: 'Black Liquid Glass',
    description: 'Deep black with translucent frosted glass and dynamic album glow.',
    previewBg: '#05060a',
    previewSurface: '#141624',
    previewAccent: '#6366f1',
  },
  {
    id: 'classic-black',
    name: 'Classic Black',
    description: 'Pure black with solid Material You tonal surfaces and crisp borders.',
    previewBg: '#000000',
    previewSurface: '#141416',
    previewAccent: '#a8c7fa',
  },
  {
    id: 'retro',
    name: 'Retro',
    description: '8-bit pixel typography, warm brown surfaces, and rainbow highlights.',
    previewBg: '#1c120b',
    previewSurface: '#2c1d12',
    previewAccent: '#e07a5f',
  },
  {
    id: 'spotify',
    name: 'Spotify',
    description: 'Bold #1DB954 green accents on #191414 black and #535353 surfaces.',
    previewBg: '#191414',
    previewSurface: '#282828',
    previewAccent: '#1DB954',
  },
];

const STORAGE_KEY = 'mikify_theme_v2';

export function getSavedThemeId(): AppThemeId {
  try {
    const val = localStorage.getItem(STORAGE_KEY);
    if (val === 'liquid-glass' || val === 'classic-black' || val === 'retro' || val === 'spotify') {
      return val;
    }
  } catch {
    // ignore
  }
  return 'liquid-glass';
}

export function applyAppTheme(id: AppThemeId): void {
  try {
    localStorage.setItem(STORAGE_KEY, id);
  } catch {
    // ignore
  }
  if (typeof document === 'undefined') return;
  const root = document.documentElement;
  root.setAttribute('data-theme', id);
  if (id !== 'liquid-glass') {
    root.style.removeProperty('--color-bg-base');
    root.style.removeProperty('--accent');
    root.style.removeProperty('--bg-tint-1');
    root.style.removeProperty('--bg-tint-2');
  }
}

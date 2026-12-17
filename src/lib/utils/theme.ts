export type AppThemeId = 'liquid-glass' | 'classic-black' | 'retro' | 'spotify';
export type RetroStyle = 'walkman' | 'ipod';

export interface RetroStyleOption {
  id: RetroStyle;
  name: string;
  description: string;
  accent: string;
}

export const RETRO_STYLES: RetroStyleOption[] = [
  {
    id: 'walkman',
    name: 'Walkman (Landscape)',
    description: 'Black · Silver · Gold cassette deck with forced horizontal hold.',
    accent: '#d4af37',
  },
  {
    id: 'ipod',
    name: 'iPod Classic (Portrait)',
    description: 'Anodized silver body, white Click Wheel & gray legends.',
    accent: '#9ca3af',
  },
];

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
    description: 'Walkman Cassette & iPod Classic physical hardware player skins.',
    previewBg: '#1c120b',
    previewSurface: '#2c1d12',
    previewAccent: '#d4af37',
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
const RETRO_STYLE_KEY = 'mikify_retro_style_v1';

export function getSavedRetroStyle(): RetroStyle {
  try {
    const val = localStorage.getItem(RETRO_STYLE_KEY);
    if (val === 'walkman' || val === 'ipod') {
      return val;
    }
  } catch {
    // ignore
  }
  return 'walkman';
}

export function applyRetroStyle(style: RetroStyle): void {
  try {
    localStorage.setItem(RETRO_STYLE_KEY, style);
  } catch {
    // ignore
  }
  if (typeof document === 'undefined') return;
  document.documentElement.setAttribute('data-retro-style', style);
}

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

export interface MobileTheme {
  id: string;
  name: string;
  bgBase: string;
  accent: string;
  tint1: string;
  tint2: string;
}

export const MOBILE_THEMES: MobileTheme[] = [
  {
    id: 'midnight',
    name: 'Midnight Glass',
    bgBase: '#05060a',
    accent: '#6366f1',
    tint1: 'rgba(99, 102, 241, 0.22)',
    tint2: 'rgba(20, 28, 54, 0.55)',
  },
  {
    id: 'amoled',
    name: 'AMOLED Black',
    bgBase: '#000000',
    accent: '#818cf8',
    tint1: 'rgba(129, 140, 248, 0.14)',
    tint2: 'rgba(15, 18, 32, 0.45)',
  },
  {
    id: 'ocean',
    name: 'Deep Ocean',
    bgBase: '#030b14',
    accent: '#06b6d4',
    tint1: 'rgba(6, 182, 212, 0.22)',
    tint2: 'rgba(12, 42, 64, 0.55)',
  },
  {
    id: 'crimson',
    name: 'Crimson Velvet',
    bgBase: '#0d0407',
    accent: '#f43f5e',
    tint1: 'rgba(244, 63, 94, 0.22)',
    tint2: 'rgba(56, 16, 28, 0.55)',
  },
  {
    id: 'emerald',
    name: 'Emerald Forest',
    bgBase: '#030d09',
    accent: '#10b981',
    tint1: 'rgba(16, 185, 129, 0.22)',
    tint2: 'rgba(12, 48, 34, 0.55)',
  },
  {
    id: 'aurora',
    name: 'Violet Aurora',
    bgBase: '#090512',
    accent: '#a855f7',
    tint1: 'rgba(168, 85, 247, 0.22)',
    tint2: 'rgba(42, 18, 68, 0.55)',
  },
];

const STORAGE_KEY = 'mikify_mobile_theme';

export function getSavedMobileThemeId(): string {
  try {
    return localStorage.getItem(STORAGE_KEY) || 'midnight';
  } catch {
    return 'midnight';
  }
}

export function applyMobileTheme(id: string): void {
  const theme = MOBILE_THEMES.find((t) => t.id === id) ?? MOBILE_THEMES[0];
  try {
    localStorage.setItem(STORAGE_KEY, theme.id);
  } catch {
    // ignore storage errors
  }
  const root = document.documentElement;
  root.style.setProperty('--color-bg-base', theme.bgBase);
  root.style.setProperty('--accent', theme.accent);
  root.style.setProperty('--bg-tint-1', theme.tint1);
  root.style.setProperty('--bg-tint-2', theme.tint2);
}

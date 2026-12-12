export interface ExtractedTheme {
  accent: string;
  tint1: string;
  tint2: string;
}

const DEFAULT_THEME: ExtractedTheme = {
  accent: '#6366f1',
  tint1: 'rgba(99, 102, 241, 0.16)',
  tint2: 'rgba(15, 23, 42, 0.45)',
};

export async function extractColorsFromUrl(url: string | null): Promise<ExtractedTheme> {
  if (!url) return DEFAULT_THEME;

  return new Promise((resolve) => {
    const img = new Image();
    img.crossOrigin = 'anonymous';
    img.onload = () => {
      try {
        const size = 32;
        const canvas = document.createElement('canvas');
        canvas.width = size;
        canvas.height = size;
        const ctx = canvas.getContext('2d');
        if (!ctx) {
          resolve(DEFAULT_THEME);
          return;
        }
        ctx.drawImage(img, 0, 0, size, size);
        const data = ctx.getImageData(0, 0, size, size).data;

        let rSum = 0;
        let gSum = 0;
        let bSum = 0;
        let count = 0;

        for (let i = 0; i < data.length; i += 4) {
          const r = data[i];
          const g = data[i + 1];
          const b = data[i + 2];
          const max = Math.max(r, g, b);
          const min = Math.min(r, g, b);
          // Skip near-black and near-white pixels for richer accent
          if (max > 35 && min < 220) {
            rSum += r;
            gSum += g;
            bSum += b;
            count++;
          }
        }

        if (count === 0) {
          resolve(DEFAULT_THEME);
          return;
        }

        // Clamp luminance so accent stays legible on dark surfaces
        let r = Math.round(rSum / count);
        let g = Math.round(gSum / count);
        let b = Math.round(bSum / count);
        const lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        if (lum < 95) {
          const boost = 95 / Math.max(lum, 1);
          r = Math.min(240, Math.round(r * boost));
          g = Math.min(240, Math.round(g * boost));
          b = Math.min(240, Math.round(b * boost));
        }

        resolve({
          accent: `rgb(${r}, ${g}, ${b})`,
          tint1: `rgba(${r}, ${g}, ${b}, 0.22)`,
          tint2: `rgba(${Math.round(r * 0.35)}, ${Math.round(g * 0.35)}, ${Math.round(b * 0.35)}, 0.48)`,
        });
      } catch {
        resolve(DEFAULT_THEME);
      }
    };
    img.onerror = () => resolve(DEFAULT_THEME);
    img.src = url;
  });
}

export function applyTheme(theme: ExtractedTheme): void {
  const root = document.documentElement;
  root.style.setProperty('--accent', theme.accent);
  root.style.setProperty('--bg-tint-1', theme.tint1);
  root.style.setProperty('--bg-tint-2', theme.tint2);
}

export function resetTheme(): void {
  applyTheme(DEFAULT_THEME);
}

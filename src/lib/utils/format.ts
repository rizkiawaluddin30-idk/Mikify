export function formatDuration(ms: number | null | undefined): string {
  if (!ms || ms <= 0) return '0:00';
  const totalSec = Math.floor(ms / 1000);
  const h = Math.floor(totalSec / 3600);
  const m = Math.floor((totalSec % 3600) / 60);
  const s = totalSec % 60;
  if (h > 0) {
    return `${h}:${m.toString().padStart(2, '0')}:${s.toString().padStart(2, '0')}`;
  }
  return `${m}:${s.toString().padStart(2, '0')}`;
}

export function formatSampleRate(hz: number | null | undefined): string {
  if (!hz) return '—';
  const khz = hz / 1000;
  return Number.isInteger(khz) ? `${khz} kHz` : `${khz.toFixed(1)} kHz`;
}

export function formatFormatBadge(
  codec: string | null | undefined,
  sampleRate: number | null | undefined,
  bitDepth: number | null | undefined,
): string {
  const parts: string[] = [];
  if (codec) parts.push(codec);
  if (bitDepth) parts.push(`${bitDepth}-bit`);
  if (sampleRate) parts.push(formatSampleRate(sampleRate));
  return parts.join(' · ') || 'Audio';
}

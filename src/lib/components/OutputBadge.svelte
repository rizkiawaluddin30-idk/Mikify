<script lang="ts">
  import type { BitPerfectState } from '../types/ipc';

  let {
    state,
    onclick,
  }: {
    state: BitPerfectState;
    onclick?: () => void;
  } = $props();

  let badge = $derived.by(() => {
    switch (state) {
      case 'bitPerfectVerified':
        return { label: 'Bit-perfect', cls: 'bg-emerald-500/15 text-emerald-300 border-emerald-500/30' };
      case 'exclusiveUnverified':
        return { label: 'Exclusive · verifying', cls: 'bg-sky-500/15 text-sky-300 border-sky-500/30' };
      case 'shared':
        return { label: 'Shared', cls: 'bg-white/8 text-text-secondary border-white/10' };
      case 'dspActive':
        return { label: 'DSP', cls: 'bg-amber-500/15 text-amber-300 border-amber-500/30' };
      case 'resampling':
        return { label: 'Resampling', cls: 'bg-amber-500/15 text-amber-300 border-amber-500/30' };
      case 'unsupportedFormat':
        return { label: 'Unsupported', cls: 'bg-rose-500/15 text-rose-300 border-rose-500/30' };
      case 'deviceError':
        return { label: 'Device error', cls: 'bg-rose-500/15 text-rose-300 border-rose-500/30' };
      default:
        return { label: 'Idle', cls: 'bg-white/5 text-text-muted border-white/8' };
    }
  });
</script>

<button
  type="button"
  {onclick}
  title="Open Audio Pipeline Inspector"
  class="px-2.5 py-1 rounded-full text-[11px] font-medium border transition-colors duration-150 hover:brightness-110 cursor-pointer {badge.cls}"
>
  {badge.label}
</button>

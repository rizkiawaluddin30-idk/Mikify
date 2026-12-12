<script lang="ts">
  import { fly } from 'svelte/transition';
  import { app } from '../stores/app.svelte';
</script>

<div class="fixed bottom-24 right-4 z-50 flex flex-col gap-2 pointer-events-none">
  {#each app.toasts as t (t.id)}
    <div
      transition:fly={{ y: 12, duration: 180 }}
      class="pointer-events-auto px-3.5 py-2 rounded-xl text-xs font-medium shadow-xl border backdrop-blur-md {t.kind ===
      'error'
        ? 'bg-rose-950/90 border-rose-500/40 text-rose-200'
        : t.kind === 'success'
          ? 'bg-emerald-950/90 border-emerald-500/40 text-emerald-200'
          : 'bg-bg-elevated/95 border-border-strong text-text-primary'}"
    >
      {t.message}
    </div>
  {/each}
</div>

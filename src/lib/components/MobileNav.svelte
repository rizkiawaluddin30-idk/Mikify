<script lang="ts">
  import { CirclePlay, Disc3, Home, ListMusic, Mic2, Music2 } from '@lucide/svelte';
  import { app, type Route } from '../stores/app.svelte';

  const items: { label: string; route: Route; icon: typeof Home }[] = [
    { label: 'Home', route: { name: 'home' }, icon: Home },
    { label: 'YouTube', route: { name: 'youtube' }, icon: CirclePlay },
    { label: 'Albums', route: { name: 'albums' }, icon: Disc3 },
    { label: 'Artists', route: { name: 'artists' }, icon: Mic2 },
    { label: 'Tracks', route: { name: 'tracks' }, icon: Music2 },
    { label: 'Playlists', route: { name: 'playlists' }, icon: ListMusic },
  ];
</script>

<nav class="grid grid-cols-6 gap-0.5 md:hidden liquid-glass rounded-2xl py-1.5 px-1">
  {#each items as item}
    {@const active = app.route.name === item.route.name}
    {@const Icon = item.icon}
    <button
      type="button"
      onclick={() => app.switchTab(item.route)}
      class="min-h-[44px] flex flex-col items-center justify-center gap-0.5 px-1 py-1 rounded-xl text-[10px] leading-tight transition-colors cursor-pointer {active
        ? 'text-[var(--accent)] font-medium bg-white/8'
        : 'text-text-secondary'}"
    >
      <Icon class="w-4 h-4 shrink-0" strokeWidth={1.8} />
      <span class="truncate max-w-full">{item.label}</span>
    </button>
  {/each}
</nav>

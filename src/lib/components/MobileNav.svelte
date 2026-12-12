<script lang="ts">
  import { CirclePlay, Disc3, Heart, Home, ListMusic, Mic2, Music2 } from '@lucide/svelte';
  import { app, type Route } from '../stores/app.svelte';

  const items: { label: string; route: Route; icon: typeof Home }[] = [
    { label: 'Home', route: { name: 'home' }, icon: Home },
    { label: 'Albums', route: { name: 'albums' }, icon: Disc3 },
    { label: 'Artists', route: { name: 'artists' }, icon: Mic2 },
    { label: 'Tracks', route: { name: 'tracks' }, icon: Music2 },
    { label: 'Playlists', route: { name: 'playlists' }, icon: ListMusic },
    { label: 'Favorites', route: { name: 'favorites' }, icon: Heart },
    { label: 'YouTube', route: { name: 'youtube' }, icon: CirclePlay },
  ];
</script>

<nav class="flex md:hidden items-center gap-1 overflow-x-auto no-scrollbar liquid-glass rounded-2xl py-2 px-2">
  {#each items as item}
    {@const active = app.route.name === item.route.name}
    {@const Icon = item.icon}
    <button
      type="button"
      onclick={() => app.navigate(item.route)}
      class="shrink-0 min-w-[60px] flex flex-col items-center gap-1 px-2.5 py-1.5 rounded-xl text-[11px] transition-colors {active
        ? 'text-[var(--accent)] font-medium bg-white/8'
        : 'text-text-secondary'}"
    >
      <Icon class="w-5 h-5" strokeWidth={1.8} />
      <span>{item.label}</span>
    </button>
  {/each}
</nav>

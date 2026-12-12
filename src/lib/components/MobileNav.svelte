<script lang="ts">
  import { CirclePlay, Home, ListMusic, Music2, Settings } from '@lucide/svelte';
  import { app, type Route } from '../stores/app.svelte';

  const items: { label: string; route: Route; icon: typeof Home }[] = [
    { label: 'Home', route: { name: 'home' }, icon: Home },
    { label: 'Tracks', route: { name: 'tracks' }, icon: Music2 },
    { label: 'Playlists', route: { name: 'playlists' }, icon: ListMusic },
    { label: 'YouTube', route: { name: 'youtube' }, icon: CirclePlay },
    { label: 'Settings', route: { name: 'settings' }, icon: Settings },
  ];
</script>

<nav class="flex md:hidden items-center justify-around liquid-glass rounded-2xl py-1.5 px-2">
  {#each items as item}
    {@const active = app.route.name === item.route.name}
    {@const Icon = item.icon}
    <button
      type="button"
      onclick={() => app.navigate(item.route)}
      class="flex flex-col items-center gap-0.5 px-3 py-1 rounded-xl text-[10px] transition-colors {active
        ? 'text-[var(--accent)] font-medium'
        : 'text-text-secondary'}"
    >
      <Icon class="w-4 h-4" strokeWidth={1.8} />
      <span>{item.label}</span>
    </button>
  {/each}
</nav>

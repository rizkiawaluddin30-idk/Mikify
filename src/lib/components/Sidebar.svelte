<script lang="ts">
  import {
    CirclePlay,
    Disc3,
    Heart,
    Home,
    ListMusic,
    Music2,
    Radio,
    Settings,
    Users,
  } from '@lucide/svelte';
  import { app, type Route } from '../stores/app.svelte';

  const navItems: { label: string; route: Route; icon: typeof Home }[] = [
    { label: 'Home', route: { name: 'home' }, icon: Home },
    { label: 'Albums', route: { name: 'albums' }, icon: Disc3 },
    { label: 'Artists', route: { name: 'artists' }, icon: Users },
    { label: 'Tracks', route: { name: 'tracks' }, icon: Music2 },
    { label: 'Playlists', route: { name: 'playlists' }, icon: ListMusic },
    { label: 'Favorites', route: { name: 'favorites' }, icon: Heart },
    { label: 'YouTube Music', route: { name: 'youtube' }, icon: CirclePlay },
    { label: 'Now Playing', route: { name: 'nowPlaying' }, icon: Radio },
  ];

  function isActive(r: Route): boolean {
    return app.route.name === r.name;
  }
</script>

<aside
  class="hidden md:flex w-56 shrink-0 h-full liquid-glass rounded-2xl flex-col justify-between p-3"
>
  <div class="space-y-2">
    <div class="px-3 py-1.5 text-[11px] font-semibold uppercase tracking-wider text-text-muted">
      Library
    </div>

    <nav class="space-y-1">
      {#each navItems as item}
        {@const active = isActive(item.route)}
        {@const Icon = item.icon}
        <button
          type="button"
          onclick={() => app.navigate(item.route)}
          class="w-full flex items-center gap-3 px-3 py-2 rounded-xl text-sm transition-colors duration-150 cursor-pointer {active
            ? 'bg-white/10 text-white font-medium'
            : 'text-text-secondary hover:text-white hover:bg-white/5'}"
        >
          <Icon class="w-4 h-4 {active ? 'text-[var(--accent)]' : ''}" strokeWidth={1.8} />
          <span>{item.label}</span>
        </button>
      {/each}
    </nav>
  </div>

  <div class="space-y-2">
    {#if app.scanProgress}
      <div class="px-3 py-2 rounded-xl bg-bg-elevated text-xs space-y-1">
        <div class="flex justify-between text-text-secondary">
          <span>Scanning…</span>
          <span>{app.scanProgress.processed}/{app.scanProgress.total}</span>
        </div>
        <div class="h-1 rounded-full bg-white/10 overflow-hidden">
          <div
            class="h-full bg-[var(--accent)] transition-all duration-150"
            style="width: {app.scanProgress.total > 0
              ? Math.round((app.scanProgress.processed / app.scanProgress.total) * 100)
              : 0}%"
          ></div>
        </div>
      </div>
    {/if}

    <button
      type="button"
      onclick={() => app.navigate({ name: 'settings' })}
      class="w-full flex items-center gap-3 px-3 py-2 rounded-xl text-sm transition-colors duration-150 cursor-pointer {app
        .route.name === 'settings'
        ? 'bg-white/10 text-white font-medium'
        : 'text-text-secondary hover:text-white hover:bg-white/5'}"
    >
      <Settings
        class="w-4 h-4 {app.route.name === 'settings' ? 'text-[var(--accent)]' : ''}"
        strokeWidth={1.8}
      />
      <span>Settings</span>
    </button>
  </div>
</aside>

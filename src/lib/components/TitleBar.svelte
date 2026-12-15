<script lang="ts">
  import { Copy, Home, Minus, Search, Settings, Square, X } from '@lucide/svelte';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { onMount } from 'svelte';
  import logoUrl from '../../assets/mikify-logo.png';
  import { isTauri } from '../services/ipc';
  import { app } from '../stores/app.svelte';

  let maximized = $state(false);

  onMount(async () => {
    if (!isTauri()) return;
    const win = getCurrentWindow();
    maximized = await win.isMaximized();
    await win.onResized(async () => {
      maximized = await win.isMaximized();
    });
  });

  async function minimize() {
    if (!isTauri()) return;
    await getCurrentWindow().minimize();
  }

  async function toggleMaximize() {
    if (!isTauri()) return;
    await getCurrentWindow().toggleMaximize();
  }

  async function closeWin() {
    if (!isTauri()) return;
    await getCurrentWindow().close();
  }
</script>

<header
  data-tauri-drag-region
  class="h-14 md:h-12 shrink-0 px-2.5 sm:px-3 flex items-center justify-between gap-2 sm:gap-3 select-none z-30"
>
  <!-- Left: Brand + Home -->
  <div class="flex items-center gap-2 shrink-0">
    <div class="flex items-center gap-2 px-1 py-1 rounded-xl">
      <img src={logoUrl} alt="Mikify" class="w-6 h-6 shrink-0 object-cover rounded-lg" />
      <span class="hidden min-[380px]:inline font-semibold tracking-tight text-sm text-white">Mikify</span>
      {#if app.isPreview}
        <span class="text-[10px] px-1.5 py-0.5 rounded-full bg-amber-500/15 text-amber-300 border border-amber-500/30">
          Preview
        </span>
      {/if}
    </div>

    <button
      type="button"
      onclick={() => app.navigate({ name: 'home' })}
      class="hidden md:flex w-8 h-8 rounded-full liquid-pill items-center justify-center text-text-secondary hover:text-white hover:bg-white/12 transition-colors cursor-pointer"
      title="Home"
    >
      <Home class="w-4 h-4" />
    </button>
  </div>

  <!-- Center: Spotify-style Search Pill -->
  <div data-tauri-drag-region class="flex-1 min-w-0 max-w-md flex justify-center">
    <button
      type="button"
      onclick={() => (app.searchOpen = true)}
      class="w-full min-w-0 overflow-hidden flex items-center justify-between px-3 sm:px-4 py-2 sm:py-2.5 rounded-full liquid-pill hover:bg-white/10 text-xs sm:text-sm text-text-secondary hover:text-white transition-all cursor-pointer"
    >
      <span class="flex items-center gap-2 min-w-0 w-full">
        <Search class="w-4 h-4 text-text-muted shrink-0" />
        <span class="truncate">What do you want to play?</span>
      </span>
    </button>
  </div>

  <!-- Right: Settings + Window Controls -->
  <div class="flex items-center gap-1 shrink-0">
    <button
      type="button"
      onclick={() => app.navigate({ name: 'settings' })}
      class="w-9 h-9 md:w-8 md:h-8 rounded-full flex items-center justify-center transition-colors cursor-pointer {app
        .route.name === 'settings'
        ? 'bg-white/14 text-white'
        : 'text-text-secondary hover:text-white hover:bg-white/8'}"
      title="Settings"
    >
      <Settings class="w-4 h-4" />
    </button>

    <div class="hidden md:flex items-center gap-1">
      <div class="w-px h-4 bg-white/10 mx-1"></div>

      <button
        type="button"
        onclick={minimize}
        class="w-9 h-8 rounded-lg flex items-center justify-center text-text-secondary hover:text-white hover:bg-white/10 transition-colors cursor-pointer"
        title="Minimize"
      >
        <Minus class="w-3.5 h-3.5" />
      </button>
      <button
        type="button"
        onclick={toggleMaximize}
        class="w-9 h-8 rounded-lg flex items-center justify-center text-text-secondary hover:text-white hover:bg-white/10 transition-colors cursor-pointer"
        title={maximized ? 'Restore' : 'Maximize'}
      >
        {#if maximized}
          <Copy class="w-3 h-3" />
        {:else}
          <Square class="w-3 h-3" />
        {/if}
      </button>
      <button
        type="button"
        onclick={closeWin}
        class="w-9 h-8 rounded-lg flex items-center justify-center text-text-secondary hover:text-white hover:bg-rose-500/80 transition-colors cursor-pointer"
        title="Close"
      >
        <X class="w-4 h-4" />
      </button>
    </div>
  </div>
</header>

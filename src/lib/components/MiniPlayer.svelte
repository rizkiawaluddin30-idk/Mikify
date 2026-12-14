<script lang="ts">
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { Maximize2, Pause, Play, SkipBack, SkipForward } from '@lucide/svelte';
  import { isTauri } from '../services/ipc';
  import { app } from '../stores/app.svelte';
  import { youtube } from '../stores/youtube.svelte';
  import Artwork from './Artwork.svelte';

  let isYt = $derived(youtube.active && !!youtube.currentTrack);
  let track = $derived(app.playback.track);
  let ytTrack = $derived(youtube.currentTrack);
  let displayArt = $derived(isYt ? ytTrack?.thumbnailUrl : (track?.artworkThumbPath ?? track?.artworkPath));
  let displayTitle = $derived(isYt ? ytTrack?.title : track?.title);
  let displayArtist = $derived(isYt ? ytTrack?.artist : track?.artistName);
  let isPlaying = $derived(isYt ? !youtube.paused : app.playback.status === 'playing');

  function startDrag(e: MouseEvent) {
    if (e.button !== 0) return;
    if ((e.target as HTMLElement | null)?.closest('button')) return;
    if (isTauri()) {
      void getCurrentWindow().startDragging();
    }
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  data-tauri-drag-region
  onmousedown={startDrag}
  class="h-full w-full bg-bg-base flex items-center justify-between px-4 gap-3 select-none cursor-grab active:cursor-grabbing"
>
  {#if isYt || track}
    <Artwork
      path={displayArt}
      alt={displayTitle ?? ''}
      sizeClass="w-14 h-14"
      roundedClass="rounded-xl"
    />
    <div data-tauri-drag-region class="min-w-0 flex-1">
      <div class="truncate text-sm font-medium text-text-primary">{displayTitle}</div>
      <div class="truncate text-xs text-text-secondary">{displayArtist}</div>
    </div>
  {:else}
    <div data-tauri-drag-region class="flex-1 text-xs text-text-muted">Mikify Mini Player</div>
  {/if}

  <div class="flex items-center gap-1.5">
    <button type="button" onclick={() => app.prev()} class="p-1.5 text-text-secondary hover:text-white cursor-pointer">
      <SkipBack class="w-4 h-4 fill-current" />
    </button>
    <button
      type="button"
      onclick={() => (isYt ? youtube.togglePlay() : app.togglePlay())}
      class="w-8 h-8 rounded-full bg-white text-black flex items-center justify-center cursor-pointer"
    >
      {#if isPlaying}
        <Pause class="w-4 h-4 fill-current" />
      {:else}
        <Play class="w-4 h-4 fill-current ml-0.5" />
      {/if}
    </button>
    <button type="button" onclick={() => app.next()} class="p-1.5 text-text-secondary hover:text-white cursor-pointer">
      <SkipForward class="w-4 h-4 fill-current" />
    </button>
    <button
      type="button"
      onclick={() => app.toggleMiniPlayer()}
      class="p-1.5 text-text-muted hover:text-white cursor-pointer"
      title="Restore window"
    >
      <Maximize2 class="w-4 h-4" />
    </button>
  </div>
</div>

<script lang="ts">
  import { Heart, ListPlus, Play, Plus } from '@lucide/svelte';
  import { app } from '../stores/app.svelte';
  import type { Track } from '../types/ipc';
  import { formatDuration, formatFormatBadge } from '../utils/format';
  import Artwork from './Artwork.svelte';

  let {
    tracks,
    showAlbum = true,
    onPlay,
  }: {
    tracks: Track[];
    showAlbum?: boolean;
    onPlay?: (track: Track, index: number) => void;
  } = $props();

  const ROW_HEIGHT = 48;
  const OVERSCAN = 8;

  let container: HTMLDivElement | undefined = $state();
  let scrollTop = $state(0);
  let viewportHeight = $state(600);

  let totalHeight = $derived(tracks.length * ROW_HEIGHT);
  let startIndex = $derived(Math.max(0, Math.floor(scrollTop / ROW_HEIGHT) - OVERSCAN));
  let endIndex = $derived(
    Math.min(tracks.length, Math.ceil((scrollTop + viewportHeight) / ROW_HEIGHT) + OVERSCAN),
  );
  let visibleTracks = $derived(tracks.slice(startIndex, endIndex));
  let offsetY = $derived(startIndex * ROW_HEIGHT);

  function handleScroll() {
    if (!container) return;
    scrollTop = container.scrollTop;
    viewportHeight = container.clientHeight;
  }

  function playRow(t: Track, idx: number) {
    if (onPlay) {
      onPlay(t, idx);
    } else {
      const ctx = tracks.map((x) => x.id);
      void app.playTrack(t.id, ctx);
    }
  }
</script>

<div
  bind:this={container}
  onscroll={handleScroll}
  class="flex-1 overflow-y-auto relative pr-1"
>
  <div style="height: {totalHeight}px; position: relative;">
    <div style="transform: translateY({offsetY}px);">
      {#each visibleTracks as track, i (`${track.id}-${startIndex + i}`)}
        {@const actualIndex = startIndex + i}
        {@const isCurrent = app.playback.track?.id === track.id}
        <div
          ondblclick={() => playRow(track, actualIndex)}
          role="row"
          tabindex="0"
          onkeydown={(e) => {
            if (e.key === 'Enter') playRow(track, actualIndex);
          }}
          class="group flex items-center gap-3 px-3 rounded-xl transition-colors duration-100 hover:bg-bg-elevated/80 {isCurrent
            ? 'bg-white/6 text-[var(--accent)]'
            : 'text-text-primary'}"
          style="height: {ROW_HEIGHT}px;"
        >
          <button
            type="button"
            onclick={() => playRow(track, actualIndex)}
            class="hidden sm:flex w-7 h-7 items-center justify-center rounded-lg text-xs text-text-muted group-hover:text-white cursor-pointer shrink-0"
            title="Play"
          >
            <span class="group-hover:hidden">{track.trackNumber ?? actualIndex + 1}</span>
            <Play class="w-3.5 h-3.5 hidden group-hover:block fill-current" />
          </button>

          <Artwork
            path={track.artworkThumbPath ?? track.artworkPath}
            alt={track.title}
            sizeClass="w-9 h-9"
            roundedClass="rounded-lg"
          />

          <button
            type="button"
            onclick={() => playRow(track, actualIndex)}
            class="min-w-0 flex-1 text-left cursor-pointer"
          >
            <div class="truncate text-sm font-medium {isCurrent ? 'text-[var(--accent)]' : ''}">
              {track.title}
            </div>
            <div class="truncate text-xs text-text-secondary">{track.artistName}</div>
          </button>

          {#if showAlbum}
            <div class="hidden md:block w-48 truncate text-xs text-text-secondary">
              {track.albumTitle}
            </div>
          {/if}

          <div class="hidden lg:block w-36 truncate text-[11px] text-text-muted text-right font-mono">
            {formatFormatBadge(track.codec, track.sampleRate, track.bitDepth)}
          </div>

          <button
            type="button"
            onclick={() => app.toggleFavorite(track.id)}
            class="hidden sm:inline-flex p-1.5 rounded-lg opacity-0 group-hover:opacity-100 transition-opacity cursor-pointer {track.favorite
              ? '!opacity-100 text-rose-400'
              : 'text-text-muted hover:text-white'}"
            title="Toggle favorite"
          >
            <Heart class="w-3.5 h-3.5 {track.favorite ? 'fill-current' : ''}" />
          </button>

          <button
            type="button"
            onclick={() =>
              (app.playlistPickerTarget = { kind: 'local', trackId: track.id, title: track.title })
            }
            class="p-1.5 rounded-lg opacity-0 group-hover:opacity-100 transition-opacity text-text-muted hover:text-white cursor-pointer"
            title="Add to playlist"
          >
            <Plus class="w-3.5 h-3.5" />
          </button>

          <button
            type="button"
            onclick={() => {
              void import('../services/ipc').then(({ invoke }) =>
                invoke('enqueue_tracks', { trackIds: [track.id], playNext: false }),
              );
              app.toast(`Added "${track.title}" to queue`);
            }}
            class="p-1.5 rounded-lg opacity-0 group-hover:opacity-100 transition-opacity text-text-muted hover:text-white cursor-pointer"
            title="Add to queue"
          >
            <ListPlus class="w-3.5 h-3.5" />
          </button>

          <div class="w-12 text-right text-xs text-text-muted tabular-nums">
            {formatDuration(track.durationMs)}
          </div>
        </div>
      {/each}
    </div>
  </div>
</div>

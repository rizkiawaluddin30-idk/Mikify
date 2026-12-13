<script lang="ts">
  import { Trash2, X } from '@lucide/svelte';
  import { fly } from 'svelte/transition';
  import { invoke } from '../services/ipc';
  import { app } from '../stores/app.svelte';
  import { formatDuration } from '../utils/format';
  import Artwork from './Artwork.svelte';
</script>

{#if app.queueOpen}
  <aside
    transition:fly={{ x: 320, duration: 200 }}
    class="w-80 shrink-0 h-full liquid-glass rounded-2xl flex flex-col z-10 overflow-hidden"
  >
    <div class="px-4 py-3 border-b border-border-subtle flex items-center justify-between">
      <span class="text-sm font-semibold">
        Queue ({app.isMixedQueueActive ? app.mixedQueue.length : app.queue.tracks.length})
      </span>
      <div class="flex items-center gap-1">
        <button
          type="button"
          onclick={() => (app.isMixedQueueActive ? app.clearMixedQueue() : invoke('clear_queue'))}
          class="p-1.5 rounded-lg text-text-muted hover:text-white cursor-pointer"
          title="Clear queue"
        >
          <Trash2 class="w-4 h-4" />
        </button>
        <button
          type="button"
          onclick={() => (app.queueOpen = false)}
          class="p-1.5 rounded-lg text-text-muted hover:text-white cursor-pointer"
          title="Close"
        >
          <X class="w-4 h-4" />
        </button>
      </div>
    </div>

    <div class="flex-1 overflow-y-auto p-2 space-y-1">
      {#if app.isMixedQueueActive}
        {#each app.mixedQueue as entry, idx (idx)}
          {@const active = idx === app.mixedQueueIndex}
          {@const title = entry.track.title}
          {@const artist = entry.kind === 'local' ? entry.track.artistName : entry.track.artist}
          {@const art = entry.kind === 'local' ? (entry.track.artworkThumbPath ?? entry.track.artworkPath) : entry.track.thumbnailUrl}
          <div
            class="group flex items-center gap-2.5 p-2 rounded-xl transition-colors {active
              ? 'bg-white/10 text-[var(--accent)]'
              : 'hover:bg-white/5 text-text-primary'}"
          >
            <button
              type="button"
              onclick={() => void app.playMixedQueueIndex(idx)}
              class="flex items-center gap-2.5 min-w-0 flex-1 text-left cursor-pointer"
            >
              <Artwork path={art} sizeClass="w-9 h-9" roundedClass="rounded-md" />
              <div class="min-w-0 flex-1">
                <div class="truncate text-xs font-medium">{title}</div>
                <div class="truncate text-[11px] text-text-secondary">{artist}</div>
              </div>
            </button>
            <span class="text-[11px] text-text-muted tabular-nums">
              {formatDuration(entry.track.durationMs)}
            </span>
            <button
              type="button"
              onclick={() => app.removeFromMixedQueue(idx)}
              class="p-1 opacity-0 group-hover:opacity-100 text-text-muted hover:text-white cursor-pointer"
              title="Remove"
            >
              <X class="w-3.5 h-3.5" />
            </button>
          </div>
        {/each}
      {:else if app.queue.tracks.length === 0}
        <div class="text-center text-xs text-text-muted py-12">Queue is empty</div>
      {:else}
        {#each app.queue.tracks as track, idx (track.id + '-' + idx)}
          {@const active = idx === app.queue.currentIndex}
          <div
            class="group flex items-center gap-2.5 p-2 rounded-xl transition-colors {active
              ? 'bg-white/10 text-[var(--accent)]'
              : 'hover:bg-white/5 text-text-primary'}"
          >
            <button
              type="button"
              onclick={() => invoke('play_queue_index', { index: idx })}
              class="flex items-center gap-2.5 min-w-0 flex-1 text-left cursor-pointer"
            >
              <Artwork
                path={track.artworkThumbPath ?? track.artworkPath}
                sizeClass="w-9 h-9"
                roundedClass="rounded-md"
              />
              <div class="min-w-0 flex-1">
                <div class="truncate text-xs font-medium">{track.title}</div>
                <div class="truncate text-[11px] text-text-secondary">{track.artistName}</div>
              </div>
            </button>
            <span class="text-[11px] text-text-muted tabular-nums">
              {formatDuration(track.durationMs)}
            </span>
            <button
              type="button"
              onclick={() => invoke('remove_from_queue', { index: idx })}
              class="p-1 opacity-0 group-hover:opacity-100 text-text-muted hover:text-white cursor-pointer"
              title="Remove"
            >
              <X class="w-3.5 h-3.5" />
            </button>
          </div>
        {/each}
      {/if}
    </div>
  </aside>
{/if}

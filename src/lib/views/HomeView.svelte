<script lang="ts">
  import { FolderPlus } from '@lucide/svelte';
  import AlbumCard from '../components/AlbumCard.svelte';
  import TrackTable from '../components/TrackTable.svelte';
  import { app } from '../stores/app.svelte';
  import { formatDuration } from '../utils/format';

  let stats = $derived(app.overview?.stats);
</script>

<div class="p-6 space-y-8 overflow-y-auto h-full">
  <div class="flex items-end justify-between">
    <div>
      <h1 class="text-2xl font-semibold tracking-tight">Home</h1>
      {#if stats}
        <p class="text-xs text-text-secondary mt-1">
          {stats.trackCount} tracks · {stats.albumCount} albums · {stats.artistCount} artists · {formatDuration(
            stats.totalDurationMs,
          )}
        </p>
      {/if}
    </div>
  </div>

  {#if stats && stats.folderCount === 0}
    <div class="p-8 rounded-2xl bg-bg-surface border border-border-subtle text-center space-y-3">
      <FolderPlus class="w-8 h-8 text-[var(--accent)] mx-auto" />
      <div class="text-sm font-medium">Add your music folders to get started</div>
      <p class="text-xs text-text-secondary max-w-md mx-auto">
        Mikify scans your local FLAC, WAV, MP3, AAC, ALAC, and OGG files without modifying them.
      </p>
      <button
        type="button"
        onclick={() => app.navigate({ name: 'settings' })}
        class="px-4 py-2 rounded-xl bg-[var(--accent)] text-white text-xs font-medium hover:brightness-110 cursor-pointer"
      >
        Open Library Settings
      </button>
    </div>
  {/if}

  {#if app.overview?.recentlyAdded.length}
    <section class="space-y-3">
      <h2 class="text-sm font-semibold text-text-secondary uppercase tracking-wider">
        Recently Added
      </h2>
      <div class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-6 gap-4">
        {#each app.overview.recentlyAdded as album (album.id)}
          <AlbumCard {album} onclick={() => app.navigate({ name: 'album', id: album.id })} />
        {/each}
      </div>
    </section>
  {/if}

  {#if app.overview?.recentlyPlayed.length}
    <section class="space-y-3">
      <h2 class="text-sm font-semibold text-text-secondary uppercase tracking-wider">
        Recently Played
      </h2>
      <div class="h-72 flex flex-col">
        <TrackTable tracks={app.overview.recentlyPlayed} />
      </div>
    </section>
  {/if}
</div>

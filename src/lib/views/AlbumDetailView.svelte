<script lang="ts">
  import { ArrowLeft, Play } from '@lucide/svelte';
  import Artwork from '../components/Artwork.svelte';
  import TrackTable from '../components/TrackTable.svelte';
  import { invoke } from '../services/ipc';
  import { app } from '../stores/app.svelte';
  import type { AlbumDetail } from '../types/ipc';
  import { formatDuration } from '../utils/format';

  let { albumId }: { albumId: number } = $props();
  let detail = $state<AlbumDetail | null>(null);

  $effect(() => {
    void invoke('get_album', { id: albumId }).then((d) => (detail = d));
  });

  function playAll() {
    if (!detail || detail.tracks.length === 0) return;
    const ids = detail.tracks.map((t) => t.id);
    void app.playTrack(ids[0], ids);
  }
</script>

<div class="p-4 sm:p-6 h-full flex flex-col gap-4 sm:gap-6 overflow-hidden">
  <button
    type="button"
    onclick={() => app.navigate({ name: 'albums' })}
    class="flex items-center gap-1.5 text-xs text-text-secondary hover:text-white w-fit cursor-pointer"
  >
    <ArrowLeft class="w-4 h-4" />
    Back to Albums
  </button>

  {#if detail}
    <div class="flex flex-col sm:flex-row items-center sm:items-end gap-4 sm:gap-6 text-center sm:text-left">
      <Artwork
        path={detail.album.artworkPath ?? detail.album.artworkThumbPath}
        alt={detail.album.title}
        sizeClass="w-36 h-36 sm:w-44 sm:h-44"
        roundedClass="rounded-2xl shadow-2xl"
      />
      <div class="space-y-1.5 sm:space-y-2 min-w-0 w-full">
        <h1 class="text-xl sm:text-3xl font-bold tracking-tight line-clamp-2">{detail.album.title}</h1>
        <p class="text-sm text-text-secondary">
          {detail.album.artistName}
          {detail.album.year ? ` · ${detail.album.year}` : ''}
          · {detail.album.trackCount} tracks · {formatDuration(detail.album.durationMs)}
        </p>
        <div class="pt-2">
          <button
            type="button"
            onclick={playAll}
            class="inline-flex items-center gap-2 px-5 py-2 rounded-full bg-[var(--accent)] text-white text-xs font-semibold hover:brightness-110 cursor-pointer"
          >
            <Play class="w-3.5 h-3.5 fill-current" />
            Play Album
          </button>
        </div>
      </div>
    </div>

    <TrackTable tracks={detail.tracks} showAlbum={false} />
  {/if}
</div>

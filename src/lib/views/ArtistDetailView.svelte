<script lang="ts">
  import { ArrowLeft } from '@lucide/svelte';
  import AlbumCard from '../components/AlbumCard.svelte';
  import TrackTable from '../components/TrackTable.svelte';
  import { invoke } from '../services/ipc';
  import { app } from '../stores/app.svelte';
  import type { ArtistDetail } from '../types/ipc';

  let { artistId }: { artistId: number } = $props();
  let detail = $state<ArtistDetail | null>(null);

  $effect(() => {
    void invoke('get_artist', { id: artistId }).then((d) => (detail = d));
  });
</script>

<div class="p-6 h-full flex flex-col gap-6 overflow-y-auto">
  <button
    type="button"
    onclick={() => app.navigate({ name: 'artists' })}
    class="flex items-center gap-1.5 text-xs text-text-secondary hover:text-white w-fit cursor-pointer"
  >
    <ArrowLeft class="w-4 h-4" />
    Back to Artists
  </button>

  {#if detail}
    <div>
      <h1 class="text-3xl font-bold tracking-tight">{detail.artist.name}</h1>
      <p class="text-xs text-text-secondary mt-1">
        {detail.artist.albumCount} albums · {detail.artist.trackCount} tracks
      </p>
    </div>

    {#if detail.albums.length > 0}
      <section class="space-y-3">
        <h2 class="text-xs uppercase tracking-wider text-text-muted">Albums</h2>
        <div class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-6 gap-4">
          {#each detail.albums as album (album.id)}
            <AlbumCard {album} onclick={() => app.navigate({ name: 'album', id: album.id })} />
          {/each}
        </div>
      </section>
    {/if}

    <section class="space-y-3 flex-1 flex flex-col min-h-64">
      <h2 class="text-xs uppercase tracking-wider text-text-muted">Tracks</h2>
      <TrackTable tracks={detail.tracks} />
    </section>
  {/if}
</div>

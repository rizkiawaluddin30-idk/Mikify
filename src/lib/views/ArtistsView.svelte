<script lang="ts">
  import { onMount } from 'svelte';
  import Artwork from '../components/Artwork.svelte';
  import { invoke } from '../services/ipc';
  import { app } from '../stores/app.svelte';

  let search = $state('');

  async function load() {
    app.artists = await invoke('get_artists', { search: search || null });
  }

  onMount(() => {
    void load();
  });
</script>

<div class="p-4 sm:p-6 h-full flex flex-col gap-4 sm:gap-5 overflow-hidden">
  <div class="flex flex-col sm:flex-row sm:items-center justify-between gap-2.5 sm:gap-4">
    <h1 class="text-2xl font-semibold tracking-tight">Artists</h1>
    <input
      type="text"
      bind:value={search}
      oninput={load}
      placeholder="Filter artists…"
      class="w-full sm:w-52 min-w-0 px-3 py-1.5 rounded-xl bg-bg-surface border border-border-subtle text-xs text-text-primary outline-none focus:border-[var(--accent)]"
    />
  </div>

  <div class="flex-1 overflow-y-auto grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-6 gap-4 content-start pr-1">
    {#each app.artists as artist (artist.id)}
      <button
        type="button"
        onclick={() => app.navigate({ name: 'artist', id: artist.id })}
        class="group p-4 rounded-2xl bg-bg-surface/60 hover:bg-bg-elevated transition-colors text-center space-y-3 cursor-pointer"
      >
        <Artwork
          path={artist.artworkThumbPath}
          alt={artist.name}
          sizeClass="w-24 h-24 mx-auto"
          roundedClass="rounded-full"
        />
        <div>
          <div class="truncate text-sm font-medium text-text-primary group-hover:text-white">
            {artist.name}
          </div>
          <div class="text-xs text-text-secondary mt-0.5">
            {artist.albumCount} albums · {artist.trackCount} tracks
          </div>
        </div>
      </button>
    {/each}
  </div>
</div>

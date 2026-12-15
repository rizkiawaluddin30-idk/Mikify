<script lang="ts">
  import { onMount } from 'svelte';
  import AlbumCard from '../components/AlbumCard.svelte';
  import GlassSelect from '../components/GlassSelect.svelte';
  import { invoke } from '../services/ipc';
  import { app } from '../stores/app.svelte';
  import type { AlbumSort } from '../types/ipc';

  let sort = $state<AlbumSort>('title');
  let search = $state('');

  async function load() {
    app.albums = await invoke('get_albums', { sort, search: search || null });
  }

  onMount(() => {
    void load();
  });
</script>

<div class="p-4 sm:p-6 h-full flex flex-col gap-4 sm:gap-5 overflow-hidden">
  <div class="flex flex-col sm:flex-row sm:items-center justify-between gap-2.5 sm:gap-4">
    <h1 class="text-2xl font-semibold tracking-tight">Albums</h1>
    <div class="flex items-center gap-2 w-full sm:w-auto min-w-0">
      <input
        type="text"
        bind:value={search}
        oninput={load}
        placeholder="Filter albums…"
        class="flex-1 min-w-0 w-full sm:w-48 px-3 py-1.5 rounded-xl bg-bg-surface border border-border-subtle text-xs text-text-primary outline-none focus:border-[var(--accent)]"
      />
      <div class="shrink-0">
        <GlassSelect
          bind:value={sort}
          onchange={() => void load()}
          title="Sort Albums"
          options={[
            { value: 'title', label: 'Title' },
            { value: 'artist', label: 'Artist' },
            { value: 'year', label: 'Year' },
            { value: 'dateAdded', label: 'Recently Added' },
          ]}
        />
      </div>
    </div>
  </div>

  <div class="flex-1 overflow-y-auto grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-4 content-start pr-1">
    {#each app.albums as album (album.id)}
      <AlbumCard {album} onclick={() => app.navigate({ name: 'album', id: album.id })} />
    {/each}
  </div>
</div>

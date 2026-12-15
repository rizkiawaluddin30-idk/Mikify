<script lang="ts">
  import { onMount } from 'svelte';
  import GlassSelect from '../components/GlassSelect.svelte';
  import TrackTable from '../components/TrackTable.svelte';
  import { invoke } from '../services/ipc';
  import type { Track, TrackSort } from '../types/ipc';

  let tracks = $state<Track[]>([]);
  let total = $state(0);
  let search = $state('');
  let sort = $state<TrackSort>('title');
  let descending = $state(false);

  async function load() {
    const page = await invoke('get_tracks', {
      query: {
        search: search || null,
        sort,
        descending,
        offset: 0,
        limit: 5000,
      },
    });
    tracks = page.items;
    total = page.total;
  }

  onMount(() => {
    void load();
  });
</script>

<div class="p-4 sm:p-6 h-full flex flex-col gap-4 sm:gap-5 overflow-hidden">
  <div class="flex flex-col sm:flex-row sm:items-center justify-between gap-2.5 sm:gap-4">
    <div>
      <h1 class="text-2xl font-semibold tracking-tight">Tracks</h1>
      <p class="text-xs text-text-secondary mt-0.5">{total} tracks</p>
    </div>
    <div class="flex items-center gap-2 w-full sm:w-auto min-w-0">
      <input
        type="text"
        bind:value={search}
        oninput={load}
        placeholder="Filter tracks…"
        class="flex-1 min-w-0 w-full sm:w-48 px-3 py-1.5 rounded-xl bg-bg-surface border border-border-subtle text-xs text-text-primary outline-none focus:border-[var(--accent)]"
      />
      <div class="shrink-0">
        <GlassSelect
          bind:value={sort}
          onchange={() => void load()}
          title="Sort Tracks"
          options={[
            { value: 'title', label: 'Title' },
            { value: 'artist', label: 'Artist' },
            { value: 'album', label: 'Album' },
            { value: 'year', label: 'Year' },
            { value: 'duration', label: 'Duration' },
            { value: 'dateAdded', label: 'Date Added' },
            { value: 'playCount', label: 'Play Count' },
          ]}
        />
      </div>
    </div>
  </div>

  <TrackTable {tracks} />
</div>

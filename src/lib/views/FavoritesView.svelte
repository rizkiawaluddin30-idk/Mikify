<script lang="ts">
  import { Play } from '@lucide/svelte';
  import TrackTable from '../components/TrackTable.svelte';
  import { app } from '../stores/app.svelte';
</script>

<div class="p-6 h-full flex flex-col gap-5 overflow-hidden">
  <div class="flex items-center justify-between">
    <div>
      <h1 class="text-2xl font-semibold tracking-tight">Favorites</h1>
      <p class="text-xs text-text-secondary mt-0.5">{app.favorites.length} tracks</p>
    </div>
    {#if app.favorites.length > 0}
      <button
        type="button"
        onclick={() =>
          app.playTrack(
            app.favorites[0].id,
            app.favorites.map((t) => t.id),
          )}
        class="inline-flex items-center gap-2 px-4 py-2 rounded-full bg-[var(--accent)] text-white text-xs font-semibold cursor-pointer"
      >
        <Play class="w-3.5 h-3.5 fill-current" />
        Play Favorites
      </button>
    {/if}
  </div>

  {#if app.favorites.length === 0}
    <div class="text-center text-xs text-text-muted py-16">No favorite tracks yet</div>
  {:else}
    <TrackTable tracks={app.favorites} />
  {/if}
</div>

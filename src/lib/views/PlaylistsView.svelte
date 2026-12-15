<script lang="ts">
  import { Heart, ListMusic, Plus, Trash2 } from '@lucide/svelte';
  import { invoke } from '../services/ipc';
  import { app } from '../stores/app.svelte';
  import { formatDuration } from '../utils/format';

  let newName = $state('');

  async function create() {
    if (!newName.trim()) return;
    await invoke('create_playlist', { name: newName.trim() });
    newName = '';
  }
</script>

<div class="p-4 sm:p-6 h-full flex flex-col gap-5 sm:gap-6 overflow-y-auto">
  <div class="flex flex-col sm:flex-row sm:items-center justify-between gap-3">
    <h1 class="text-2xl font-semibold tracking-tight">Playlists</h1>
    <div class="flex items-center gap-2 w-full sm:w-auto">
      <input
        type="text"
        bind:value={newName}
        placeholder="New playlist name…"
        onkeydown={(e) => {
          if (e.key === 'Enter') void create();
        }}
        class="flex-1 min-w-0 px-3 py-1.5 rounded-xl bg-bg-surface border border-border-subtle text-xs text-text-primary outline-none focus:border-[var(--accent)]"
      />
      <button
        type="button"
        onclick={create}
        class="shrink-0 inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-[var(--accent)] text-white text-xs font-medium hover:brightness-110 cursor-pointer"
      >
        <Plus class="w-3.5 h-3.5" />
        Create
      </button>
    </div>
  </div>

  <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-3">
    <!-- Pinned Liked Music -->
    <button
      type="button"
      onclick={() => app.navigate({ name: 'favorites' })}
      class="flex items-center gap-3 p-4 rounded-2xl bg-gradient-to-br from-rose-500/18 to-bg-surface/80 hover:from-rose-500/25 border border-rose-500/25 text-left cursor-pointer"
    >
      <div class="w-10 h-10 rounded-xl bg-rose-500/25 flex items-center justify-center shrink-0">
        <Heart class="w-5 h-5 text-rose-400 fill-current" />
      </div>
      <div class="min-w-0">
        <div class="truncate text-sm font-semibold text-white">Liked Music</div>
        <div class="text-xs text-text-secondary">{app.favorites.length} tracks</div>
      </div>
    </button>

    {#each app.playlists as pl (pl.id)}
        <div class="flex items-center justify-between p-4 rounded-2xl bg-bg-surface/70 hover:bg-bg-elevated border border-border-subtle">
          <button
            type="button"
            onclick={() => app.navigate({ name: 'playlist', id: pl.id })}
            class="flex items-center gap-3 min-w-0 flex-1 text-left cursor-pointer"
          >
            <div class="w-10 h-10 rounded-xl bg-[var(--accent)]/15 flex items-center justify-center shrink-0">
              <ListMusic class="w-5 h-5 text-[var(--accent)]" />
            </div>
            <div class="min-w-0">
              <div class="truncate text-sm font-medium">{pl.name}</div>
              <div class="text-xs text-text-secondary">
                {pl.trackCount} tracks · {formatDuration(pl.durationMs)}
              </div>
            </div>
          </button>
          <button
            type="button"
            onclick={() => invoke('delete_playlist', { id: pl.id })}
            class="p-1.5 text-text-muted hover:text-rose-400 cursor-pointer"
            title="Delete playlist"
          >
            <Trash2 class="w-4 h-4" />
          </button>
        </div>
      {/each}
  </div>
</div>

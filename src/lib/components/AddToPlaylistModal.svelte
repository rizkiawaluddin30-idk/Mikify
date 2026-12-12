<script lang="ts">
  import { ListMusic, Plus, X } from '@lucide/svelte';
  import { fade } from 'svelte/transition';
  import { invoke } from '../services/ipc';
  import { app } from '../stores/app.svelte';

  let newName = $state('');

  async function addTo(playlistId: number) {
    const target = app.playlistPickerTarget;
    if (!target) return;
    try {
      if (target.kind === 'local') {
        await invoke('add_to_playlist', { playlistId, trackIds: [target.trackId] });
        app.toast(`Added "${target.title}" to playlist`, 'success');
      } else {
        await invoke('add_youtube_to_playlist', { playlistId, youtube: target.youtube });
        app.toast(`Added "${target.youtube.title}" to playlist`, 'success');
      }
      app.playlistPickerTarget = null;
    } catch (e) {
      app.toast(`Failed: ${e}`, 'error');
    }
  }

  async function createAndAdd() {
    if (!newName.trim()) return;
    const pl = await invoke('create_playlist', { name: newName.trim() });
    newName = '';
    await addTo(pl.id);
  }
</script>

{#if app.playlistPickerTarget}
  <div
    transition:fade={{ duration: 150 }}
    class="fixed inset-0 bg-black/60 backdrop-blur-sm z-50 flex items-center justify-center p-4"
    onclick={() => (app.playlistPickerTarget = null)}
    role="dialog"
    aria-modal="true"
    tabindex="-1"
    onkeydown={(e) => {
      if (e.key === 'Escape') app.playlistPickerTarget = null;
    }}
  >
    <div
      class="w-full max-w-sm liquid-glass-elevated rounded-2xl p-4 space-y-3"
      onclick={(e) => e.stopPropagation()}
      role="presentation"
    >
      <div class="flex items-center justify-between">
        <h3 class="text-sm font-semibold">Add to Playlist</h3>
        <button
          type="button"
          onclick={() => (app.playlistPickerTarget = null)}
          class="p-1 text-text-muted hover:text-white cursor-pointer"
        >
          <X class="w-4 h-4" />
        </button>
      </div>

      <div class="flex items-center gap-2">
        <input
          type="text"
          bind:value={newName}
          placeholder="New playlist…"
          onkeydown={(e) => {
            if (e.key === 'Enter') void createAndAdd();
          }}
          class="flex-1 px-3 py-1.5 rounded-xl bg-bg-elevated border border-border-subtle text-xs text-text-primary outline-none"
        />
        <button
          type="button"
          onclick={createAndAdd}
          class="p-1.5 rounded-xl bg-[var(--accent)] text-white cursor-pointer"
          title="Create & Add"
        >
          <Plus class="w-4 h-4" />
        </button>
      </div>

      <div class="max-h-60 overflow-y-auto space-y-1">
        {#if app.playlists.length === 0}
          <div class="text-center text-xs text-text-muted py-6">
            Create your first playlist above
          </div>
        {:else}
          {#each app.playlists as pl (pl.id)}
            <button
              type="button"
              onclick={() => addTo(pl.id)}
              class="w-full flex items-center gap-2.5 px-3 py-2 rounded-xl hover:bg-white/8 text-left cursor-pointer"
            >
              <ListMusic class="w-4 h-4 text-[var(--accent)] shrink-0" />
              <div class="min-w-0 flex-1">
                <div class="truncate text-xs font-medium text-text-primary">{pl.name}</div>
                <div class="text-[10px] text-text-muted">{pl.trackCount} tracks</div>
              </div>
            </button>
          {/each}
        {/if}
      </div>
    </div>
  </div>
{/if}

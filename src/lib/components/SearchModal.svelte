<script lang="ts">
  import { Search, X } from '@lucide/svelte';
  import { fade } from 'svelte/transition';
  import { invoke } from '../services/ipc';
  import { app } from '../stores/app.svelte';
  import type { SearchResults } from '../types/ipc';

  let query = $state('');
  let results = $state<SearchResults>({ tracks: [], albums: [], artists: [] });
  let timer: ReturnType<typeof setTimeout> | null = null;
  let inputEl: HTMLInputElement | undefined = $state();

  $effect(() => {
    if (app.searchOpen) {
      setTimeout(() => inputEl?.focus(), 10);
    }
  });

  function onInput() {
    if (timer) clearTimeout(timer);
    timer = setTimeout(async () => {
      if (!query.trim()) {
        results = { tracks: [], albums: [], artists: [] };
        return;
      }
      results = await invoke('search_library', { query, limit: 10 });
    }, 160);
  }

  function close() {
    app.searchOpen = false;
  }
</script>

{#if app.searchOpen}
  <div
    transition:fade={{ duration: 150 }}
    class="fixed inset-0 bg-black/60 backdrop-blur-sm z-50 flex items-start justify-center pt-20 px-4"
    onclick={close}
    role="dialog"
    aria-modal="true"
  >
    <div
      class="w-full max-w-2xl bg-bg-surface border border-border-strong rounded-2xl shadow-2xl overflow-hidden"
      onclick={(e) => e.stopPropagation()}
      role="presentation"
    >
      <div class="flex items-center gap-3 px-4 py-3 border-b border-border-subtle">
        <Search class="w-4 h-4 text-text-muted" />
        <input
          bind:this={inputEl}
          type="text"
          bind:value={query}
          oninput={onInput}
          placeholder="Search tracks, albums, artists…"
          autofocus
          class="flex-1 bg-transparent text-sm text-text-primary outline-none placeholder:text-text-muted"
        />
        <button type="button" onclick={close} class="p-1 text-text-muted hover:text-white cursor-pointer">
          <X class="w-4 h-4" />
        </button>
      </div>

      <div class="max-h-96 overflow-y-auto p-3 space-y-4">
        {#if results.tracks.length === 0 && results.albums.length === 0 && results.artists.length === 0}
          <div class="text-center text-xs text-text-muted py-10">
            {query.trim() ? 'No matches found' : 'Type to search your local library'}
          </div>
        {:else}
          {#if results.tracks.length > 0}
            <div>
              <div class="text-[11px] uppercase tracking-wider text-text-muted px-2 mb-1">Tracks</div>
              {#each results.tracks as t (t.id)}
                <button
                  type="button"
                  onclick={() => {
                    void app.playTrack(t.id);
                    close();
                  }}
                  class="w-full flex items-center justify-between px-3 py-2 rounded-xl hover:bg-bg-elevated text-left cursor-pointer"
                >
                  <div class="min-w-0">
                    <div class="text-sm text-text-primary truncate">{t.title}</div>
                    <div class="text-xs text-text-secondary truncate">{t.artistName} · {t.albumTitle}</div>
                  </div>
                  <span class="text-[11px] text-text-muted font-mono">{t.codec}</span>
                </button>
              {/each}
            </div>
          {/if}

          {#if results.albums.length > 0}
            <div>
              <div class="text-[11px] uppercase tracking-wider text-text-muted px-2 mb-1">Albums</div>
              {#each results.albums as al (al.id)}
                <button
                  type="button"
                  onclick={() => {
                    app.navigateFromSearch({ name: 'album', id: al.id });
                  }}
                  class="w-full flex items-center justify-between px-3 py-2 rounded-xl hover:bg-bg-elevated text-left cursor-pointer"
                >
                  <div class="text-sm text-text-primary truncate">{al.title}</div>
                  <div class="text-xs text-text-secondary truncate">{al.artistName}</div>
                </button>
              {/each}
            </div>
          {/if}

          {#if results.artists.length > 0}
            <div>
              <div class="text-[11px] uppercase tracking-wider text-text-muted px-2 mb-1">Artists</div>
              {#each results.artists as ar (ar.id)}
                <button
                  type="button"
                  onclick={() => {
                    app.navigateFromSearch({ name: 'artist', id: ar.id });
                  }}
                  class="w-full flex items-center justify-between px-3 py-2 rounded-xl hover:bg-bg-elevated text-left cursor-pointer"
                >
                  <div class="text-sm text-text-primary truncate">{ar.name}</div>
                  <div class="text-xs text-text-secondary">{ar.albumCount} albums</div>
                </button>
              {/each}
            </div>
          {/if}
        {/if}
      </div>
    </div>
  </div>
{/if}

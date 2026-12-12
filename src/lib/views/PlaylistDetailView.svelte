<script lang="ts">
  import { ArrowDown, ArrowLeft, ArrowUp, Play, Trash2 } from '@lucide/svelte';
  import Artwork from '../components/Artwork.svelte';
  import GlassSelect from '../components/GlassSelect.svelte';
  import { invoke } from '../services/ipc';
  import { app } from '../stores/app.svelte';
  import { youtube, type YoutubeTrack } from '../stores/youtube.svelte';
  import type { PlaylistItem } from '../types/ipc';
  import { formatDuration } from '../utils/format';

  let { playlistId }: { playlistId: number } = $props();
  let items = $state<PlaylistItem[]>([]);
  let sortBy = $state<'custom' | 'title' | 'artist'>('custom');
  let playlist = $derived(app.playlists.find((p) => p.id === playlistId));

  async function load() {
    items = await invoke('get_playlist_items', { id: playlistId });
  }

  $effect(() => {
    void playlistId;
    void load();
  });

  function itemTitle(it: PlaylistItem): string {
    return it.sourceType === 'local' ? (it.track?.title ?? '') : (it.youtube?.title ?? '');
  }

  function itemArtist(it: PlaylistItem): string {
    return it.sourceType === 'local' ? (it.track?.artistName ?? '') : (it.youtube?.artist ?? '');
  }

  function itemArt(it: PlaylistItem): string | null {
    return it.sourceType === 'local'
      ? (it.track?.artworkThumbPath ?? it.track?.artworkPath ?? null)
      : (it.youtube?.thumbnailUrl ?? null);
  }

  function itemDuration(it: PlaylistItem): number {
    return it.sourceType === 'local'
      ? (it.track?.durationMs ?? 0)
      : (it.youtube?.durationMs ?? 0);
  }

  let sortedItems = $derived.by(() => {
    const copy = [...items];
    if (sortBy === 'title') {
      copy.sort((a, b) => itemTitle(a).localeCompare(itemTitle(b)));
    } else if (sortBy === 'artist') {
      copy.sort((a, b) => itemArtist(a).localeCompare(itemArtist(b)));
    }
    return copy;
  });

  function playItem(it: PlaylistItem) {
    if (it.sourceType === 'local' && it.track) {
      const localIds = sortedItems
        .filter((x) => x.sourceType === 'local' && x.track)
        .map((x) => x.track!.id);
      void app.playTrack(it.track.id, localIds);
    } else if (it.sourceType === 'youtube' && it.youtube) {
      const ytList: YoutubeTrack[] = sortedItems
        .filter((x) => x.sourceType === 'youtube' && x.youtube)
        .map((x) => ({
          videoId: x.youtube!.videoId,
          title: x.youtube!.title,
          artist: x.youtube!.artist,
          album: x.youtube!.album,
          durationText: '',
          durationMs: x.youtube!.durationMs,
          thumbnailUrl: x.youtube!.thumbnailUrl,
        }));
      const target = ytList.find((y) => y.videoId === it.youtube!.videoId) ?? ytList[0];
      if (target) void youtube.playTrack(target, ytList);
    }
  }

  async function move(from: number, to: number) {
    if (to < 0 || to >= items.length) return;
    await invoke('move_playlist_track', { playlistId, from, to });
    await load();
  }

  async function remove(position: number) {
    await invoke('remove_from_playlist', { playlistId, position });
    await load();
  }
</script>

<div class="p-6 h-full flex flex-col gap-5 overflow-hidden">
  <button
    type="button"
    onclick={() => app.navigate({ name: 'playlists' })}
    class="flex items-center gap-1.5 text-xs text-text-secondary hover:text-white w-fit cursor-pointer"
  >
    <ArrowLeft class="w-4 h-4" />
    Back to Playlists
  </button>

  <div class="flex flex-wrap items-center justify-between gap-3">
    <div>
      <h1 class="text-2xl font-bold tracking-tight">{playlist?.name ?? 'Playlist'}</h1>
      <p class="text-xs text-text-secondary mt-0.5">{items.length} tracks (Local &amp; YouTube)</p>
    </div>

    <div class="flex items-center gap-2">
      <GlassSelect
        bind:value={sortBy}
        title="Sort Playlist"
        options={[
          { value: 'custom', label: 'Custom Order' },
          { value: 'title', label: 'Sort by Title' },
          { value: 'artist', label: 'Sort by Artist' },
        ]}
      />

      {#if sortedItems.length > 0}
        <button
          type="button"
          onclick={() => playItem(sortedItems[0])}
          class="inline-flex items-center gap-2 px-4 py-1.5 rounded-full bg-[var(--accent)] text-white text-xs font-semibold cursor-pointer"
        >
          <Play class="w-3.5 h-3.5 fill-current" />
          Play
        </button>
      {/if}
    </div>
  </div>

  <div class="flex-1 overflow-y-auto space-y-1 pr-1">
    {#if sortedItems.length === 0}
      <div class="text-center text-xs text-text-muted py-16">
        Add local songs or YouTube Music tracks using the + button.
      </div>
    {:else}
      {#each sortedItems as it, idx (it.id)}
        <div class="group flex items-center gap-3 p-2 rounded-xl hover:bg-white/6">
          <button
            type="button"
            onclick={() => playItem(it)}
            class="flex items-center gap-3 min-w-0 flex-1 text-left cursor-pointer"
          >
            <Artwork path={itemArt(it)} sizeClass="w-10 h-10" roundedClass="rounded-lg" />
            <div class="min-w-0 flex-1">
              <div class="truncate text-sm font-medium text-text-primary">{itemTitle(it)}</div>
              <div class="truncate text-xs text-text-secondary">{itemArtist(it)}</div>
            </div>
          </button>

          <span
            class="px-2 py-0.5 rounded-full text-[10px] border {it.sourceType === 'youtube'
              ? 'bg-rose-500/15 text-rose-300 border-rose-500/30'
              : 'bg-white/8 text-text-secondary border-white/10'}"
          >
            {it.sourceType === 'youtube' ? 'YouTube' : 'Local'}
          </span>

          {#if sortBy === 'custom'}
            <div class="flex items-center gap-0.5 opacity-0 group-hover:opacity-100 transition-opacity">
              <button
                type="button"
                onclick={() => move(it.position, it.position - 1)}
                disabled={idx === 0}
                class="p-1 text-text-muted hover:text-white disabled:opacity-30 cursor-pointer"
                title="Move up"
              >
                <ArrowUp class="w-3.5 h-3.5" />
              </button>
              <button
                type="button"
                onclick={() => move(it.position, it.position + 1)}
                disabled={idx === sortedItems.length - 1}
                class="p-1 text-text-muted hover:text-white disabled:opacity-30 cursor-pointer"
                title="Move down"
              >
                <ArrowDown class="w-3.5 h-3.5" />
              </button>
            </div>
          {/if}

          <span class="w-12 text-right text-xs text-text-muted tabular-nums">
            {formatDuration(itemDuration(it))}
          </span>

          <button
            type="button"
            onclick={() => remove(it.position)}
            class="p-1 text-text-muted hover:text-rose-400 cursor-pointer"
            title="Remove"
          >
            <Trash2 class="w-3.5 h-3.5" />
          </button>
        </div>
      {/each}
    {/if}
  </div>
</div>

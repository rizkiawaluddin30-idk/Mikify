<script lang="ts">
  import { CirclePlay, Play, Plus, Search } from '@lucide/svelte';
  import Artwork from '../components/Artwork.svelte';
  import { app } from '../stores/app.svelte';
  import { youtube, type YoutubeTrack } from '../stores/youtube.svelte';
  import { formatDuration } from '../utils/format';

  let query = $state('');

  function doSearch() {
    void youtube.search(query);
  }

  function play(t: YoutubeTrack, list: YoutubeTrack[]) {
    void youtube.playTrack(t, list);
  }
</script>

<div class="p-4 sm:p-6 h-full flex flex-col gap-4 sm:gap-5 overflow-hidden">
  <div class="flex items-center justify-between gap-4">
    <div class="flex items-center gap-3">
      <CirclePlay class="w-6 h-6 text-[var(--accent)]" strokeWidth={1.8} />
      <div>
        <h1 class="text-2xl font-semibold tracking-tight">YouTube Music</h1>
        <p class="text-xs text-text-secondary">
          Instant song search &amp; official YouTube playback inside Mikify
        </p>
      </div>
    </div>
  </div>

  <div class="flex items-center gap-2 min-w-0">
    <div class="flex-1 min-w-0 flex items-center gap-2 px-3 py-2.5 rounded-xl bg-bg-surface border border-border-subtle">
      <Search class="w-4 h-4 text-text-muted shrink-0" />
      <input
        type="text"
        bind:value={query}
        onkeydown={(e) => {
          if (e.key === 'Enter') doSearch();
        }}
        placeholder="Search songs, artists, or albums on YouTube Music…"
        class="flex-1 min-w-0 w-full bg-transparent text-sm text-text-primary outline-none placeholder:text-text-muted"
      />
    </div>
    <button
      type="button"
      onclick={doSearch}
      disabled={youtube.searching}
      class="shrink-0 px-3.5 sm:px-5 py-2.5 rounded-xl bg-[var(--accent)] text-white text-xs font-semibold hover:brightness-110 cursor-pointer"
    >
      {youtube.searching ? 'Searching…' : 'Search'}
    </button>
  </div>

  <div class="flex-1 overflow-y-auto space-y-1 pr-1">
    {#if youtube.results.length > 0}
      <div class="text-[11px] uppercase tracking-wider text-text-muted px-2 pb-1">
        Search Results
      </div>
      {#each youtube.results as t (t.videoId)}
        {@const isCurrent = youtube.active && youtube.currentTrack?.videoId === t.videoId}
        <div
          class="group w-full flex items-center gap-3 p-2 rounded-xl hover:bg-white/6 {isCurrent
            ? 'bg-white/10 text-[var(--accent)]'
            : ''}"
        >
          <button
            type="button"
            onclick={() => play(t, youtube.results)}
            class="flex items-center gap-3 min-w-0 flex-1 text-left cursor-pointer"
          >
            <div class="relative shrink-0">
              <Artwork path={t.thumbnailUrl} sizeClass="w-11 h-11" roundedClass="rounded-lg" />
              <div class="absolute inset-0 bg-black/45 rounded-lg opacity-0 group-hover:opacity-100 flex items-center justify-center transition-opacity">
                <Play class="w-4 h-4 fill-white text-white" />
              </div>
            </div>
            <div class="min-w-0 flex-1">
              <div class="truncate text-sm font-medium">{t.title}</div>
              <div class="truncate text-xs text-text-secondary">
                {t.artist}{t.album ? ` · ${t.album}` : ''}
              </div>
            </div>
          </button>
          <button
            type="button"
            onclick={() =>
              (app.playlistPickerTarget = {
                kind: 'youtube',
                youtube: {
                  videoId: t.videoId,
                  title: t.title,
                  artist: t.artist,
                  album: t.album,
                  durationMs: t.durationMs,
                  thumbnailUrl: t.thumbnailUrl,
                },
              })
            }
            class="p-1.5 rounded-lg text-text-muted hover:text-white cursor-pointer"
            title="Add to playlist"
          >
            <Plus class="w-4 h-4" />
          </button>
          <span class="text-xs text-text-muted tabular-nums">
            {t.durationText || (t.durationMs ? formatDuration(t.durationMs) : '')}
          </span>
        </div>
      {/each}
    {:else if youtube.history.length > 0}
      <div class="text-[11px] uppercase tracking-wider text-text-muted px-2 pb-1">
        Recently Played
      </div>
      {#each youtube.history as t (t.videoId)}
        <button
          type="button"
          onclick={() => play(t, youtube.history)}
          class="group w-full flex items-center gap-3 p-2 rounded-xl hover:bg-white/6 text-left cursor-pointer"
        >
          <Artwork path={t.thumbnailUrl} sizeClass="w-11 h-11" roundedClass="rounded-lg" />
          <div class="min-w-0 flex-1">
            <div class="truncate text-sm font-medium text-text-primary">{t.title}</div>
            <div class="truncate text-xs text-text-secondary">{t.artist}</div>
          </div>
          <span class="text-xs text-text-muted tabular-nums">
            {t.durationText || (t.durationMs ? formatDuration(t.durationMs) : '')}
          </span>
        </button>
      {/each}
    {:else}
      <div class="text-center text-xs text-text-muted py-16">
        Search any song or artist above to stream directly in Mikify.
      </div>
    {/if}
  </div>
</div>

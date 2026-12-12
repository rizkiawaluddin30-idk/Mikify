<script lang="ts">
  import {
    Heart,
    ListMusic,
    Maximize2,
    Pause,
    Play,
    Repeat,
    Repeat1,
    Shuffle,
    SkipBack,
    SkipForward,
    Volume2,
    VolumeX,
  } from '@lucide/svelte';
  import { app } from '../stores/app.svelte';
  import { youtube } from '../stores/youtube.svelte';
  import { formatDuration } from '../utils/format';
  import Artwork from './Artwork.svelte';
  import OutputBadge from './OutputBadge.svelte';

  let isYt = $derived(youtube.active && !!youtube.currentTrack);
  let track = $derived(app.playback.track);
  let displayTitle = $derived(isYt ? youtube.currentTrack!.title : track?.title ?? '');
  let displayArtist = $derived(isYt ? youtube.currentTrack!.artist : track?.artistName ?? '');
  let displayArt = $derived(
    isYt ? youtube.currentTrack!.thumbnailUrl : (track?.artworkThumbPath ?? track?.artworkPath),
  );
  let duration = $derived(
    isYt ? youtube.durationMs : (app.playback.durationMs || track?.durationMs || 0),
  );
  let position = $derived(isYt ? youtube.positionMs : app.interpolatedPositionMs);
  let isPlaying = $derived(isYt ? !youtube.paused : app.playback.status === 'playing');
  let progressPct = $derived(
    duration > 0 ? Math.min(100, (position / duration) * 100) : 0,
  );

  function onSeekInput(e: Event) {
    const val = Number((e.target as HTMLInputElement).value);
    if (isYt) youtube.seek(val);
    else void app.seek(val);
  }

  function onVolumeInput(e: Event) {
    const val = Number((e.target as HTMLInputElement).value);
    void app.setVolume(val);
    if (isYt) youtube.setVolume(val);
  }

  let touchStartY = 0;
  let dragOffsetY = $state(0);
  let dragging = $state(false);

  function onTouchStart(e: TouchEvent) {
    if (!(isYt || track)) return;
    touchStartY = e.touches[0].clientY;
    dragging = true;
    dragOffsetY = 0;
  }

  function onTouchMove(e: TouchEvent) {
    if (!dragging) return;
    const dy = e.touches[0].clientY - touchStartY;
    if (dy < 0) {
      dragOffsetY = Math.max(-90, dy);
    } else {
      dragOffsetY = 0;
    }
  }

  function onTouchEnd() {
    if (!dragging) return;
    dragging = false;
    if (dragOffsetY <= -36) {
      dragOffsetY = 0;
      app.navigate({ name: 'nowPlaying' });
    } else {
      dragOffsetY = 0;
    }
  }
</script>

<footer
  ontouchstart={onTouchStart}
  ontouchmove={onTouchMove}
  ontouchend={onTouchEnd}
  style="transform: translateY({dragOffsetY}px); transition: {dragging
    ? 'none'
    : 'transform 260ms cubic-bezier(0.22, 1, 0.36, 1)'};"
  class="relative h-[72px] md:h-20 shrink-0 liquid-glass-elevated rounded-2xl px-3 md:px-4 flex items-center justify-between gap-3 md:gap-4 z-20 overflow-hidden"
>
  <!-- Mobile swipe-up handle -->
  {#if isYt || track}
    <div class="md:hidden absolute top-1.5 left-1/2 -translate-x-1/2 w-9 h-1 rounded-full bg-white/20 pointer-events-none"></div>
  {/if}
  <!-- Mobile thin top progress bar -->
  {#if isYt || track}
    <div class="md:hidden absolute top-0 left-0 right-0 h-[2px] bg-white/10">
      <div class="h-full bg-[var(--accent)]" style="width: {progressPct}%"></div>
    </div>
  {/if}

  <!-- Left: Track Info (always opens Now Playing) -->
  <div class="flex items-center gap-3 min-w-0 flex-1 md:flex-none md:w-72">
    {#if isYt || track}
      <button
        type="button"
        onclick={() => app.navigate({ name: 'nowPlaying' })}
        class="flex items-center gap-3 min-w-0 flex-1 text-left cursor-pointer group"
      >
        <Artwork
          path={displayArt}
          alt={displayTitle}
          sizeClass="w-11 h-11 md:w-12 md:h-12"
          roundedClass="rounded-lg"
        />
        <div class="min-w-0 flex-1">
          <div class="truncate text-sm font-medium text-text-primary group-hover:underline">
            {displayTitle}
          </div>
          <div class="truncate text-xs text-text-secondary">{displayArtist}</div>
        </div>
      </button>
      {#if !isYt && track}
        <button
          type="button"
          onclick={() => app.toggleFavorite(track.id)}
          class="hidden md:inline-flex p-1.5 rounded-lg cursor-pointer {track.favorite
            ? 'text-rose-400'
            : 'text-text-muted hover:text-white'}"
          title="Favorite"
        >
          <Heart class="w-4 h-4 {track.favorite ? 'fill-current' : ''}" />
        </button>
      {/if}
    {:else}
      <div class="text-xs text-text-muted">No track playing</div>
    {/if}
  </div>

  <!-- Mobile compact transport -->
  {#if isYt || track}
    <div class="flex md:hidden items-center gap-1 shrink-0">
      <button
        type="button"
        onclick={() => (isYt ? youtube.togglePlay() : app.togglePlay())}
        class="w-9 h-9 rounded-full bg-white text-black flex items-center justify-center cursor-pointer"
        title="Play / Pause"
      >
        {#if isPlaying}
          <Pause class="w-4 h-4 fill-current" />
        {:else}
          <Play class="w-4 h-4 fill-current ml-0.5" />
        {/if}
      </button>
      <button
        type="button"
        onclick={() => (isYt ? void youtube.next() : app.next())}
        class="p-2 rounded-lg text-text-secondary hover:text-white cursor-pointer"
        title="Next"
      >
        <SkipForward class="w-4 h-4 fill-current" />
      </button>
    </div>
  {/if}

  <!-- Center: Desktop Transport + Progress -->
  <div class="hidden md:flex flex-1 max-w-xl flex-col items-center gap-1.5">
    <div class="flex items-center gap-3">
      <button
        type="button"
        onclick={() => app.toggleShuffle()}
        class="p-1.5 rounded-lg transition-colors cursor-pointer {app.playback.shuffle
          ? 'text-[var(--accent)]'
          : 'text-text-muted hover:text-white'}"
        title="Shuffle"
      >
        <Shuffle class="w-4 h-4" />
      </button>
      <button
        type="button"
        onclick={() => (isYt ? void youtube.prev() : app.prev())}
        class="p-1.5 rounded-lg text-text-secondary hover:text-white cursor-pointer"
        title="Previous"
      >
        <SkipBack class="w-4 h-4 fill-current" />
      </button>
      <button
        type="button"
        onclick={() => (isYt ? youtube.togglePlay() : app.togglePlay())}
        class="w-9 h-9 rounded-full bg-white text-black flex items-center justify-center hover:scale-105 transition-transform cursor-pointer"
        title="Play / Pause"
      >
        {#if isPlaying}
          <Pause class="w-4 h-4 fill-current" />
        {:else}
          <Play class="w-4 h-4 fill-current ml-0.5" />
        {/if}
      </button>
      <button
        type="button"
        onclick={() => (isYt ? void youtube.next() : app.next())}
        class="p-1.5 rounded-lg text-text-secondary hover:text-white cursor-pointer"
        title="Next"
      >
        <SkipForward class="w-4 h-4 fill-current" />
      </button>
      <button
        type="button"
        onclick={() => app.cycleRepeat()}
        class="p-1.5 rounded-lg transition-colors cursor-pointer {app.playback.repeat !== 'off'
          ? 'text-[var(--accent)]'
          : 'text-text-muted hover:text-white'}"
        title="Repeat: {app.playback.repeat}"
      >
        {#if app.playback.repeat === 'one'}
          <Repeat1 class="w-4 h-4" />
        {:else}
          <Repeat class="w-4 h-4" />
        {/if}
      </button>
    </div>

    <div class="w-full flex items-center gap-2.5 text-[11px] text-text-muted tabular-nums">
      <span class="w-10 text-right">{formatDuration(position)}</span>
      <div class="relative flex-1 h-1.5 bg-white/10 rounded-full overflow-hidden group">
        <div
          class="absolute inset-y-0 left-0 bg-[var(--accent)] rounded-full"
          style="width: {progressPct}%"
        ></div>
        <input
          type="range"
          min="0"
          max={duration || 1}
          value={position}
          oninput={onSeekInput}
          class="absolute inset-0 w-full h-full opacity-0 cursor-pointer"
          aria-label="Seek"
        />
      </div>
      <span class="w-10">{formatDuration(duration)}</span>
    </div>
  </div>

  <!-- Right: Output Badge, Volume, Queue, Mini -->
  <div class="hidden md:flex items-center justify-end gap-2.5 w-72">
    {#if isYt}
      <span class="px-2.5 py-1 rounded-full text-[11px] font-medium border bg-rose-500/15 text-rose-300 border-rose-500/30">
        YouTube
      </span>
    {:else}
      <OutputBadge
        state={app.pipeline.state}
        onclick={() => (app.pipelineOpen = !app.pipelineOpen)}
      />
    {/if}

    <div class="flex items-center gap-1.5">
      <button
        type="button"
        onclick={() => app.toggleMute()}
        class="p-1.5 text-text-secondary hover:text-white cursor-pointer"
        title={app.playback.volume < 0.999
          ? 'Software gain < 100% disables bit-perfect output'
          : 'Mute'}
      >
        {#if app.playback.muted || app.playback.volume === 0}
          <VolumeX class="w-4 h-4" />
        {:else}
          <Volume2 class="w-4 h-4" />
        {/if}
      </button>
      <input
        type="range"
        min="0"
        max="1"
        step="0.01"
        value={app.playback.volume}
        oninput={onVolumeInput}
        title="Volume (100% required for bit-perfect)"
        class="w-20 accent-[var(--accent)] cursor-pointer"
        aria-label="Volume"
      />
    </div>

    <button
      type="button"
      onclick={() => (app.queueOpen = !app.queueOpen)}
      class="p-1.5 rounded-lg transition-colors cursor-pointer {app.queueOpen
        ? 'text-[var(--accent)] bg-white/10'
        : 'text-text-secondary hover:text-white'}"
      title="Queue"
    >
      <ListMusic class="w-4 h-4" />
    </button>

    <button
      type="button"
      onclick={() => app.toggleMiniPlayer()}
      class="p-1.5 rounded-lg text-text-secondary hover:text-white cursor-pointer"
      title="Mini player"
    >
      <Maximize2 class="w-4 h-4" />
    </button>
  </div>
</footer>

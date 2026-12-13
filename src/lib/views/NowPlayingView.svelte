<script lang="ts">
  import {
    ChevronDown,
    Heart,
    ListMusic,
    ListPlus,
    Pause,
    Play,
    Repeat,
    Repeat1,
    Shuffle,
    SkipBack,
    SkipForward,
  } from '@lucide/svelte';
  import { cubicOut } from 'svelte/easing';
  import { fly } from 'svelte/transition';
  import Artwork from '../components/Artwork.svelte';
  import OutputBadge from '../components/OutputBadge.svelte';
  import { app } from '../stores/app.svelte';
  import { youtube } from '../stores/youtube.svelte';
  import { formatDuration, formatFormatBadge, formatSampleRate } from '../utils/format';

  let isYt = $derived(youtube.active && !!youtube.currentTrack);
  let track = $derived(app.playback.track);
  let ytTrack = $derived(youtube.currentTrack);
  let displayArt = $derived(isYt ? ytTrack?.thumbnailUrl : (track?.artworkPath ?? track?.artworkThumbPath));
  let displayTitle = $derived(isYt ? ytTrack?.title : track?.title);
  let displayArtist = $derived(isYt ? ytTrack?.artist : track?.artistName);
  let displayAlbum = $derived(isYt ? (ytTrack?.album || 'YouTube Music') : track?.albumTitle);
  let duration = $derived(isYt ? youtube.durationMs : (app.playback.durationMs || track?.durationMs || 0));
  let position = $derived(isYt ? youtube.positionMs : app.interpolatedPositionMs);
  let seekDraft = $state<number | null>(null);
  let displayPosition = $derived(seekDraft ?? position);
  let isPlaying = $derived(isYt ? !youtube.paused : app.playback.status === 'playing');
  let progressPct = $derived(duration > 0 ? Math.min(100, (displayPosition / duration) * 100) : 0);

  function onSeekInput(e: Event) {
    seekDraft = Number((e.currentTarget as HTMLInputElement).value);
  }

  function onSeekCommit(e: Event) {
    const val = Number((e.currentTarget as HTMLInputElement).value);
    seekDraft = null;
    if (isYt) youtube.seek(val);
    else void app.seek(val);
  }

  function addCurrentToPlaylist() {
    if (isYt && ytTrack) {
      app.playlistPickerTarget = {
        kind: 'youtube',
        youtube: {
          videoId: ytTrack.videoId,
          title: ytTrack.title,
          artist: ytTrack.artist,
          album: ytTrack.album,
          thumbnailUrl: ytTrack.thumbnailUrl,
          durationMs: ytTrack.durationMs,
        },
      };
    } else if (track) {
      app.playlistPickerTarget = {
        kind: 'local',
        trackId: track.id,
        title: track.title,
      };
    }
  }

  let touchStartY = 0;
  let dragY = $state(0);
  let dragging = $state(false);
  let scrollEl: HTMLDivElement | undefined = $state();

  function onTouchStart(e: TouchEvent) {
    if ((e.target as HTMLElement | null)?.tagName === 'INPUT') return;
    if (scrollEl && scrollEl.scrollTop > 0) return;
    touchStartY = e.touches[0].clientY;
    dragging = true;
    dragY = 0;
  }

  function onTouchMove(e: TouchEvent) {
    if (!dragging) return;
    const dy = e.touches[0].clientY - touchStartY;
    if (dy > 0) {
      dragY = dy;
    } else {
      dragY = 0;
    }
  }

  function onTouchEnd() {
    if (!dragging) return;
    dragging = false;
    if (dragY >= 85) {
      dragY = 0;
      app.closeNowPlaying();
    } else {
      dragY = 0;
    }
  }
</script>

<div
  bind:this={scrollEl}
  in:fly={{ y: 260, duration: 300, easing: cubicOut }}
  ontouchstart={onTouchStart}
  ontouchmove={onTouchMove}
  ontouchend={onTouchEnd}
  style="transform: translateY({dragY}px) scale({1 - Math.min(dragY / 1800, 0.06)}); opacity: {Math.max(0.4, 1 - dragY / 500)}; transition: {dragging
    ? 'none'
    : 'transform 280ms cubic-bezier(0.22, 1, 0.36, 1), opacity 240ms ease'};"
  class="relative h-full w-full overflow-y-auto flex flex-col justify-between p-3.5 sm:p-6 md:p-8"
>
  <!-- Mobile drag handle -->
  <div class="md:hidden w-10 h-1 rounded-full bg-white/25 mx-auto mb-2 shrink-0"></div>
  <!-- Dynamic ambient background -->
  <div
    class="pointer-events-none absolute inset-0 dynamic-bg-transition"
    style="background: radial-gradient(circle at 30% 25%, var(--bg-tint-1), transparent 55%), radial-gradient(circle at 75% 75%, var(--bg-tint-2), transparent 60%);"
  ></div>

  <!-- Top Bar -->
  <div class="relative z-10 flex items-center justify-between gap-2 shrink-0">
    <button
      type="button"
      onclick={() => app.closeNowPlaying()}
      class="w-9 h-9 rounded-full liquid-pill flex items-center justify-center text-text-secondary hover:text-white cursor-pointer"
      title="Back"
    >
      <ChevronDown class="w-5 h-5" />
    </button>

    <span class="text-xs font-medium uppercase tracking-widest text-text-muted">Now Playing</span>

    <div class="flex items-center gap-1.5">
      {#if !isYt && track}
        <button
          type="button"
          onclick={() => app.toggleFavorite(track.id)}
          class="w-9 h-9 rounded-full liquid-pill flex items-center justify-center cursor-pointer {track.favorite
            ? 'text-rose-400'
            : 'text-text-secondary hover:text-white'}"
          title="Favorite"
        >
          <Heart class="w-4 h-4 {track.favorite ? 'fill-current' : ''}" />
        </button>
      {/if}
      {#if isYt || track}
        <button
          type="button"
          onclick={addCurrentToPlaylist}
          class="w-9 h-9 rounded-full liquid-pill flex items-center justify-center text-text-secondary hover:text-white cursor-pointer"
          title="Add to Playlist"
        >
          <ListPlus class="w-4 h-4" />
        </button>
      {/if}
      <button
        type="button"
        onclick={() => (app.queueOpen = !app.queueOpen)}
        class="hidden md:flex w-9 h-9 rounded-full liquid-pill items-center justify-center cursor-pointer {app.queueOpen
          ? 'text-[var(--accent)]'
          : 'text-text-secondary hover:text-white'}"
        title="Queue"
      >
        <ListMusic class="w-4 h-4" />
      </button>
    </div>
  </div>

  {#if isYt || track}
    <div class="relative z-10 max-w-4xl w-full mx-auto my-auto grid grid-cols-1 md:grid-cols-2 gap-4 md:gap-10 items-center py-2 md:py-4">
      <!-- Artwork -->
      <div class="flex justify-center">
        {#key isYt ? ytTrack?.videoId : track?.id}
          <div class="transition-transform duration-500">
            <Artwork
              path={displayArt}
              alt={displayTitle ?? 'Album artwork'}
              sizeClass="w-[min(68vw,270px)] h-[min(68vw,270px)] md:w-80 md:h-80"
              roundedClass="rounded-3xl shadow-[0_24px_80px_rgba(0,0,0,0.65)]"
            />
          </div>
        {/key}
      </div>

      <!-- Info + Controls -->
      <div class="space-y-4 md:space-y-6">
        <div class="space-y-1 text-center md:text-left">
          <div class="flex items-center justify-center md:justify-start gap-2">
            {#if isYt}
              <span class="px-2.5 py-0.5 rounded-full text-[11px] font-medium border bg-rose-500/15 text-rose-300 border-rose-500/30">
                YouTube Music
              </span>
            {:else if track}
              <OutputBadge
                state={app.pipeline.state}
                onclick={() => (app.pipelineOpen = true)}
              />
              <span class="px-2.5 py-0.5 rounded-full text-[11px] font-mono bg-white/8 border border-white/12 text-text-primary">
                {formatFormatBadge(track.codec, track.sampleRate, track.bitDepth)}
              </span>
            {/if}
          </div>
          <h1 class="text-2xl sm:text-3xl font-bold tracking-tight text-white line-clamp-2">{displayTitle}</h1>
          <p class="text-sm sm:text-base text-text-secondary truncate">{displayArtist}</p>
          {#if displayAlbum}
            <p class="text-xs text-text-muted truncate">{displayAlbum}</p>
          {/if}
        </div>

        <!-- Interactive Progress Slider -->
        <div class="space-y-1.5">
          <div class="relative h-2 bg-white/12 rounded-full overflow-hidden group">
            <div
              class="absolute inset-y-0 left-0 bg-[var(--accent)] rounded-full"
              style="width: {progressPct}%"
            ></div>
            <input
              type="range"
              min="0"
              max={duration || 1}
              value={displayPosition}
              oninput={onSeekInput}
              onchange={onSeekCommit}
              class="absolute inset-0 w-full h-full opacity-0 cursor-pointer"
              aria-label="Seek"
            />
          </div>
          <div class="flex items-center justify-between text-[11px] text-text-muted tabular-nums">
            <span>{formatDuration(displayPosition)}</span>
            <span>{formatDuration(duration)}</span>
          </div>
        </div>

        <!-- Tactile Transport Controls -->
        <div class="flex items-center justify-center md:justify-start gap-4 sm:gap-5">
          <button
            type="button"
            onclick={() => app.toggleShuffle()}
            class="p-2 rounded-full transition-colors cursor-pointer {app.playback.shuffle
              ? 'text-[var(--accent)] bg-white/10'
              : 'text-text-muted hover:text-white'}"
            title="Shuffle"
          >
            <Shuffle class="w-4 h-4" />
          </button>

          <button
            type="button"
            onclick={() => void app.prev()}
            class="p-2.5 rounded-full bg-white/6 hover:bg-white/12 text-text-primary cursor-pointer"
            title="Previous"
          >
            <SkipBack class="w-5 h-5 fill-current" />
          </button>

          <button
            type="button"
            onclick={() => (isYt ? youtube.togglePlay() : app.togglePlay())}
            class="w-16 h-16 rounded-full bg-white text-black flex items-center justify-center hover:scale-105 active:scale-95 transition-transform shadow-xl cursor-pointer"
            title="Play / Pause"
          >
            {#if isPlaying}
              <Pause class="w-7 h-7 fill-current" />
            {:else}
              <Play class="w-7 h-7 fill-current ml-0.5" />
            {/if}
          </button>

          <button
            type="button"
            onclick={() => void app.next()}
            class="p-2.5 rounded-full bg-white/6 hover:bg-white/12 text-text-primary cursor-pointer"
            title="Next"
          >
            <SkipForward class="w-5 h-5 fill-current" />
          </button>

          <button
            type="button"
            onclick={() => app.cycleRepeat()}
            class="p-2 rounded-full transition-colors cursor-pointer {app.playback.repeat !== 'off'
              ? 'text-[var(--accent)] bg-white/10'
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

        <!-- Output Pill -->
        <div class="p-3 rounded-2xl bg-bg-surface/70 backdrop-blur-md border border-border-subtle text-xs space-y-0.5 text-center md:text-left">
          <div class="text-text-muted text-[11px]">Output Device</div>
          {#if isYt}
            <div class="text-text-primary font-medium">YouTube Official Stream</div>
          {:else}
            <div class="text-text-primary font-medium">
              {app.pipeline.deviceName ?? 'Default Audio Endpoint'}
            </div>
            {#if app.pipeline.output}
              <div class="text-text-secondary">
                {app.pipeline.shareMode?.toUpperCase()} · {formatSampleRate(
                  app.pipeline.output.sampleRate,
                )} · {app.pipeline.output.validBits}/{app.pipeline.output.containerBits}-bit {app.pipeline.output.sampleType.toUpperCase()}
              </div>
            {/if}
          {/if}
        </div>
      </div>
    </div>
  {:else}
    <div class="relative z-10 my-auto text-center text-sm text-text-muted">Select a track to start listening</div>
  {/if}

  <div class="h-1 shrink-0"></div>
</div>

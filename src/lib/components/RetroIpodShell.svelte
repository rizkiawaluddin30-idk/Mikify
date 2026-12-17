<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { invoke, artworkUrl } from '../services/ipc';
  import { app } from '../stores/app.svelte';
  import { youtube, type YoutubeTrack } from '../stores/youtube.svelte';
  import type { Album, Artist, Playlist, PlaylistItem, Track } from '../types/ipc';
  import { formatDuration } from '../utils/format';
  import SettingsView from '../views/SettingsView.svelte';

  type ScreenId =
    | 'menu'
    | 'coverFlow'
    | 'nowPlaying'
    | 'youtube'
    | 'albumDetail'
    | 'artists'
    | 'artistDetail'
    | 'tracks'
    | 'playlists'
    | 'playlistDetail'
    | 'favorites'
    | 'settings';

  interface NavFrame {
    screen: ScreenId;
    title: string;
    selectedIndex: number;
    data?: unknown;
  }

  let stack = $state<NavFrame[]>([{ screen: 'menu', title: 'Mikify', selectedIndex: 0 }]);
  let current = $derived(stack[stack.length - 1]);

  let ytQuery = $state('');
  let albums = $state<Album[]>([]);
  let artists = $state<Artist[]>([]);
  let allTracks = $state<Track[]>([]);
  let playlists = $state<Playlist[]>([]);
  let favorites = $state<Track[]>([]);

  let albumTracks = $state<Track[]>([]);
  let artistAlbums = $state<Album[]>([]);
  let playlistItems = $state<PlaylistItem[]>([]);
  let loadingList = $state(false);

  const rootMenu = [
    { label: 'Cover Flow', screen: 'coverFlow' as ScreenId },
    { label: 'Now Playing', screen: 'nowPlaying' as ScreenId },
    { label: 'YouTube Music', screen: 'youtube' as ScreenId },
    { label: 'Artists', screen: 'artists' as ScreenId },
    { label: 'Tracks', screen: 'tracks' as ScreenId },
    { label: 'Playlists', screen: 'playlists' as ScreenId },
    { label: 'Favorites', screen: 'favorites' as ScreenId },
    { label: 'Settings', screen: 'settings' as ScreenId },
  ];

  let isYt = $derived(youtube.active);
  let isPlaying = $derived(isYt ? !youtube.paused : app.playback.status === 'playing');
  let activeTitle = $derived(
    isYt ? youtube.currentTrack?.title ?? 'No Track' : app.playback.track?.title ?? 'No Track'
  );
  let activeArtist = $derived(
    isYt ? youtube.currentTrack?.artist ?? 'YouTube Music' : app.playback.track?.artistName ?? 'Local Audio'
  );
  let activeArt = $derived.by(() => {
    if (isYt) return youtube.currentTrack?.thumbnailUrl ?? null;
    return artworkUrl(app.playback.track?.artworkThumbPath ?? app.playback.track?.artworkPath);
  });
  let posMs = $derived(isYt ? youtube.positionMs : app.interpolatedPositionMs);
  let durMs = $derived(isYt ? youtube.durationMs : app.playback.track?.durationMs ?? 0);
  let progressPct = $derived(durMs > 0 ? Math.min(100, Math.max(0, (posMs / durMs) * 100)) : 0);

  async function loadAllLocal() {
    try {
      const [al, ar, tr, pl, fav] = await Promise.all([
        invoke('get_albums', { sort: 'title' }),
        invoke('get_artists', {}),
        invoke('get_tracks', { query: { limit: 500, offset: 0, sort: 'title' } }),
        invoke('get_playlists'),
        invoke('get_favorites'),
      ]);
      albums = al;
      artists = ar;
      allTracks = tr.items;
      playlists = pl;
      favorites = fav;
    } catch {
      // Keep existing state on transient error
    }
  }

  function pushScreen(screen: ScreenId, title: string, data?: unknown) {
    stack = [...stack, { screen, title, selectedIndex: 0, data }];
  }

  function popScreen(): boolean {
    if (stack.length > 1) {
      const leaving = current.screen;
      stack = stack.slice(0, -1);
      if (leaving === 'settings') {
        void loadAllLocal();
      }
      return true;
    }
    return false;
  }

  function setSelectedIndex(idx: number, max: number, clampOnly = false) {
    if (max <= 0) return;
    const nextIdx = clampOnly
      ? Math.max(0, Math.min(max - 1, idx))
      : ((idx % max) + max) % max;
    stack = stack.map((f, i) => (i === stack.length - 1 ? { ...f, selectedIndex: nextIdx } : f));
    if (current.screen !== 'coverFlow') {
      requestAnimationFrame(() => {
        document.getElementById(`ipod-row-${nextIdx}`)?.scrollIntoView({ block: 'nearest' });
      });
    }
  }

  async function openAlbum(album: Album) {
    loadingList = true;
    pushScreen('albumDetail', album.title || 'Album', album);
    try {
      const detail = await invoke('get_album', { id: album.id });
      albumTracks = detail.tracks;
    } catch {
      albumTracks = [];
    } finally {
      loadingList = false;
    }
  }

  async function openArtist(artist: Artist) {
    loadingList = true;
    pushScreen('artistDetail', artist.name || 'Artist', artist);
    try {
      const detail = await invoke('get_artist', { id: artist.id });
      artistAlbums = detail.albums;
    } catch {
      artistAlbums = [];
    } finally {
      loadingList = false;
    }
  }

  async function openPlaylist(pl: Playlist) {
    loadingList = true;
    pushScreen('playlistDetail', pl.name || 'Playlist', pl);
    try {
      playlistItems = await invoke('get_playlist_items', { id: pl.id });
    } catch {
      playlistItems = [];
    } finally {
      loadingList = false;
    }
  }

  function getListItems(): any[] {
    switch (current.screen) {
      case 'menu':
        return rootMenu;
      case 'coverFlow':
        return albums;
      case 'albumDetail':
        return albumTracks;
      case 'artists':
        return artists;
      case 'artistDetail':
        return artistAlbums;
      case 'tracks':
        return allTracks;
      case 'playlists':
        return playlists;
      case 'playlistDetail':
        return playlistItems;
      case 'favorites':
        return favorites;
      case 'youtube':
        return youtube.results.length > 0 ? youtube.results : youtube.history;
      default:
        return [];
    }
  }

  function itemLabel(item: any): string {
    if (current.screen === 'playlistDetail') {
      const pi = item as PlaylistItem;
      return pi.sourceType === 'youtube' ? pi.youtube?.title ?? 'YouTube Track' : pi.track?.title ?? 'Track';
    }
    return item.title || item.name || item.label || 'Unknown';
  }

  function activateItem(idx: number) {
    const items = getListItems();
    const item = items[idx];
    if (!item) return;

    switch (current.screen) {
      case 'menu':
        if (item.screen === 'coverFlow' || item.screen === 'tracks' || item.screen === 'artists' || item.screen === 'playlists' || item.screen === 'favorites') {
          void loadAllLocal();
        }
        pushScreen(item.screen, item.label);
        break;
      case 'coverFlow':
        void openAlbum(item as Album);
        break;
      case 'albumDetail':
        void app.playTrack((item as Track).id, albumTracks.map((t) => t.id));
        pushScreen('nowPlaying', 'Now Playing');
        break;
      case 'tracks':
        void app.playTrack((item as Track).id, allTracks.map((t) => t.id));
        pushScreen('nowPlaying', 'Now Playing');
        break;
      case 'favorites':
        void app.playTrack((item as Track).id, favorites.map((t) => t.id));
        pushScreen('nowPlaying', 'Now Playing');
        break;
      case 'artists':
        void openArtist(item as Artist);
        break;
      case 'artistDetail':
        void openAlbum(item as Album);
        break;
      case 'playlists':
        void openPlaylist(item as Playlist);
        break;
      case 'playlistDetail': {
        const pi = item as PlaylistItem;
        if (pi.sourceType === 'youtube' && pi.youtube) {
          youtube.playTrack({
            videoId: pi.youtube.videoId,
            title: pi.youtube.title,
            artist: pi.youtube.artist,
            album: pi.youtube.album,
            durationMs: pi.youtube.durationMs,
            durationText: '',
            thumbnailUrl: pi.youtube.thumbnailUrl,
          });
        } else if (pi.track) {
          void app.playTrack(pi.track.id);
        }
        pushScreen('nowPlaying', 'Now Playing');
        break;
      }
      case 'youtube':
        youtube.playTrack(item as YoutubeTrack, items as YoutubeTrack[]);
        pushScreen('nowPlaying', 'Now Playing');
        break;
    }
  }

  function handleTogglePlay() {
    if (wheelDragged) return;
    if (isYt) youtube.togglePlay();
    else app.togglePlay();
  }

  function handleNext() {
    if (wheelDragged) return;
    if (current.screen === 'coverFlow') {
      setSelectedIndex(current.selectedIndex + 1, albums.length, true);
    } else {
      void app.next();
    }
  }

  function handlePrev() {
    if (wheelDragged) return;
    if (current.screen === 'coverFlow') {
      setSelectedIndex(current.selectedIndex - 1, albums.length, true);
    } else {
      void app.prev();
    }
  }

  function handleMenuClick() {
    if (wheelDragged) return;
    popScreen();
  }

  // ── Circular Click Wheel Gesture ──
  let wheelEl: HTMLDivElement | undefined = $state();
  let wheelActive = false;
  let wheelDragged = false;
  let lastAngle = 0;
  let accumAngle = 0;
  const STEP_RAD = 0.42;

  function onWheelPointerDown(e: PointerEvent) {
    if (!wheelEl) return;
    const rect = wheelEl.getBoundingClientRect();
    const cx = rect.left + rect.width / 2;
    const cy = rect.top + rect.height / 2;
    const dx = e.clientX - cx;
    const dy = e.clientY - cy;
    const r = Math.hypot(dx, dy);
    const radius = rect.width / 2;
    if (r < radius * 0.36) return; // Center select button
    wheelActive = true;
    wheelDragged = false;
    lastAngle = Math.atan2(dy, dx);
    accumAngle = 0;
  }

  function onWheelPointerMove(e: PointerEvent) {
    if (!wheelActive || !wheelEl) return;
    const rect = wheelEl.getBoundingClientRect();
    const cx = rect.left + rect.width / 2;
    const cy = rect.top + rect.height / 2;
    const angle = Math.atan2(e.clientY - cy, e.clientX - cx);
    let delta = angle - lastAngle;
    if (delta > Math.PI) delta -= Math.PI * 2;
    if (delta < -Math.PI) delta += Math.PI * 2;
    lastAngle = angle;
    accumAngle += delta;

    while (Math.abs(accumAngle) >= STEP_RAD) {
      const step = accumAngle > 0 ? 1 : -1;
      accumAngle -= step * STEP_RAD;
      wheelDragged = true;
      try {
        navigator.vibrate?.(5);
      } catch {
        // ignore
      }
      if (current.screen === 'nowPlaying') {
        const nextVol = Math.min(1, Math.max(0, app.playback.volume + step * 0.04));
        void app.setVolume(nextVol);
      } else {
        const items = getListItems();
        setSelectedIndex(
          current.selectedIndex + step,
          items.length,
          current.screen === 'coverFlow'
        );
      }
    }
  }

  function onWheelPointerUp() {
    wheelActive = false;
    setTimeout(() => {
      wheelDragged = false;
    }, 30);
  }

  // ── Cover Flow Swipe ──
  let cfStartX = 0;
  function onCfPointerDown(e: PointerEvent) {
    cfStartX = e.clientX;
  }
  function onCfPointerUp(e: PointerEvent) {
    const dx = e.clientX - cfStartX;
    if (Math.abs(dx) > 35 && albums.length > 0) {
      setSelectedIndex(current.selectedIndex + (dx < 0 ? 1 : -1), albums.length, true);
    }
  }

  onMount(() => {
    (window as any).__mikifyRetroBack = popScreen;
    void loadAllLocal();
  });

  onDestroy(() => {
    if ((window as any).__mikifyRetroBack === popScreen) {
      (window as any).__mikifyRetroBack = undefined;
    }
  });
</script>

<!-- Fullscreen Adaptive Anodized Silver iPod Classic Chassis -->
<div
  class="h-screen w-screen flex flex-col justify-between px-[clamp(14px,4.5vw,28px)] py-[clamp(18px,4vh,36px)] select-none overflow-hidden"
  style="background: linear-gradient(145deg, #F0F1F4 0%, #D9DCE1 45%, #C4C8CF 100%);"
>
  <!-- Framed LCD Screen -->
  <div class="w-full flex-1 min-h-0 max-h-[47vh] bg-[#111318] rounded-[14px] p-2.5 shadow-[inset_0_2px_10px_rgba(0,0,0,0.85)]">
    <div class="w-full h-full bg-[#F8FAFC] text-[#0F172A] rounded-[8px] overflow-hidden flex flex-col font-mono">
      <!-- LCD Status Bar -->
      <div class="h-6 px-2.5 bg-gradient-to-b from-[#E2E8F0] to-[#CBD5E1] border-b border-[#94A3B8] flex items-center justify-between text-[11px] font-bold shrink-0">
        <span class="truncate">{current.title}</span>
        <div class="flex items-center gap-2 shrink-0">
          <span>{isPlaying ? '▶' : '❚❚'}</span>
          <span class="inline-block w-4 h-2.5 border border-[#334155] rounded-[2px] p-[1px]">
            <span class="block h-full w-3/4 bg-[#16A34A]"></span>
          </span>
        </div>
      </div>

      <!-- LCD Content -->
      <div class="flex-1 overflow-hidden flex min-h-0">
        {#if current.screen === 'menu'}
          <div class="w-1/2 h-full border-r border-[#CBD5E1] overflow-y-auto py-1">
            {#each rootMenu as item, i}
              <button
                id="ipod-row-{i}"
                type="button"
                onclick={() => { setSelectedIndex(i, rootMenu.length); activateItem(i); }}
                class="w-full px-2.5 py-1 text-left text-[11px] flex items-center justify-between {current.selectedIndex === i ? 'bg-gradient-to-b from-[#3B82F6] to-[#1D4ED8] text-white font-bold' : 'text-[#0F172A]'}"
              >
                <span class="truncate">{item.label}</span>
                <span>›</span>
              </button>
            {/each}
          </div>
          <div class="w-1/2 h-full bg-[#F1F5F9] flex flex-col items-center justify-center p-2 text-center">
            {#if activeArt}
              <img src={activeArt} alt="Art" class="w-24 h-24 rounded shadow object-cover mb-1.5" />
            {:else}
              <div class="w-24 h-24 rounded bg-[#CBD5E1] flex items-center justify-center text-2xl text-[#64748B] mb-1.5">♫</div>
            {/if}
            <div class="text-[10px] font-bold truncate w-full">{activeTitle}</div>
            <div class="text-[9px] text-[#64748B] truncate w-full">{activeArtist}</div>
          </div>
        {:else if current.screen === 'coverFlow'}
          <!-- 3D Cover Flow (Classic White) -->
          <div
            class="w-full h-full bg-gradient-to-b from-white via-white to-[#F1F5F9] text-[#0F172A] flex flex-col justify-between p-2.5 overflow-hidden touch-pan-y"
            onpointerdown={onCfPointerDown}
            onpointerup={onCfPointerUp}
          >
            {#if albums.length === 0}
              <div class="m-auto text-center text-[11px] text-[#64748B]">
                No local albums found.<br />Open Settings to add music folders.
              </div>
            {:else}
              <div class="relative flex-1 flex items-center justify-center" style="perspective: 700px;">
                {#each albums as album, i}
                  {@const offset = i - current.selectedIndex}
                  {#if Math.abs(offset) <= 3}
                    {@const art = artworkUrl(album.artworkThumbPath ?? album.artworkPath)}
                    <button
                      type="button"
                      onclick={() => {
                        if (offset === 0) void openAlbum(album);
                        else setSelectedIndex(i, albums.length, true);
                      }}
                      class="absolute flex flex-col items-center transition-all duration-300 ease-out"
                      style="
                        z-index: {20 - Math.abs(offset)};
                        transform: translateX({offset * 52}%) translateZ({offset === 0 ? 40 : -40 - Math.abs(offset) * 18}px) rotateY({offset === 0 ? 0 : offset > 0 ? -52 : 52}deg) scale({offset === 0 ? 1 : 0.82});
                        opacity: {Math.abs(offset) === 3 ? 0.45 : 1};
                      "
                    >
                      <div class="w-24 h-24 rounded-[4px] overflow-hidden shadow-[0_10px_20px_rgba(15,23,42,0.22)] border border-[#CBD5E1] bg-white">
                        {#if art}
                          <img src={art} alt={album.title} class="w-full h-full object-cover" />
                        {:else}
                          <div class="w-full h-full bg-[#E2E8F0] flex items-center justify-center text-2xl text-[#64748B]">♫</div>
                        {/if}
                      </div>
                      <!-- Glossy Reflection & Floor Shadow -->
                      <div class="relative w-24 h-7 overflow-hidden pointer-events-none mt-[1px]">
                        <div class="w-24 h-24 scale-y-[-1] opacity-35">
                          {#if art}
                            <img src={art} alt="" class="w-full h-full object-cover" />
                          {:else}
                            <div class="w-full h-full bg-[#CBD5E1]"></div>
                          {/if}
                        </div>
                        <div class="absolute inset-0 bg-gradient-to-b from-white/35 via-white/85 to-white"></div>
                      </div>
                    </button>
                  {/if}
                {/each}
              </div>
              {@const activeAlbum = albums[current.selectedIndex]}
              <div class="text-center pt-0.5 shrink-0 relative z-30">
                <div class="text-[11px] font-bold text-[#0F172A] truncate">{activeAlbum?.title ?? ''}</div>
                <div class="text-[10px] text-[#334155] truncate">
                  {activeAlbum?.artistName ?? ''} · {current.selectedIndex + 1}/{albums.length}
                </div>
              </div>
            {/if}
          </div>
        {:else if current.screen === 'nowPlaying'}
          <div class="w-full h-full p-3 flex flex-col justify-between bg-white">
            <div class="flex gap-3 items-center">
              {#if activeArt}
                <img src={activeArt} alt="Art" class="w-20 h-20 rounded shadow object-cover shrink-0" />
              {:else}
                <div class="w-20 h-20 rounded bg-[#E2E8F0] flex items-center justify-center text-2xl text-[#64748B] shrink-0">♫</div>
              {/if}
              <div class="min-w-0 flex-1">
                <div class="inline-block px-1.5 py-0.5 rounded text-[9px] font-bold bg-[#0F172A] text-white mb-1">
                  {isYt ? 'YT' : 'LOCAL'}
                </div>
                <div class="text-[12px] font-bold truncate">{activeTitle}</div>
                <div class="text-[10px] text-[#475569] truncate">{activeArtist}</div>
              </div>
            </div>
            <div>
              <div class="w-full h-2.5 bg-[#E2E8F0] rounded-full overflow-hidden border border-[#CBD5E1]">
                <div class="h-full bg-gradient-to-r from-[#3B82F6] to-[#1D4ED8]" style="width: {progressPct}%"></div>
              </div>
              <div class="flex justify-between text-[9px] text-[#475569] mt-1">
                <span>{formatDuration(posMs)}</span>
                <span>-{formatDuration(Math.max(0, durMs - posMs))}</span>
              </div>
            </div>
          </div>
        {:else if current.screen === 'youtube'}
          <div class="w-full h-full flex flex-col">
            <form
              onsubmit={(e) => { e.preventDefault(); if (ytQuery.trim()) youtube.search(ytQuery.trim()); }}
              class="p-1.5 border-b border-[#CBD5E1] flex gap-1 bg-[#F1F5F9]"
            >
              <input
                type="text"
                bind:value={ytQuery}
                placeholder="Search YouTube..."
                class="flex-1 px-2 py-0.5 text-[11px] bg-white border border-[#94A3B8] rounded outline-none"
              />
              <button type="submit" class="px-2 py-0.5 text-[10px] bg-[#2563EB] text-white rounded font-bold">Go</button>
            </form>
            <div class="flex-1 overflow-y-auto py-0.5">
              {#if youtube.searching}
                <div class="p-3 text-center text-[11px] text-[#64748B]">Searching...</div>
              {:else}
                {#each getListItems() as item, i}
                  <button
                    id="ipod-row-{i}"
                    type="button"
                    onclick={() => { setSelectedIndex(i, getListItems().length); activateItem(i); }}
                    class="w-full px-2 py-1 text-left text-[11px] flex items-center justify-between {current.selectedIndex === i ? 'bg-gradient-to-b from-[#3B82F6] to-[#1D4ED8] text-white font-bold' : 'text-[#0F172A]'}"
                  >
                    <span class="truncate">{item.title} — {item.artist}</span>
                    <span>›</span>
                  </button>
                {/each}
              {/if}
            </div>
          </div>
        {:else}
          <div class="w-full h-full overflow-y-auto py-0.5">
            {#if loadingList}
              <div class="p-3 text-center text-[11px] text-[#64748B]">Loading...</div>
            {:else if getListItems().length === 0}
              <div class="p-3 text-center text-[11px] text-[#64748B]">Empty</div>
            {:else}
              {#each getListItems() as item, i}
                <button
                  id="ipod-row-{i}"
                  type="button"
                  onclick={() => { setSelectedIndex(i, getListItems().length); activateItem(i); }}
                  class="w-full px-2.5 py-1 text-left text-[11px] flex items-center justify-between {current.selectedIndex === i ? 'bg-gradient-to-b from-[#3B82F6] to-[#1D4ED8] text-white font-bold' : 'text-[#0F172A]'}"
                >
                  <span class="truncate">{itemLabel(item)}</span>
                  <span>›</span>
                </button>
              {/each}
            {/if}
          </div>
        {/if}
      </div>
    </div>
  </div>

  <!-- Adaptive White Click Wheel with Circular Touch Rotation -->
  <div class="flex-1 flex items-center justify-center min-h-0">
    <div
      bind:this={wheelEl}
      onpointerdown={onWheelPointerDown}
      onpointermove={onWheelPointerMove}
      onpointerup={onWheelPointerUp}
      onpointercancel={onWheelPointerUp}
      class="relative w-[clamp(210px,64vw,290px)] h-[clamp(210px,64vw,290px)] rounded-full bg-[#FFFFFF] shadow-[0_10px_28px_rgba(0,0,0,0.22),inset_0_1px_2px_rgba(255,255,255,0.9)] border border-[#D1D5DB] flex items-center justify-center touch-none"
    >
      <button
        type="button"
        onclick={handleMenuClick}
        class="absolute top-[7%] left-1/2 -translate-x-1/2 px-3 py-1.5 text-[12px] font-bold tracking-widest text-[#7A7F87] active:text-[#111827]"
      >
        MENU
      </button>

      <button
        type="button"
        onclick={handlePrev}
        aria-label="Previous"
        class="absolute left-[7%] top-1/2 -translate-y-1/2 p-2.5 text-[15px] font-bold text-[#7A7F87] active:text-[#111827]"
      >
        ⏮
      </button>

      <button
        type="button"
        onclick={handleNext}
        aria-label="Next"
        class="absolute right-[7%] top-1/2 -translate-y-1/2 p-2.5 text-[15px] font-bold text-[#7A7F87] active:text-[#111827]"
      >
        ⏭
      </button>

      <button
        type="button"
        onclick={handleTogglePlay}
        aria-label="Play/Pause"
        class="absolute bottom-[7%] left-1/2 -translate-x-1/2 px-3 py-1.5 text-[14px] font-bold text-[#7A7F87] active:text-[#111827]"
      >
        ⏯
      </button>

      <button
        type="button"
        onclick={() => activateItem(current.selectedIndex)}
        aria-label="Select"
        class="w-[35%] h-[35%] rounded-full border border-[#B8BDC4] shadow-[inset_0_2px_4px_rgba(255,255,255,0.9),0_2px_6px_rgba(0,0,0,0.12)] active:scale-95 transition-transform"
        style="background: linear-gradient(145deg, #E5E7EB 0%, #CFD3D9 100%);"
      ></button>
    </div>
  </div>
</div>

<!-- Full Settings Overlay Sheet -->
{#if current.screen === 'settings'}
  <div class="fixed inset-0 z-50 bg-bg-base text-text-primary flex flex-col">
    <div class="h-12 px-4 border-b border-border-subtle flex items-center justify-between shrink-0 bg-bg-surface">
      <button
        type="button"
        onclick={popScreen}
        class="text-xs font-semibold text-text-primary px-2.5 py-1.5 rounded-lg bg-bg-elevated border border-border-subtle"
      >
        ← Back to iPod
      </button>
      <span class="text-xs font-bold tracking-wider uppercase text-text-secondary">Settings</span>
    </div>
    <div class="flex-1 overflow-y-auto">
      <SettingsView />
    </div>
  </div>
{/if}

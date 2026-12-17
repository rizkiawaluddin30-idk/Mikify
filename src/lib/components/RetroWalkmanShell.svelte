<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { invoke, artworkUrl } from '../services/ipc';
  import { app } from '../stores/app.svelte';
  import { youtube, type YoutubeTrack } from '../stores/youtube.svelte';
  import type { Album, Playlist, PlaylistItem, Track } from '../types/ipc';
  import { formatDuration } from '../utils/format';
  import SettingsView from '../views/SettingsView.svelte';

  let mode = $state<'deck' | 'tapes'>('deck');
  let tapeTab = $state<'youtube' | 'albums' | 'tracks' | 'playlists' | 'settings'>('youtube');
  let ytQuery = $state('');
  let localTracks = $state<Track[]>([]);
  let albums = $state<Album[]>([]);
  let playlists = $state<Playlist[]>([]);
  let selectedPlaylist = $state<Playlist | null>(null);
  let playlistItems = $state<PlaylistItem[]>([]);

  let isYt = $derived(youtube.active);
  let isPlaying = $derived(isYt ? !youtube.paused : app.playback.status === 'playing');
  let activeTitle = $derived(
    isYt ? youtube.currentTrack?.title ?? 'NO CASSETTE LOADED' : app.playback.track?.title ?? 'NO CASSETTE LOADED'
  );
  let activeArtist = $derived(
    isYt ? youtube.currentTrack?.artist ?? 'YOUTUBE STREAM' : app.playback.track?.artistName ?? 'LOCAL AUDIO'
  );
  let activeArt = $derived.by(() => {
    if (isYt) return youtube.currentTrack?.thumbnailUrl ?? null;
    return artworkUrl(app.playback.track?.artworkThumbPath ?? app.playback.track?.artworkPath);
  });
  let posMs = $derived(isYt ? youtube.positionMs : app.interpolatedPositionMs);
  let durMs = $derived(isYt ? youtube.durationMs : app.playback.track?.durationMs ?? 0);
  let progressPct = $derived(durMs > 0 ? Math.min(100, Math.max(0, (posMs / durMs) * 100)) : 0);

  async function loadLocalLibrary() {
    try {
      const [tr, al, pl] = await Promise.all([
        invoke('get_tracks', { query: { limit: 500, offset: 0, sort: 'title' } }),
        invoke('get_albums', { sort: 'title' }),
        invoke('get_playlists'),
      ]);
      localTracks = tr.items;
      albums = al;
      playlists = pl;
    } catch {
      // Keep existing state
    }
  }

  async function openAlbum(album: Album) {
    try {
      const detail = await invoke('get_album', { id: album.id });
      if (detail.tracks.length > 0) {
        void app.playTrack(detail.tracks[0].id, detail.tracks.map((t) => t.id));
        mode = 'deck';
      }
    } catch {
      // ignore
    }
  }

  async function openPlaylist(pl: Playlist) {
    selectedPlaylist = pl;
    try {
      playlistItems = await invoke('get_playlist_items', { id: pl.id });
    } catch {
      playlistItems = [];
    }
  }

  function handleBack(): boolean {
    if (mode === 'tapes') {
      if (tapeTab === 'playlists' && selectedPlaylist) {
        selectedPlaylist = null;
        return true;
      }
      if (tapeTab === 'settings') {
        void loadLocalLibrary();
      }
      mode = 'deck';
      return true;
    }
    return false;
  }

  function handleTogglePlay() {
    if (isYt) youtube.togglePlay();
    else app.togglePlay();
  }

  onMount(() => {
    (window as any).__mikifyRetroBack = handleBack;
    void loadLocalLibrary();
  });

  onDestroy(() => {
    if ((window as any).__mikifyRetroBack === handleBack) {
      (window as any).__mikifyRetroBack = undefined;
    }
  });
</script>

<!-- Fullscreen Landscape Walkman Chassis (Black · Silver · Gold) -->
<div class="h-screen w-screen bg-[#08090C] p-2.5 flex items-center justify-center select-none overflow-hidden font-mono">
  <div
    class="w-full h-full rounded-[20px] border border-[#3E434C] shadow-[0_20px_50px_rgba(0,0,0,0.9),inset_0_1px_1px_rgba(255,255,255,0.12)] flex flex-col justify-between p-3"
    style="background: linear-gradient(160deg, #1E2128 0%, #121419 55%, #0B0D10 100%);"
  >
    <!-- Top Gold-Trimmed Header -->
    <div class="flex items-center justify-between border-b border-[#D4AF37]/40 pb-1.5 px-1">
      <div class="flex items-center gap-2.5">
        <span class="text-[12px] font-bold tracking-[0.25em] text-[#E5E7EB]">MIKIFY</span>
        <span class="px-2 py-0.5 text-[9px] tracking-widest border border-[#D4AF37]/60 text-[#D4AF37] rounded">
          STEREO CASSETTE
        </span>
      </div>
      <div class="flex items-center gap-2">
        <span class="text-[10px] tracking-wider text-[#D4AF37]">
          {isYt ? 'YT STREAM' : 'LOCAL DECK'}
        </span>
        <button
          type="button"
          onclick={() => {
            if (mode === 'tapes' && tapeTab === 'settings') void loadLocalLibrary();
            mode = mode === 'deck' ? 'tapes' : 'deck';
          }}
          class="px-3 py-1 rounded text-[10px] font-bold tracking-wider border border-[#9CA3AF]/40 bg-[#1F242D] text-[#E5E7EB] active:scale-95 transition-transform"
        >
          {mode === 'deck' ? '⏏ EJECT / TAPES' : '◀ BACK TO DECK'}
        </button>
      </div>
    </div>

    <!-- Main Body -->
    {#if mode === 'deck'}
      <div class="flex-1 grid grid-cols-12 gap-3 py-2 min-h-0">
        <!-- Left: Cassette Window -->
        <div class="col-span-7 bg-[#0B0C10] rounded-[14px] border border-[#2C313A] p-3 flex flex-col justify-between shadow-inner">
          <div class="flex items-center gap-3 bg-[#151820] border border-[#D4AF37]/30 rounded-lg p-2">
            {#if activeArt}
              <img src={activeArt} alt="Art" class="w-12 h-12 rounded object-cover border border-[#D4AF37]/40 shrink-0" />
            {:else}
              <div class="w-12 h-12 rounded bg-[#1E222B] flex items-center justify-center text-[#D4AF37] text-lg shrink-0">♫</div>
            {/if}
            <div class="min-w-0 flex-1">
              <div class="text-[9px] tracking-widest text-[#D4AF37]">SIDE A · HIGH BIAS</div>
              <div class="text-[13px] font-bold text-[#F3F4F6] truncate">{activeTitle}</div>
              <div class="text-[11px] text-[#9CA3AF] truncate">{activeArtist}</div>
            </div>
          </div>

          <div class="flex items-center justify-around py-2">
            <div
              class="w-16 h-16 rounded-full border-4 border-[#D4AF37] bg-[#161920] flex items-center justify-center shadow-[0_0_15px_rgba(212,175,55,0.2)]"
              style={isPlaying ? 'animation: reel-spin 2.4s linear infinite;' : ''}
            >
              <div class="w-5 h-5 rounded-full bg-[#2A2F3A] border border-[#9CA3AF]"></div>
            </div>
            <div class="h-1 flex-1 mx-4 bg-[#262A34] rounded overflow-hidden">
              <div class="h-full bg-[#D4AF37]" style="width: {progressPct}%"></div>
            </div>
            <div
              class="w-16 h-16 rounded-full border-4 border-[#D4AF37] bg-[#161920] flex items-center justify-center shadow-[0_0_15px_rgba(212,175,55,0.2)]"
              style={isPlaying ? 'animation: reel-spin 2.4s linear infinite;' : ''}
            >
              <div class="w-5 h-5 rounded-full bg-[#2A2F3A] border border-[#9CA3AF]"></div>
            </div>
          </div>
        </div>

        <!-- Right: Digital LCD Counter & Mode Keys -->
        <div class="col-span-5 flex flex-col justify-between gap-2">
          <div class="flex-1 bg-[#090B0E] rounded-[12px] border border-[#2C313A] p-3 flex flex-col justify-between">
            <div class="flex items-center justify-between text-[10px] text-[#D4AF37]">
              <span>{isPlaying ? '▶ PLAY' : '❚❚ PAUSE'}</span>
              <span>{isYt ? 'YOUTUBE' : 'BIT-PERFECT'}</span>
            </div>
            <div class="text-center">
              <span class="text-2xl font-bold tracking-wider text-[#FBBF24]">{formatDuration(posMs)}</span>
              <span class="text-xs text-[#6B7280] ml-1">/ {formatDuration(durMs)}</span>
            </div>
            <div>
              <input
                type="range"
                min="0"
                max={durMs || 100}
                value={posMs}
                oninput={(e) => {
                  const v = Number((e.target as HTMLInputElement).value);
                  if (isYt) youtube.seek(v);
                  else app.seek(v);
                }}
                class="w-full accent-[#D4AF37] cursor-pointer"
              />
              <div class="flex justify-between text-[9px] text-[#6B7280]">
                <span>00:00</span>
                <span>TAPE POSITION</span>
              </div>
            </div>
          </div>

          <div class="grid grid-cols-3 gap-1.5">
            <button
              type="button"
              onclick={() => app.toggleShuffle()}
              class="py-2 rounded bg-[#181B22] border border-[#323741] text-[10px] font-bold {app.playback.shuffle ? 'text-[#D4AF37] border-[#D4AF37]/60' : 'text-[#9CA3AF]'}"
            >
              SHUFFLE
            </button>
            <button
              type="button"
              onclick={() => app.cycleRepeat()}
              class="py-2 rounded bg-[#181B22] border border-[#323741] text-[10px] font-bold {app.playback.repeat !== 'off' ? 'text-[#D4AF37] border-[#D4AF37]/60' : 'text-[#9CA3AF]'}"
            >
              RPT:{app.playback.repeat.toUpperCase()}
            </button>
            <button
              type="button"
              onclick={() => { mode = 'tapes'; void loadLocalLibrary(); }}
              class="py-2 rounded bg-[#181B22] border border-[#323741] text-[10px] font-bold text-[#E5E7EB]"
            >
              TAPES
            </button>
          </div>
        </div>
      </div>
    {:else}
      <!-- Tape Case Browser -->
      <div class="flex-1 flex flex-col min-h-0 py-1.5 gap-2">
        <div class="flex items-center gap-1.5 flex-wrap">
          {#each ['youtube', 'albums', 'tracks', 'playlists', 'settings'] as t}
            <button
              type="button"
              onclick={() => {
                if (tapeTab === 'settings' && t !== 'settings') void loadLocalLibrary();
                tapeTab = t as any;
                if (t !== 'playlists') selectedPlaylist = null;
              }}
              class="px-3 py-1 rounded text-[10px] font-bold uppercase tracking-wider border {tapeTab === t ? 'bg-[#D4AF37] text-[#0B0D10] border-[#D4AF37]' : 'bg-[#161920] text-[#9CA3AF] border-[#2E333D]'}"
            >
              {t}
            </button>
          {/each}
        </div>

        <div class="flex-1 bg-[#0B0C10] rounded-[12px] border border-[#2C313A] p-2 overflow-y-auto">
          {#if tapeTab === 'youtube'}
            <form
              onsubmit={(e) => { e.preventDefault(); if (ytQuery.trim()) youtube.search(ytQuery.trim()); }}
              class="flex gap-2 mb-2"
            >
              <input
                type="text"
                bind:value={ytQuery}
                placeholder="Search YouTube Music..."
                class="flex-1 px-2.5 py-1 text-xs bg-[#161920] text-[#F3F4F6] border border-[#374151] rounded outline-none"
              />
              <button type="submit" class="px-3 py-1 text-xs font-bold bg-[#D4AF37] text-[#0B0D10] rounded">SEARCH</button>
            </form>
            {#each (youtube.results.length > 0 ? youtube.results : youtube.history) as item}
              <button
                type="button"
                onclick={() => { youtube.playTrack(item as YoutubeTrack, youtube.results); mode = 'deck'; }}
                class="w-full text-left px-2.5 py-1.5 rounded hover:bg-[#1A1E26] text-xs text-[#E5E7EB] flex justify-between border-b border-[#1E222B]"
              >
                <span class="truncate">{item.title} — <span class="text-[#9CA3AF]">{item.artist}</span></span>
                <span class="text-[#D4AF37] text-[10px] ml-2">LOAD</span>
              </button>
            {/each}
          {:else if tapeTab === 'albums'}
            {#if albums.length === 0}
              <div class="p-4 text-center text-xs text-[#6B7280]">No local albums found. Add music folders in Settings.</div>
            {:else}
              {#each albums as al}
                <button
                  type="button"
                  onclick={() => void openAlbum(al)}
                  class="w-full text-left px-2.5 py-1.5 rounded hover:bg-[#1A1E26] text-xs text-[#E5E7EB] flex justify-between border-b border-[#1E222B]"
                >
                  <span class="truncate">{al.title} — <span class="text-[#9CA3AF]">{al.artistName}</span></span>
                  <span class="text-[#D4AF37] text-[10px] ml-2">{al.trackCount} TRK</span>
                </button>
              {/each}
            {/if}
          {:else if tapeTab === 'tracks'}
            {#if localTracks.length === 0}
              <div class="p-4 text-center text-xs text-[#6B7280]">No local tracks found. Add music folders in Settings.</div>
            {:else}
              {#each localTracks as t}
                <button
                  type="button"
                  onclick={() => { void app.playTrack(t.id, localTracks.map((x) => x.id)); mode = 'deck'; }}
                  class="w-full text-left px-2.5 py-1.5 rounded hover:bg-[#1A1E26] text-xs text-[#E5E7EB] flex justify-between border-b border-[#1E222B]"
                >
                  <span class="truncate">{t.title} — <span class="text-[#9CA3AF]">{t.artistName}</span></span>
                  <span class="text-[#D4AF37] text-[10px] ml-2">LOAD</span>
                </button>
              {/each}
            {/if}
          {:else if tapeTab === 'playlists'}
            {#if selectedPlaylist}
              <button
                type="button"
                onclick={() => { selectedPlaylist = null; }}
                class="mb-2 px-2.5 py-1 rounded bg-[#181B22] border border-[#323741] text-[10px] text-[#D4AF37]"
              >
                ← Back to Playlists ({selectedPlaylist.name})
              </button>
              {#each playlistItems as pi}
                <button
                  type="button"
                  onclick={() => {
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
                    mode = 'deck';
                  }}
                  class="w-full text-left px-2.5 py-1.5 rounded hover:bg-[#1A1E26] text-xs text-[#E5E7EB] flex justify-between border-b border-[#1E222B]"
                >
                  <span class="truncate">{pi.sourceType === 'youtube' ? pi.youtube?.title : pi.track?.title}</span>
                  <span class="text-[#D4AF37] text-[10px] ml-2">{pi.sourceType.toUpperCase()}</span>
                </button>
              {/each}
            {:else}
              {#each playlists as pl}
                <button
                  type="button"
                  onclick={() => void openPlaylist(pl)}
                  class="w-full text-left px-2.5 py-1.5 rounded hover:bg-[#1A1E26] text-xs text-[#E5E7EB] flex justify-between border-b border-[#1E222B]"
                >
                  <span>{pl.name}</span>
                  <span class="text-[#9CA3AF]">{pl.trackCount ?? 0} tracks ›</span>
                </button>
              {/each}
            {/if}
          {:else}
            <div class="font-sans text-text-primary">
              <SettingsView />
            </div>
          {/if}
        </div>
      </div>
    {/if}

    <!-- Bottom Mechanical Transport Keys -->
    <div class="grid grid-cols-3 gap-2.5 pt-1">
      <button
        type="button"
        onclick={() => void app.prev()}
        class="h-10 rounded-lg bg-gradient-to-b from-[#2A2E38] to-[#1A1D24] border border-[#4B5563]/50 text-[#E5E7EB] text-xs font-bold tracking-widest active:translate-y-0.5 transition-transform"
      >
        ⏮ REW
      </button>
      <button
        type="button"
        onclick={handleTogglePlay}
        class="h-10 rounded-lg bg-gradient-to-b from-[#F59E0B] to-[#B45309] border border-[#FBBF24] text-[#0B0D10] text-xs font-bold tracking-widest shadow-[0_0_16px_rgba(245,158,11,0.35)] active:translate-y-0.5 transition-transform"
      >
        {isPlaying ? '❚❚ PAUSE' : '▶ PLAY'}
      </button>
      <button
        type="button"
        onclick={() => void app.next()}
        class="h-10 rounded-lg bg-gradient-to-b from-[#2A2E38] to-[#1A1D24] border border-[#4B5563]/50 text-[#E5E7EB] text-xs font-bold tracking-widest active:translate-y-0.5 transition-transform"
      >
        FF ⏭
      </button>
    </div>
  </div>
</div>

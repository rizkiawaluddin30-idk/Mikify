<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import AddToPlaylistModal from './lib/components/AddToPlaylistModal.svelte';
  import MiniPlayer from './lib/components/MiniPlayer.svelte';
  import MobileNav from './lib/components/MobileNav.svelte';
  import PipelinePanel from './lib/components/PipelinePanel.svelte';
  import PlayerBar from './lib/components/PlayerBar.svelte';
  import QueuePanel from './lib/components/QueuePanel.svelte';
  import RetroIpodShell from './lib/components/RetroIpodShell.svelte';
  import RetroWalkmanShell from './lib/components/RetroWalkmanShell.svelte';
  import SearchModal from './lib/components/SearchModal.svelte';
  import Sidebar from './lib/components/Sidebar.svelte';
  import TitleBar from './lib/components/TitleBar.svelte';
  import Toasts from './lib/components/Toasts.svelte';
  import { app } from './lib/stores/app.svelte';
  import { youtube } from './lib/stores/youtube.svelte';
  import { listen as tauriListen } from '@tauri-apps/api/event';
  import { isTauri } from './lib/services/ipc';
  import { registerMediaSessionHandlers } from './lib/utils/mediaSession';
  import AlbumDetailView from './lib/views/AlbumDetailView.svelte';
  import AlbumsView from './lib/views/AlbumsView.svelte';
  import ArtistDetailView from './lib/views/ArtistDetailView.svelte';
  import ArtistsView from './lib/views/ArtistsView.svelte';
  import FavoritesView from './lib/views/FavoritesView.svelte';
  import HomeView from './lib/views/HomeView.svelte';
  import NowPlayingView from './lib/views/NowPlayingView.svelte';
  import PlaylistDetailView from './lib/views/PlaylistDetailView.svelte';
  import PlaylistsView from './lib/views/PlaylistsView.svelte';
  import SettingsView from './lib/views/SettingsView.svelte';
  import TracksView from './lib/views/TracksView.svelte';
  import YouTubeView from './lib/views/YouTubeView.svelte';

  function handleKeydown(e: KeyboardEvent) {
    const tag = (e.target as HTMLElement | null)?.tagName;
    const typing = tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT';

    if (e.ctrlKey && e.key.toLowerCase() === 'f') {
      e.preventDefault();
      app.searchOpen = !app.searchOpen;
      return;
    }

    if (typing) return;

    if (e.code === 'Space') {
      e.preventDefault();
      void app.togglePlay();
    } else if (e.ctrlKey && e.key === 'ArrowRight') {
      e.preventDefault();
      void app.next();
    } else if (e.ctrlKey && e.key === 'ArrowLeft') {
      e.preventDefault();
      void app.prev();
    } else if (e.ctrlKey && e.key === 'ArrowUp') {
      e.preventDefault();
      void app.setVolume(Math.min(1, app.playback.volume + 0.05));
    } else if (e.ctrlKey && e.key === 'ArrowDown') {
      e.preventDefault();
      void app.setVolume(Math.max(0, app.playback.volume - 0.05));
    } else if (e.key.toLowerCase() === 'm') {
      void app.toggleMute();
    } else if (e.ctrlKey && e.key.toLowerCase() === 'l' && app.playback.track) {
      e.preventDefault();
      void app.toggleFavorite(app.playback.track.id);
    }
  }

  onMount(() => {
    void app.init();
    const handlers = {
      onPlay: () => {
        if (youtube.active) {
          if (youtube.paused) youtube.togglePlay();
        } else {
          void app.togglePlay();
        }
      },
      onPause: () => {
        if (youtube.active) {
          if (!youtube.paused) youtube.togglePlay();
        } else {
          void app.togglePlay();
        }
      },
      onToggle: () => {
        if (youtube.active) youtube.togglePlay();
        else void app.togglePlay();
      },
      onNext: () => {
        void app.next();
      },
      onPrev: () => {
        void app.prev();
      },
      onSeek: (ms: number) => {
        if (youtube.active) youtube.seek(ms);
        else void app.seek(ms);
      },
    };
    registerMediaSessionHandlers(handlers);
    if (isTauri()) {
      void tauriListen<string>('media_control_action', (ev) => {
        const action = ev.payload;
        if (action === 'play') handlers.onPlay();
        else if (action === 'pause') handlers.onPause();
        else if (action === 'toggle') handlers.onToggle();
        else if (action === 'next') handlers.onNext();
        else if (action === 'prev') handlers.onPrev();
      });
    }
  });

  onDestroy(() => {
    app.destroy();
  });
</script>

<svelte:window onkeydown={handleKeydown} />

{#if app.miniPlayer}
  <MiniPlayer />
{:else if app.themeId === 'retro'}
  {#if app.retroStyle === 'walkman'}
    <RetroWalkmanShell />
  {:else}
    <RetroIpodShell />
  {/if}
  <Toasts />
{:else}
  <div class="h-screen w-screen flex flex-col bg-bg-base text-text-primary overflow-hidden relative pt-[max(env(safe-area-inset-top),28px)] md:pt-0">
    <!-- Ambient Dark Liquid Glass backdrop orbs -->
    <div
      class="pointer-events-none fixed inset-0 dynamic-bg-transition"
      style="background: radial-gradient(circle at 18% 12%, var(--bg-tint-1), transparent 48%), radial-gradient(circle at 85% 82%, var(--bg-tint-2), transparent 52%);"
    ></div>

    <div class={app.route.name === 'nowPlaying' ? 'hidden md:block' : ''}>
      <TitleBar />
    </div>

    <div class="flex-1 flex min-h-0 overflow-hidden px-2 pb-2 gap-2 relative z-10">
      <Sidebar />

      <main class="flex-1 min-w-0 h-full overflow-hidden relative liquid-glass rounded-2xl">
        {#if app.route.name === 'home'}
          <HomeView />
        {:else if app.route.name === 'albums'}
          <AlbumsView />
        {:else if app.route.name === 'album'}
          <AlbumDetailView albumId={app.route.id} />
        {:else if app.route.name === 'artists'}
          <ArtistsView />
        {:else if app.route.name === 'artist'}
          <ArtistDetailView artistId={app.route.id} />
        {:else if app.route.name === 'tracks'}
          <TracksView />
        {:else if app.route.name === 'playlists'}
          <PlaylistsView />
        {:else if app.route.name === 'playlist'}
          <PlaylistDetailView playlistId={app.route.id} />
        {:else if app.route.name === 'favorites'}
          <FavoritesView />
        {:else if app.route.name === 'youtube'}
          <YouTubeView />
        {:else if app.route.name === 'nowPlaying'}
          <NowPlayingView />
        {:else if app.route.name === 'settings'}
          <SettingsView />
        {/if}
      </main>

      <QueuePanel />
      <PipelinePanel />
    </div>

    <div class="px-2 pb-[max(env(safe-area-inset-bottom),8px)] relative z-10 space-y-2">
      <div class={app.route.name === 'nowPlaying' ? 'hidden md:block' : ''}>
        <PlayerBar />
      </div>
      <MobileNav />
    </div>
  </div>
{/if}

<div class="fixed bottom-0 right-0 w-[1px] h-[1px] pointer-events-none opacity-[0.01]" aria-hidden="true">
  <div id="mikify-yt-player"></div>
</div>

<SearchModal />
<AddToPlaylistModal />
<Toasts />

<script lang="ts">
  import type { Album } from '../types/ipc';
  import Artwork from './Artwork.svelte';

  let {
    album,
    onclick,
  }: {
    album: Album;
    onclick: () => void;
  } = $props();
</script>

<button
  type="button"
  {onclick}
  class="group text-left p-3 rounded-2xl bg-bg-surface/60 hover:bg-bg-elevated transition-all duration-150 cursor-pointer border border-transparent hover:border-border-subtle"
>
  <div class="relative mb-3 overflow-hidden rounded-xl shadow-lg">
    <Artwork
      path={album.artworkThumbPath ?? album.artworkPath}
      alt={album.title}
      sizeClass="w-full aspect-square"
      roundedClass="rounded-xl"
    />
  </div>
  <div class="truncate text-sm font-medium text-text-primary group-hover:text-white">
    {album.title}
  </div>
  <div class="truncate text-xs text-text-secondary mt-0.5">
    {album.artistName}{album.year ? ` · ${album.year}` : ''}
  </div>
</button>

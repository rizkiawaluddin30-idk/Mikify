<script lang="ts">
  import { Disc3 } from '@lucide/svelte';
  import { artworkUrl } from '../services/ipc';

  let {
    path,
    alt = 'Album artwork',
    sizeClass = 'w-12 h-12',
    roundedClass = 'rounded-lg',
  }: {
    path: string | null | undefined;
    alt?: string;
    sizeClass?: string;
    roundedClass?: string;
  } = $props();

  let url = $derived(artworkUrl(path));
  let loaded = $state(false);
  let failed = $state(false);

  $effect(() => {
    void url;
    loaded = false;
    failed = false;
  });
</script>

<div
  class="relative overflow-hidden bg-white/5 border border-white/8 flex items-center justify-center shrink-0 {sizeClass} {roundedClass}"
>
  {#if url && !failed}
    <img
      src={url}
      {alt}
      loading="lazy"
      referrerpolicy="no-referrer"
      onload={() => (loaded = true)}
      onerror={() => (failed = true)}
      class="w-full h-full object-cover transition-opacity duration-300 {loaded
        ? 'opacity-100'
        : 'opacity-90'}"
    />
  {:else}
    <Disc3 class="w-1/2 h-1/2 text-text-muted opacity-50" strokeWidth={1.5} />
  {/if}
</div>

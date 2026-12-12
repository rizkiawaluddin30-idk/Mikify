<script lang="ts">
  import { Check, ChevronDown } from '@lucide/svelte';
  import { cubicOut } from 'svelte/easing';
  import { fade, fly } from 'svelte/transition';

  export interface SelectOption {
    value: string;
    label: string;
  }

  let {
    value = $bindable(''),
    options = [],
    onchange,
    title = 'Select option',
    class: className = '',
  }: {
    value?: string;
    options: SelectOption[];
    onchange?: (val: string) => void;
    title?: string;
    class?: string;
  } = $props();

  let open = $state(false);
  let selectedLabel = $derived(options.find((o) => o.value === value)?.label ?? value);

  function portal(node: HTMLElement) {
    document.body.appendChild(node);
    return {
      destroy() {
        node.remove();
      },
    };
  }

  function selectOption(val: string) {
    value = val;
    open = false;
    onchange?.(val);
  }

  function handleKeydown(e: KeyboardEvent) {
    if (open && e.key === 'Escape') {
      e.stopPropagation();
      open = false;
    }
  }
</script>

<svelte:window onkeydown={handleKeydown} />

<button
  type="button"
  onclick={() => (open = true)}
  {title}
  class="flex items-center justify-between gap-2 px-3 py-2 rounded-xl bg-white/6 hover:bg-white/10 border border-white/10 text-xs text-text-primary transition-colors cursor-pointer {className}"
>
  <span class="truncate">{selectedLabel}</span>
  <ChevronDown class="w-3.5 h-3.5 text-text-muted shrink-0" />
</button>

{#if open}
  <div
    use:portal
    transition:fade={{ duration: 150 }}
    class="fixed inset-0 z-[120] bg-black/60 backdrop-blur-sm flex items-end md:items-center justify-center p-3 pb-6 md:p-4"
    onclick={(e) => {
      if (e.target === e.currentTarget) open = false;
    }}
    role="presentation"
  >
    <div
      transition:fly={{ y: 24, duration: 220, easing: cubicOut }}
      class="w-full max-w-sm bg-[#121420]/95 backdrop-blur-2xl border border-white/12 rounded-2xl shadow-2xl overflow-hidden"
      role="listbox"
      aria-label={title}
    >
      {#if title}
        <div class="px-4 py-3 border-b border-white/8 text-xs font-medium text-text-secondary">
          {title}
        </div>
      {/if}
      <div class="max-h-72 overflow-y-auto p-1.5 space-y-0.5">
        {#each options as opt (opt.value)}
          {@const selected = opt.value === value}
          <button
            type="button"
            onclick={() => selectOption(opt.value)}
            class="w-full flex items-center justify-between gap-3 px-3 py-2.5 rounded-xl text-left text-xs transition-colors cursor-pointer {selected
              ? 'bg-[var(--accent)]/18 text-white font-medium'
              : 'text-text-secondary hover:bg-white/8 hover:text-white'}"
            role="option"
            aria-selected={selected}
          >
            <span class="truncate">{opt.label}</span>
            {#if selected}
              <Check class="w-4 h-4 text-[var(--accent)] shrink-0" />
            {/if}
          </button>
        {/each}
      </div>
    </div>
  </div>
{/if}

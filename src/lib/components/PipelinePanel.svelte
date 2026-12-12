<script lang="ts">
  import { CheckCircle2, HelpCircle, X, XCircle } from '@lucide/svelte';
  import { fly } from 'svelte/transition';
  import { app } from '../stores/app.svelte';
  import { formatSampleRate } from '../utils/format';
  import OutputBadge from './OutputBadge.svelte';
</script>

{#if app.pipelineOpen}
  <aside
    transition:fly={{ x: 340, duration: 200 }}
    class="fixed inset-3 md:static md:w-96 shrink-0 md:h-full bg-[#0d0f18]/96 backdrop-blur-2xl border border-white/12 md:liquid-glass rounded-2xl flex flex-col z-50 md:z-10 overflow-hidden shadow-2xl"
  >
    <div class="px-4 py-3 border-b border-border-subtle flex items-center justify-between">
      <div class="flex items-center gap-2.5">
        <span class="text-sm font-semibold">Audio Pipeline</span>
        <OutputBadge state={app.pipeline.state} />
      </div>
      <button
        type="button"
        onclick={() => (app.pipelineOpen = false)}
        class="p-1.5 rounded-lg text-text-muted hover:text-white cursor-pointer"
      >
        <X class="w-4 h-4" />
      </button>
    </div>

    <div class="flex-1 overflow-y-auto p-4 space-y-4 text-xs">
      <div class="p-3 rounded-xl bg-bg-elevated space-y-2">
        <div class="text-text-muted uppercase tracking-wider text-[10px]">Endpoint</div>
        <div class="font-medium text-text-primary">
          {app.pipeline.deviceName ?? 'No active endpoint'}
        </div>
        <div class="text-text-secondary">
          Mode: {app.pipeline.shareMode ?? '—'}
          {#if app.pipeline.latencyMs}
            · Buffer: {app.pipeline.latencyMs.toFixed(1)} ms ({app.pipeline.bufferFrames} frames)
          {/if}
        </div>
      </div>

      <div class="grid grid-cols-2 gap-2">
        <div class="p-3 rounded-xl bg-bg-elevated space-y-1">
          <div class="text-text-muted uppercase tracking-wider text-[10px]">Source</div>
          {#if app.pipeline.source}
            <div class="font-medium text-text-primary">{app.pipeline.source.codec}</div>
            <div class="text-text-secondary">
              {formatSampleRate(app.pipeline.source.sampleRate)} · {app.pipeline.source.bitsPerSample ??
                '—'}-bit · {app.pipeline.source.channels}ch
            </div>
          {:else}
            <div class="text-text-muted">—</div>
          {/if}
        </div>
        <div class="p-3 rounded-xl bg-bg-elevated space-y-1">
          <div class="text-text-muted uppercase tracking-wider text-[10px]">Output</div>
          {#if app.pipeline.output}
            <div class="font-medium text-text-primary">
              {app.pipeline.output.sampleType.toUpperCase()} {app.pipeline.output.validBits}/{app.pipeline.output.containerBits}-bit
            </div>
            <div class="text-text-secondary">
              {formatSampleRate(app.pipeline.output.sampleRate)} · {app.pipeline.output.channels}ch
            </div>
          {:else}
            <div class="text-text-muted">—</div>
          {/if}
        </div>
      </div>

      <div class="space-y-2">
        <div class="text-text-muted uppercase tracking-wider text-[10px]">Verification Checks</div>
        {#if app.pipeline.checks.length === 0}
          <div class="text-text-muted">Start playback to inspect pipeline checks.</div>
        {:else}
          {#each app.pipeline.checks as chk (chk.id)}
            <div class="flex items-start gap-2.5 p-2.5 rounded-xl bg-bg-elevated/60">
              {#if chk.passed === true}
                <CheckCircle2 class="w-4 h-4 text-emerald-400 shrink-0 mt-0.5" />
              {:else if chk.passed === false}
                <XCircle class="w-4 h-4 text-rose-400 shrink-0 mt-0.5" />
              {:else}
                <HelpCircle class="w-4 h-4 text-text-muted shrink-0 mt-0.5" />
              {/if}
              <div>
                <div class="font-medium text-text-primary">{chk.label}</div>
                <div class="text-text-secondary mt-0.5">{chk.detail}</div>
              </div>
            </div>
          {/each}
        {/if}
      </div>

      {#if app.pipeline.notes.length > 0}
        <div class="p-3 rounded-xl bg-white/4 text-text-secondary space-y-1">
          {#each app.pipeline.notes as note}
            <p>{note}</p>
          {/each}
        </div>
      {/if}
    </div>
  </aside>
{/if}

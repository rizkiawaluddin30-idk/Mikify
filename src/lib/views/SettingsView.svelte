<script lang="ts">
  import { ArrowLeft, FolderPlus, Plus, RefreshCw, Trash2 } from '@lucide/svelte';
  import { open } from '@tauri-apps/plugin-dialog';
  import GlassSelect from '../components/GlassSelect.svelte';
  import { invoke, isTauri } from '../services/ipc';
  import { app } from '../stores/app.svelte';
  import type { AppSettings, EqMode, LibraryFolder, PeqBand } from '../types/ipc';
  import { APP_THEMES, RETRO_STYLES } from '../utils/theme';
  import { onMount } from 'svelte';

  let activeTheme = $derived(app.themeId);

  const EQ_LABELS = ['31', '62', '125', '250', '500', '1k', '2k', '4k', '8k', '16k'];

  const GRAPHIC_PRESETS: Record<string, number[]> = {
    Flat: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    'Bass Boost': [5.5, 4.5, 3.0, 1.5, 0, 0, 0, 0, 0, 0],
    Vocal: [-2.0, -1.5, 0, 1.5, 3.5, 4.0, 3.0, 1.5, 0, -1.0],
    Acoustic: [3.0, 2.5, 1.5, 0.5, 1.5, 1.5, 2.0, 3.0, 2.5, 1.5],
    Classical: [3.5, 2.5, 1.5, 0, -1.0, -1.0, 0, 1.5, 2.5, 3.5],
    Jazz: [3.0, 2.0, 1.0, 1.5, -1.0, -1.0, 0, 1.5, 2.5, 3.0],
    Electronic: [4.5, 3.5, 1.5, 0, -1.5, 1.0, 0.5, 1.5, 3.5, 4.0],
    Rock: [4.0, 3.0, 1.5, 0.5, -1.0, -0.5, 1.5, 3.0, 3.5, 3.5],
    'Treble Boost': [0, 0, 0, 0, 0, 1.0, 2.5, 4.0, 5.0, 5.5],
    Warm: [3.5, 3.0, 2.0, 1.0, 0, -0.5, -1.5, -2.0, -2.5, -3.0],
    'Late Night': [3.0, 2.5, 1.0, 0, -1.5, -1.5, 0, 1.0, 2.0, 2.5],
  };

  const PEQ_PRESETS: Record<string, PeqBand[]> = {
    Flat: [
      { enabled: true, filterType: 'lowShelf', frequency: 80, gainDb: 0, q: 0.71 },
      { enabled: true, filterType: 'peaking', frequency: 250, gainDb: 0, q: 1.0 },
      { enabled: true, filterType: 'peaking', frequency: 1000, gainDb: 0, q: 1.0 },
      { enabled: true, filterType: 'peaking', frequency: 4000, gainDb: 0, q: 1.2 },
      { enabled: true, filterType: 'highShelf', frequency: 10000, gainDb: 0, q: 0.71 },
    ],
    'Harman Target': [
      { enabled: true, filterType: 'lowShelf', frequency: 105, gainDb: 4.5, q: 0.71 },
      { enabled: true, filterType: 'peaking', frequency: 220, gainDb: -1.5, q: 1.1 },
      { enabled: true, filterType: 'peaking', frequency: 3200, gainDb: 2.0, q: 1.4 },
      { enabled: true, filterType: 'highShelf', frequency: 9500, gainDb: -1.5, q: 0.71 },
    ],
    'Warm Tilt': [
      { enabled: true, filterType: 'lowShelf', frequency: 120, gainDb: 3.0, q: 0.71 },
      { enabled: true, filterType: 'highShelf', frequency: 6000, gainDb: -2.5, q: 0.71 },
    ],
    'Sub-Bass Lift': [
      { enabled: true, filterType: 'lowShelf', frequency: 65, gainDb: 5.0, q: 0.71 },
      { enabled: true, filterType: 'peaking', frequency: 160, gainDb: -1.0, q: 1.2 },
    ],
    'Vocal Clarity': [
      { enabled: true, filterType: 'highPass', frequency: 35, gainDb: 0, q: 0.71 },
      { enabled: true, filterType: 'peaking', frequency: 300, gainDb: -1.5, q: 1.2 },
      { enabled: true, filterType: 'peaking', frequency: 2800, gainDb: 3.0, q: 1.3 },
    ],
  };

  let folders = $state<LibraryFolder[]>([]);
  let draft = $state<AppSettings>(JSON.parse(JSON.stringify(app.settings)));
  if (!draft.equalizer.mode) {
    draft.equalizer.mode = draft.equalizer.enabled ? 'graphic' : 'off';
  }
  if (!draft.equalizer.peqBands || draft.equalizer.peqBands.length === 0) {
    draft.equalizer.peqBands = JSON.parse(JSON.stringify(PEQ_PRESETS.Flat));
  }

  function setEqMode(mode: EqMode) {
    draft.equalizer.mode = mode;
    draft.equalizer.enabled = mode !== 'off';
    void save();
  }

  function applyGraphicPreset(name: string) {
    const vals = GRAPHIC_PRESETS[name];
    if (!vals) return;
    draft.equalizer.preset = name;
    draft.equalizer.bands = [...vals];
    void save();
  }

  function applyPeqPreset(name: string) {
    const bands = PEQ_PRESETS[name];
    if (!bands) return;
    draft.equalizer.preset = name;
    draft.equalizer.peqBands = JSON.parse(JSON.stringify(bands));
    void save();
  }

  function addPeqBand() {
    if (draft.equalizer.peqBands.length >= 16) return;
    draft.equalizer.peqBands = [
      ...draft.equalizer.peqBands,
      { enabled: true, filterType: 'peaking', frequency: 1000, gainDb: 0, q: 1.0 },
    ];
    draft.equalizer.preset = 'Custom';
    void save();
  }

  function removePeqBand(idx: number) {
    draft.equalizer.peqBands = draft.equalizer.peqBands.filter((_, i) => i !== idx);
    draft.equalizer.preset = 'Custom';
    void save();
  }

  function autoPreamp() {
    let maxBoost = 0;
    if (draft.equalizer.mode === 'graphic') {
      maxBoost = Math.max(0, ...draft.equalizer.bands);
    } else if (draft.equalizer.mode === 'parametric') {
      maxBoost = Math.max(
        0,
        ...draft.equalizer.peqBands.filter((b) => b.enabled).map((b) => b.gainDb),
      );
    }
    draft.equalizer.preampDb = Number((-maxBoost).toFixed(1));
    void save();
  }

  onMount(() => {
    void invoke('get_library_folders').then((res) => {
      folders = res;
    });
    if (typeof window !== 'undefined') {
      (window as any).__mikifyFolderPicked = (path: string) => {
        void addFolderPath(path);
      };
      (window as any).__mikifyFolderPickError = (msg: string) => {
        app.toast(msg, 'error');
      };
    }
  });

  const isAndroid = typeof navigator !== 'undefined' && /Android/i.test(navigator.userAgent);

  async function addFolderPath(path: string) {
    const trimmed = path.trim();
    if (!trimmed) return;
    try {
      await invoke('add_library_folder', { path: trimmed });
      folders = await invoke('get_library_folders');
      app.toast('Folder added, scanning…', 'success');
      void invoke('scan_library');
    } catch (e) {
      app.toast(`Failed to add folder: ${e}`, 'error');
    }
  }

  async function addFolder() {
    if (!isTauri()) {
      app.toast('Folder picker requires Tauri runtime', 'error');
      return;
    }
    const androidBridge = (window as any).MikifyMedia;
    if (isAndroid && androidBridge?.pickMusicFolder) {
      androidBridge.pickMusicFolder();
      return;
    }
    try {
      const selected = await open({ directory: true, multiple: false });
      if (typeof selected === 'string') {
        await addFolderPath(selected);
      }
    } catch (e) {
      app.toast(`Could not open folder picker: ${e}`, 'error');
    }
  }

  async function removeFolder(id: number) {
    await invoke('remove_library_folder', { id });
    folders = await invoke('get_library_folders');
  }

  async function save() {
    await app.saveSettings(JSON.parse(JSON.stringify(draft)));
    app.toast('Settings saved', 'success');
  }
</script>

<div class="p-4 sm:p-6 h-full overflow-y-auto space-y-6 max-w-4xl">
  <div class="flex items-center gap-3">
    <button
      type="button"
      onclick={() => app.goBack()}
      class="md:hidden w-9 h-9 rounded-full liquid-pill flex items-center justify-center text-text-secondary hover:text-white cursor-pointer"
      title="Back"
    >
      <ArrowLeft class="w-4 h-4" />
    </button>
    <div>
      <h1 class="text-2xl font-semibold tracking-tight">Settings</h1>
      <p class="text-xs text-text-secondary">Configure your library, audio output, themes, and DSP.</p>
    </div>
  </div>

  <!-- Library Folders -->
  <section class="p-5 rounded-2xl bg-bg-surface border border-border-subtle space-y-4">
    <div class="flex items-start justify-between gap-3">
      <div>
        <h2 class="text-sm font-semibold">Music Library Folders</h2>
        <p class="text-xs text-text-secondary mt-0.5">
          Choose any folders on your device to scan for FLAC, WAV, MP3, AAC, ALAC, and OGG files.
        </p>
      </div>
      <button
        type="button"
        onclick={() => {
          app.toast('Scanning library…', 'info');
          void invoke('scan_library').catch((e) => app.toast(`Scan failed: ${e}`, 'error'));
        }}
        class="shrink-0 inline-flex items-center gap-1.5 px-3.5 py-2 rounded-full bg-bg-elevated hover:bg-bg-hover text-xs font-medium cursor-pointer"
      >
        <RefreshCw class="w-3.5 h-3.5" />
        Scan Now
      </button>
    </div>

    <button
      type="button"
      onclick={addFolder}
      class="w-full flex items-center justify-center gap-2.5 py-3 px-6 rounded-full bg-[var(--accent)] text-white text-xs sm:text-sm font-semibold hover:brightness-110 active:scale-[0.99] transition-all shadow-lg cursor-pointer"
    >
      <FolderPlus class="w-4 h-4" />
      Select Music Folders
    </button>

    {#if folders.length === 0}
      <div class="text-xs text-text-muted py-3">No folders added yet.</div>
    {:else}
      <div class="space-y-2">
        {#each folders as f (f.id)}
          <div class="flex items-center justify-between px-3 py-2 rounded-xl bg-bg-elevated text-xs">
            <span class="truncate font-mono text-text-primary">{f.path}</span>
            <button
              type="button"
              onclick={() => removeFolder(f.id)}
              class="p-1 text-text-muted hover:text-rose-400 cursor-pointer"
            >
              <Trash2 class="w-3.5 h-3.5" />
            </button>
          </div>
        {/each}
      </div>
    {/if}
  </section>

  <!-- Appearance & Theme -->
  <section class="p-5 rounded-2xl bg-bg-surface border border-border-subtle space-y-3">
    <div>
      <h2 class="text-sm font-semibold">Appearance &amp; Theme</h2>
      <p class="text-xs text-text-secondary mt-0.5">
        Switch the complete visual identity across all pages.
      </p>
    </div>
    <div class="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
      {#each APP_THEMES as theme (theme.id)}
        {@const selected = activeTheme === theme.id}
        <button
          type="button"
          onclick={() => {
            app.setTheme(theme.id);
            if (theme.id === 'liquid-glass') {
              void app.updateDynamicTheme(app.playback.track);
            }
          }}
          class="flex items-start gap-3 p-3 rounded-xl border text-left transition-all cursor-pointer {selected
            ? 'border-[var(--accent)] bg-[var(--accent)]/15 text-white'
            : 'border-border-subtle bg-bg-elevated text-text-secondary hover:text-white'}"
        >
          <span
            class="w-6 h-6 rounded-full shrink-0 border border-white/20 mt-0.5"
            style="background: radial-gradient(circle at 30% 30%, {theme.previewAccent}, {theme.previewBg});"
          ></span>
          <div class="min-w-0">
            <div class="text-xs font-semibold text-text-primary">{theme.name}</div>
            <div class="text-[11px] text-text-secondary leading-snug mt-0.5">{theme.description}</div>
          </div>
        </button>
      {/each}
    </div>

    {#if activeTheme === 'retro'}
      <div class="pt-2 border-t border-border-subtle space-y-2">
        <div class="text-xs font-medium text-text-primary">Retro Hardware Player</div>
        <div class="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
          {#each RETRO_STYLES as style (style.id)}
            {@const isStyle = app.retroStyle === style.id}
            <button
              type="button"
              onclick={() => app.setRetroStyle(style.id)}
              class="flex items-start gap-3 p-3 rounded-xl border text-left transition-all cursor-pointer {isStyle
                ? 'border-[var(--accent)] bg-[var(--accent)]/15 text-white'
                : 'border-border-subtle bg-bg-elevated text-text-secondary hover:text-white'}"
            >
              <span
                class="w-5 h-5 rounded-md shrink-0 border border-white/25 mt-0.5"
                style="background: {style.accent};"
              ></span>
              <div class="min-w-0">
                <div class="text-xs font-semibold text-text-primary">{style.name}</div>
                <div class="text-[11px] text-text-secondary leading-snug mt-0.5">{style.description}</div>
              </div>
            </button>
          {/each}
        </div>
      </div>
    {/if}
  </section>

  <!-- Audio Output -->
  <section class="p-5 rounded-2xl bg-bg-surface border border-border-subtle space-y-4">
    <div>
      <h2 class="text-sm font-semibold">
        {isAndroid ? 'Audio Output (Android)' : 'Audio Output (WASAPI)'}
      </h2>
      <p class="text-xs text-text-secondary mt-0.5">
        {isAndroid
          ? 'Choose between Android AudioFlinger Shared Mode or direct USB DAC Bit-Perfect output.'
          : 'Configure Windows audio device routing, Exclusive Mode, and buffer size.'}
      </p>
    </div>

    <div class="grid grid-cols-1 sm:grid-cols-2 gap-4 text-xs">
      {#if !isAndroid}
        <div class="space-y-1.5">
          <span class="text-text-secondary block">Output Device</span>
          <GlassSelect
            value={draft.audio.deviceId ?? ''}
            onchange={(val) => {
              draft.audio.deviceId = val || null;
              void save();
            }}
            title="Output Device"
            class="w-full"
            options={[
              { value: '', label: 'System Default' },
              ...app.devices.map((d) => ({
                value: d.id,
                label: `${d.name}${d.isDefault ? ' (Default)' : ''}`,
              })),
            ]}
          />
        </div>
      {/if}

      <div class="space-y-1.5">
        <span class="text-text-secondary block">
          {isAndroid ? 'Android Output Mode' : 'WASAPI Mode'}
        </span>
        <GlassSelect
          bind:value={draft.audio.shareMode}
          onchange={() => void save()}
          title={isAndroid ? 'Android Output Mode' : 'WASAPI Mode'}
          class="w-full"
          options={isAndroid
            ? [
                { value: 'shared', label: 'Shared Mode (Android AudioFlinger)' },
                { value: 'exclusive', label: 'USB Direct Mode (Bit-Perfect)' },
              ]
            : [
                { value: 'shared', label: 'Shared Mode (Windows Mixer)' },
                { value: 'exclusive', label: 'Exclusive Mode (Bit-Perfect)' },
              ]}
        />
      </div>

      <label class="space-y-1.5">
        <span class="text-text-secondary block">Buffer Size ({draft.audio.bufferMs} ms)</span>
        <input
          type="range"
          min="20"
          max="300"
          step="10"
          bind:value={draft.audio.bufferMs}
          onchange={save}
          class="w-full accent-[var(--accent)]"
        />
      </label>

      <label class="flex items-center gap-2.5 pt-5 cursor-pointer">
        <input type="checkbox" bind:checked={draft.audio.fallbackToShared} onchange={save} />
        <span>Fallback to Shared Mode if Exclusive rejects format</span>
      </label>
    </div>
  </section>

  <!-- Playback & EQ -->
  <section class="p-5 rounded-2xl bg-bg-surface border border-border-subtle space-y-4 text-xs">
    <h2 class="text-sm font-semibold">Playback & DSP</h2>

    <div class="flex flex-wrap gap-6">
      <label class="flex items-center gap-2 cursor-pointer">
        <input type="checkbox" bind:checked={draft.gapless} onchange={save} />
        <span>Gapless Playback</span>
      </label>

      <label class="flex items-center gap-2 cursor-pointer">
        <input type="checkbox" bind:checked={draft.dynamicArtwork} onchange={save} />
        <span>Dynamic Artwork Colors</span>
      </label>

      <label class="flex items-center gap-2 cursor-pointer">
        <input type="checkbox" bind:checked={draft.minimizeToTray} onchange={save} />
        <span>Minimize to System Tray on Close</span>
      </label>
    </div>

    <div class="grid grid-cols-1 sm:grid-cols-2 gap-4 pt-2">
      <div class="space-y-1.5">
        <span class="text-text-secondary block">ReplayGain</span>
        <GlassSelect
          bind:value={draft.replayGain}
          onchange={() => void save()}
          title="ReplayGain"
          class="w-full"
          options={[
            { value: 'off', label: 'Off (Bit-Perfect)' },
            { value: 'track', label: 'Track Gain' },
            { value: 'album', label: 'Album Gain' },
          ]}
        />
      </div>

      <div class="space-y-1.5">
        <span class="text-text-secondary block">Motion</span>
        <GlassSelect
          bind:value={draft.motion}
          onchange={() => void save()}
          title="Motion"
          class="w-full"
          options={[
            { value: 'system', label: 'Follow System' },
            { value: 'full', label: 'Full' },
            { value: 'reduced', label: 'Reduced' },
          ]}
        />
      </div>
    </div>

    <div class="pt-3 border-t border-border-subtle space-y-4">
      <div class="flex flex-wrap items-center justify-between gap-3">
        <div>
          <div class="font-medium text-sm">Equalizer</div>
          <p class="text-[11px] text-text-muted">
            Choose Off to keep Bit-Perfect / external DAC EQ untouched.
          </p>
        </div>

        <div class="inline-flex rounded-xl bg-bg-elevated p-1 border border-border-subtle">
          {#each [['off', 'Off (Bypass)'], ['graphic', '10-Band EQ'], ['parametric', 'Parametric (PEQ)']] as [m, label]}
            <button
              type="button"
              onclick={() => setEqMode(m as EqMode)}
              class="px-3 py-1 rounded-lg text-xs font-medium transition-colors cursor-pointer {draft
                .equalizer.mode === m
                ? 'bg-[var(--accent)] text-white'
                : 'text-text-secondary hover:text-white'}"
            >
              {label}
            </button>
          {/each}
        </div>
      </div>

      {#if draft.equalizer.mode !== 'off'}
        <div class="flex flex-wrap items-center justify-between gap-3 p-3 rounded-xl bg-bg-elevated/70">
          <div class="flex items-center gap-3">
            <span class="text-text-secondary">Preamp: {draft.equalizer.preampDb.toFixed(1)} dB</span>
            <input
              type="range"
              min="-12"
              max="12"
              step="0.5"
              bind:value={draft.equalizer.preampDb}
              onchange={save}
              class="w-32 accent-[var(--accent)]"
            />
            <button
              type="button"
              onclick={autoPreamp}
              class="px-2 py-1 rounded-lg bg-white/8 hover:bg-white/14 text-[11px] cursor-pointer"
              title="Set preamp to prevent clipping"
            >
              Auto Preamp
            </button>
          </div>

          {#if draft.equalizer.mode === 'graphic'}
            <GlassSelect
              value={draft.equalizer.preset ?? 'Custom'}
              onchange={(val) => applyGraphicPreset(val)}
              title="Graphic EQ Preset"
              options={[
                { value: 'Custom', label: 'Custom' },
                ...Object.keys(GRAPHIC_PRESETS).map((name) => ({ value: name, label: name })),
              ]}
            />
          {:else if draft.equalizer.mode === 'parametric'}
            <div class="flex items-center gap-2">
              <GlassSelect
                value={draft.equalizer.preset ?? 'Custom'}
                onchange={(val) => applyPeqPreset(val)}
                title="Parametric EQ Preset"
                options={[
                  { value: 'Custom', label: 'Custom' },
                  ...Object.keys(PEQ_PRESETS).map((name) => ({ value: name, label: name })),
                ]}
              />
              <button
                type="button"
                onclick={addPeqBand}
                class="inline-flex items-center gap-1 px-2.5 py-1.5 rounded-xl bg-[var(--accent)] text-white text-xs cursor-pointer"
              >
                <Plus class="w-3.5 h-3.5" />
                Add Band
              </button>
            </div>
          {/if}
        </div>
      {/if}

      {#if draft.equalizer.mode === 'graphic'}
        <div class="grid grid-cols-10 gap-2 pt-2">
          {#each draft.equalizer.bands as _, i}
            <div class="flex flex-col items-center gap-1">
              <span class="text-[10px] text-text-secondary tabular-nums">
                {draft.equalizer.bands[i] > 0 ? '+' : ''}{draft.equalizer.bands[i].toFixed(1)}
              </span>
              <input
                type="range"
                min="-12"
                max="12"
                step="0.5"
                bind:value={draft.equalizer.bands[i]}
                oninput={() => (draft.equalizer.preset = 'Custom')}
                onchange={save}
                class="h-24 accent-[var(--accent)]"
                style="writing-mode: vertical-lr; direction: rtl;"
              />
              <span class="text-[10px] text-text-muted">{EQ_LABELS[i]}</span>
            </div>
          {/each}
        </div>
      {:else if draft.equalizer.mode === 'parametric'}
        <div class="space-y-2">
          {#each draft.equalizer.peqBands as band, i (i)}
            <div class="grid grid-cols-12 gap-2 items-center p-2.5 rounded-xl bg-bg-elevated/60">
              <div class="col-span-1 flex justify-center">
                <input
                  type="checkbox"
                  bind:checked={band.enabled}
                  onchange={() => {
                    draft.equalizer.preset = 'Custom';
                    void save();
                  }}
                />
              </div>
              <GlassSelect
                bind:value={band.filterType}
                onchange={() => {
                  draft.equalizer.preset = 'Custom';
                  void save();
                }}
                title="Filter Type"
                class="col-span-3 !px-2 !py-1"
                options={[
                  { value: 'peaking', label: 'Peaking' },
                  { value: 'lowShelf', label: 'Low Shelf' },
                  { value: 'highShelf', label: 'High Shelf' },
                  { value: 'lowPass', label: 'Low Pass' },
                  { value: 'highPass', label: 'High Pass' },
                ]}
              />
              <label class="col-span-3 flex items-center gap-1 text-[11px] text-text-secondary">
                <span>Hz</span>
                <input
                  type="number"
                  min="20"
                  max="20000"
                  step="1"
                  bind:value={band.frequency}
                  onchange={() => {
                    draft.equalizer.preset = 'Custom';
                    void save();
                  }}
                  class="w-full px-2 py-1 rounded-lg bg-bg-surface border border-border-subtle text-xs text-text-primary outline-none"
                />
              </label>
              <label class="col-span-2 flex items-center gap-1 text-[11px] text-text-secondary">
                <span>dB</span>
                <input
                  type="number"
                  min="-18"
                  max="18"
                  step="0.5"
                  bind:value={band.gainDb}
                  onchange={() => {
                    draft.equalizer.preset = 'Custom';
                    void save();
                  }}
                  class="w-full px-2 py-1 rounded-lg bg-bg-surface border border-border-subtle text-xs text-text-primary outline-none"
                />
              </label>
              <label class="col-span-2 flex items-center gap-1 text-[11px] text-text-secondary">
                <span>Q</span>
                <input
                  type="number"
                  min="0.1"
                  max="20"
                  step="0.05"
                  bind:value={band.q}
                  onchange={() => {
                    draft.equalizer.preset = 'Custom';
                    void save();
                  }}
                  class="w-full px-2 py-1 rounded-lg bg-bg-surface border border-border-subtle text-xs text-text-primary outline-none"
                />
              </label>
              <div class="col-span-1 flex justify-end">
                <button
                  type="button"
                  onclick={() => removePeqBand(i)}
                  class="p-1 text-text-muted hover:text-rose-400 cursor-pointer"
                  title="Remove band"
                >
                  <Trash2 class="w-3.5 h-3.5" />
                </button>
              </div>
            </div>
          {/each}
        </div>
      {/if}
    </div>
  </section>

  <!-- About -->
  <section class="p-5 rounded-2xl bg-bg-surface border border-border-subtle space-y-1.5 text-xs">
    <h2 class="text-sm font-semibold">About Mikify</h2>
    <p class="text-text-secondary">
      Mikify v2.0.2 — Personal cross-platform music player by Miki.
    </p>
  </section>
</div>

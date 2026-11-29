<script lang="ts">
  import { FolderOpen, X, Plus, RefreshCw, Monitor, Sun, Moon } from "@lucide/svelte";
  import { theme, setTheme, type Theme } from "$lib/theme.svelte";

  const themes: { id: Theme; label: string; icon: typeof Sun }[] = [
    { id: "system", label: "System", icon: Monitor },
    { id: "light", label: "Light", icon: Sun },
    { id: "dark", label: "Dark", icon: Moon },
  ];
  import { app, setPaused, saveSettings, openConfigDir, setAutostart, runningApps, type Settings } from "$lib/store.svelte";
  import KeyRecorder from "$lib/KeyRecorder.svelte";

  let newApp = $state("");
  let error = $state("");
  let running = $state<string[]>([]);
  const loadRunning = async () => (running = await runningApps());
  loadRunning();

  const excluded = (name: string) => app.settings.exclude.some((x) => x.toLowerCase() === name.toLowerCase());
  const suggestions = $derived(running.filter((r) => !excluded(r)));

  async function attempt(action: () => Promise<unknown>) {
    error = "";
    try {
      await action();
    } catch (e) {
      error = String(e);
    }
  }
  const update = (patch: Partial<Settings>) => attempt(() => saveSettings({ ...app.settings, ...patch }));

  function addApp(name: string) {
    name = name.trim();
    if (!name) return;
    if (excluded(name)) {
      error = `${name} is already excluded.`;
      return;
    }
    update({ exclude: [...app.settings.exclude, name] });
    newApp = "";
  }
</script>

{#snippet toggle(on: boolean, label: string, onclick: () => void)}
  <button
    role="switch"
    aria-checked={on}
    aria-label={label}
    {onclick}
    class="relative h-6 w-11 shrink-0 rounded-full transition-colors {on ? 'bg-blue' : 'bg-line'}"
  >
    <span class="absolute top-0.5 size-5 rounded-full bg-white shadow transition-all {on ? 'left-[22px]' : 'left-0.5'}"></span>
  </button>
{/snippet}

{#snippet heading(title: string, description: string)}
  <h2 class="text-sm font-semibold">{title}</h2>
  <p class="mt-1 text-sm leading-relaxed text-muted">{description}</p>
{/snippet}

<div class="mx-auto max-w-3xl space-y-4 px-8 py-7">
  {#if error}
    <p class="rounded-lg border border-red/40 bg-red/10 px-4 py-2.5 text-sm text-red">{error}</p>
  {/if}

  <section class="divide-y divide-line rounded-xl border border-line bg-surface">
    <div class="flex items-center justify-between gap-6 px-6 py-5">
      <div>{@render heading("Expansion", "Turn off to type triggers literally. Also in the tray menu and the status pill.")}</div>
      {@render toggle(!app.paused, "Expansion enabled", () => setPaused(!app.paused))}
    </div>
    <div class="flex items-center justify-between gap-6 px-6 py-5">
      <div>{@render heading("Start with Windows", "Launches quietly into the tray when you sign in.")}</div>
      {@render toggle(app.autostart, "Start with Windows", () => attempt(() => setAutostart(!app.autostart)))}
    </div>
    <div class="flex items-center justify-between gap-6 px-6 py-5">
      <div>{@render heading("Appearance", "System follows your Windows light or dark setting.")}</div>
      <div class="flex shrink-0 gap-1 rounded-lg border border-line bg-bg p-1" role="radiogroup" aria-label="Appearance">
        {#each themes as t}
          <button
            role="radio"
            aria-checked={theme.value === t.id}
            onclick={() => setTheme(t.id)}
            class="flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-medium transition-colors
              {theme.value === t.id ? 'bg-surface-2 text-text shadow-sm' : 'text-muted hover:text-text'}"
          >
            <t.icon size={14} />
            {t.label}
          </button>
        {/each}
      </div>
    </div>
    <div class="flex items-center justify-between gap-6 px-6 py-5">
      <div class="min-w-0">{@render heading("Pause shortcut", "Toggle expansion from anywhere.")}</div>
      <div class="flex w-64 shrink-0 items-center gap-2">
        <div class="flex-1">
          <KeyRecorder value={app.settings.pause_hotkey} placeholder="Not set" onchange={(k) => update({ pause_hotkey: k })} />
        </div>
        {#if app.settings.pause_hotkey}
          <button onclick={() => update({ pause_hotkey: null })} class="grid size-8 place-items-center rounded-md text-muted hover:bg-red/10 hover:text-red" aria-label="Clear pause shortcut">
            <X size={14} />
          </button>
        {/if}
      </div>
    </div>
  </section>

  <section class="rounded-xl border border-line bg-surface px-6 py-5">
    {@render heading("Excluded apps", "KeySense stays silent while one of these programs is in front, e.g. games or terminals.")}
    <div class="mt-4 flex flex-wrap gap-2">
      {#each app.settings.exclude as name}
        <span class="flex items-center gap-1 rounded-lg border border-line bg-bg py-1 pl-3 pr-1 font-mono text-xs">
          {name}
          <button
            onclick={() => update({ exclude: app.settings.exclude.filter((x) => x !== name) })}
            class="grid size-6 place-items-center rounded-md text-muted hover:bg-red/10 hover:text-red"
            aria-label="Remove {name}"
          >
            <X size={13} />
          </button>
        </span>
      {:else}
        <span class="text-xs text-muted/70">No apps excluded.</span>
      {/each}
    </div>

    <div class="mt-5 flex items-center justify-between">
      <span class="text-xs font-semibold uppercase tracking-wider text-muted">Running now</span>
      <button onclick={loadRunning} class="flex items-center gap-1 text-xs text-muted hover:text-text"><RefreshCw size={12} /> Refresh</button>
    </div>
    <div class="mt-2 flex flex-wrap gap-1.5">
      {#each suggestions as name}
        <button
          onclick={() => addApp(name)}
          class="flex items-center gap-1 rounded-lg border border-dashed border-line px-2.5 py-1 font-mono text-xs text-muted transition-colors hover:border-blue-soft/50 hover:text-blue-soft"
        >
          <Plus size={12} />{name}
        </button>
      {:else}
        <span class="text-xs text-muted/70">Nothing else with a window is open.</span>
      {/each}
    </div>

    <form onsubmit={(e) => (e.preventDefault(), addApp(newApp))} class="mt-4 flex gap-2">
      <input
        bind:value={newApp}
        placeholder="or type a name, e.g. app.exe"
        spellcheck="false"
        class="w-64 rounded-lg border border-line bg-bg px-3 py-2 font-mono text-xs outline-none focus:border-blue-soft/70"
      />
      <button class="flex items-center gap-1.5 rounded-lg border border-line px-3 py-2 text-xs font-semibold hover:bg-surface-2"><Plus size={14} /> Add</button>
    </form>
  </section>

  <section class="rounded-xl border border-line bg-surface px-6 py-5">
    {@render heading(
      "Snippet files",
      "Plain YAML files. Edits in any editor apply automatically. Saving from KeySense rewrites the file, so comments in it are dropped.",
    )}
    <div class="mt-4 flex items-center gap-3">
      <code class="min-w-0 flex-1 truncate rounded-lg border border-line bg-bg px-3 py-2 font-mono text-xs text-text/80">{app.configDir}</code>
      <button onclick={openConfigDir} class="flex shrink-0 items-center gap-1.5 rounded-lg border border-line px-3 py-2 text-xs font-semibold hover:bg-surface-2">
        <FolderOpen size={14} /> Open folder
      </button>
    </div>
  </section>
</div>

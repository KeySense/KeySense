<script lang="ts">
  import { FolderOpen, X, Plus } from "@lucide/svelte";
  import { app, setPaused, saveSettings, openConfigDir } from "$lib/store.svelte";

  let newApp = $state("");
  let error = $state("");

  async function update(exclude: string[]) {
    error = "";
    try {
      await saveSettings({ ...app.settings, exclude });
    } catch (e) {
      error = String(e);
    }
  }

  function add(e: SubmitEvent) {
    e.preventDefault();
    const name = newApp.trim();
    if (!name) return;
    if (app.settings.exclude.some((x) => x.toLowerCase() === name.toLowerCase())) {
      error = `${name} is already excluded.`;
      return;
    }
    update([...app.settings.exclude, name]);
    newApp = "";
  }
</script>

{#snippet card(title: string, description: string)}
  <h2 class="text-sm font-semibold">{title}</h2>
  <p class="mt-1 text-sm leading-relaxed text-muted">{description}</p>
{/snippet}

<div class="mx-auto max-w-3xl space-y-4 px-8 py-7">
  <section class="flex items-center justify-between gap-6 rounded-xl border border-line bg-surface px-6 py-5">
    <div>{@render card("Expansion", "Pause to type triggers literally. Also available from the tray icon and the status pill.")}</div>
    <button
      role="switch"
      aria-checked={!app.paused}
      aria-label="Expansion enabled"
      onclick={() => setPaused(!app.paused)}
      class="relative h-6 w-11 shrink-0 rounded-full transition-colors {app.paused ? 'bg-line' : 'bg-blue'}"
    >
      <span class="absolute top-0.5 size-5 rounded-full bg-white shadow transition-all {app.paused ? 'left-0.5' : 'left-[22px]'}"></span>
    </button>
  </section>

  <section class="rounded-xl border border-line bg-surface px-6 py-5">
    {@render card("Excluded apps", "KeySense stays silent while one of these programs is in front. Use the executable name, e.g. valorant.exe.")}
    <div class="mt-4 flex flex-wrap gap-2">
      {#each app.settings.exclude as name}
        <span class="flex items-center gap-1 rounded-lg border border-line bg-bg py-1 pl-3 pr-1 font-mono text-xs">
          {name}
          <button
            onclick={() => update(app.settings.exclude.filter((x) => x !== name))}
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
    <form onsubmit={add} class="mt-4 flex gap-2">
      <input
        bind:value={newApp}
        placeholder="app.exe"
        spellcheck="false"
        class="w-64 rounded-lg border border-line bg-bg px-3 py-2 font-mono text-xs outline-none focus:border-blue-soft/70"
      />
      <button class="flex items-center gap-1.5 rounded-lg border border-line px-3 py-2 text-xs font-semibold hover:bg-surface-2">
        <Plus size={14} /> Add
      </button>
    </form>
    {#if error}<p class="mt-2 text-xs text-red">{error}</p>{/if}
  </section>

  <section class="rounded-xl border border-line bg-surface px-6 py-5">
    {@render card(
      "Snippet files",
      "Snippets are plain YAML files. Edits made in any editor apply automatically. Saving from KeySense rewrites the file, so comments in it are dropped.",
    )}
    <div class="mt-4 flex items-center gap-3">
      <code class="min-w-0 flex-1 truncate rounded-lg border border-line bg-bg px-3 py-2 font-mono text-xs text-text/80">{app.configDir}</code>
      <button onclick={openConfigDir} class="flex shrink-0 items-center gap-1.5 rounded-lg border border-line px-3 py-2 text-xs font-semibold hover:bg-surface-2">
        <FolderOpen size={14} /> Open folder
      </button>
    </div>
  </section>
</div>

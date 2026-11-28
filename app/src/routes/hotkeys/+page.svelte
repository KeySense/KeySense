<script lang="ts">
  import { Plus, Command } from "@lucide/svelte";
  import { app, keyParts } from "$lib/store.svelte";
  import HotkeyEditor from "$lib/HotkeyEditor.svelte";

  let editing = $state<{ packFile: string | null; index: number | null } | null>(null);
  const rows = $derived(app.packs.flatMap((p) => p.hotkeys.map((h, i) => ({ ...h, i, pack: p }))));
  const oneLine = (s: string) => s.replace(/\r?\n/g, " ↵ ").replace(/\t/g, "⇥ ");
</script>

<div class="mx-auto max-w-5xl px-8 py-7">
  <div class="mb-6 flex items-center justify-between gap-4">
    <p class="text-sm text-muted">Global shortcuts that type text wherever your cursor is.</p>
    <button
      onclick={() => (editing = { packFile: null, index: null })}
      class="flex shrink-0 items-center gap-2 rounded-xl bg-blue px-4 py-2.5 text-sm font-semibold text-white transition-colors hover:bg-[#0a82cf]"
    >
      <Plus size={16} strokeWidth={2.25} />
      New hotkey
    </button>
  </div>

  {#if app.ready && !rows.length}
    <div class="grid place-items-center rounded-2xl border border-dashed border-line px-6 py-20 text-center">
      <Command size={36} strokeWidth={1.5} class="mb-4 text-blue-soft" />
      <p class="mb-1 text-base font-semibold">No hotkeys yet</p>
      <p class="max-w-sm text-sm text-muted">Bind something like Ctrl+Alt+E to your e-mail signature, or to {"{clipboard}"} wrapped in quotes.</p>
    </div>
  {:else}
    <div class="overflow-hidden rounded-xl border border-line bg-surface">
      {#each rows as h (h.pack.file + h.i)}
        <button
          onclick={() => (editing = { packFile: h.pack.file, index: h.i })}
          class="grid w-full grid-cols-[minmax(150px,220px)_1fr_auto] items-center gap-5 border-b border-line px-5 py-3.5 text-left transition-colors last:border-b-0 hover:bg-surface-2
            {h.pack.enabled ? '' : 'opacity-50'}"
        >
          <span class="flex flex-wrap gap-1">
            {#each keyParts(h.keys) as k}
              <kbd class="rounded-md border border-line border-b-2 bg-bg px-2 py-0.5 font-mono text-xs">{k}</kbd>
            {/each}
          </span>
          <span class="truncate text-sm text-text/75">{oneLine(h.replace) || "(empty)"}</span>
          <span class="text-xs text-muted/70">{h.pack.name}</span>
        </button>
      {/each}
    </div>
  {/if}
</div>

{#if editing}
  {#key editing}
    <HotkeyEditor {...editing} onclose={() => (editing = null)} />
  {/key}
{/if}

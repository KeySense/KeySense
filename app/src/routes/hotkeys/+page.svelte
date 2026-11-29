<script lang="ts">
  import { Plus, Command, Type, Globe, Terminal } from "@lucide/svelte";
  import { app, keyParts, actionOf, type Hotkey } from "$lib/store.svelte";
  import HotkeyEditor from "$lib/HotkeyEditor.svelte";

  let editing = $state<{ packFile: string | null; index: number | null } | null>(null);
  const rows = $derived(app.packs.flatMap((p) => p.hotkeys.map((h, i) => ({ ...h, i, pack: p }))));
  const oneLine = (s: string) => s.replace(/\r?\n/g, " ↵ ").replace(/\t/g, "⇥ ");
  const icons = { replace: Type, open: Globe, run: Terminal };
  const summary = (h: Hotkey) => oneLine(h.run ?? h.open ?? h.replace ?? "") || "(empty)";
</script>

<div class="mx-auto max-w-5xl px-8 py-7">
  <div class="mb-6 flex items-center justify-between gap-4">
    <p class="text-sm text-muted">Shortcuts that type text, open links or run your scripts, from any app.</p>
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
      <p class="max-w-sm text-sm text-muted">Try Ctrl+Alt+G to search the highlighted text on Google, or Ctrl+Alt+E to type your e-mail.</p>
    </div>
  {:else}
    <div class="overflow-hidden rounded-xl border border-line bg-surface">
      {#each rows as h (h.pack.file + h.i)}
        {@const Icon = icons[actionOf(h)]}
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
          <span class="flex min-w-0 items-center gap-2.5">
            <Icon size={15} class="shrink-0 text-muted" />
            <span class="truncate font-mono text-[13px] text-text/75">{summary(h)}</span>
          </span>
          <span class="text-right text-xs text-muted/70">
            {h.pack.name}{#if h.only_in?.length}<br /><span class="font-mono text-[11px]">only {h.only_in.join(", ")}</span>{/if}
          </span>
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

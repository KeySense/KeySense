<script lang="ts">
  import { Plus, Search, TriangleAlert, Keyboard } from "@lucide/svelte";
  import { app } from "$lib/store.svelte";
  import SnippetEditor from "$lib/SnippetEditor.svelte";

  let query = $state("");
  let editing = $state<{ packFile: string | null; index: number | null } | null>(null);

  const groups = $derived.by(() => {
    const q = query.trim().toLowerCase();
    return app.packs
      .map((p) => ({
        ...p,
        rows: p.snippets
          .map((s, i) => ({ ...s, i }))
          .filter((s) => !q || s.trigger.toLowerCase().includes(q) || s.replace.toLowerCase().includes(q)),
      }))
      // Hotkey-only packs belong on the Hotkeys page, not as "Empty pack." here.
      .filter((g) => g.rows.length || (!q && !g.hotkeys.length));
  });
  const total = $derived(app.packs.reduce((n, p) => n + p.snippets.length, 0));
  const oneLine = (s: string) => s.replace(/\r?\n/g, " ↵ ").replace(/\t/g, "⇥ ");
</script>

<div class="mx-auto max-w-5xl px-8 py-7">
  <div class="mb-6 flex items-center gap-3">
    <div class="relative flex-1">
      <Search size={16} class="pointer-events-none absolute left-3.5 top-1/2 -translate-y-1/2 text-muted" />
      <input
        bind:value={query}
        placeholder="Search {total} {total === 1 ? 'snippet' : 'snippets'}"
        spellcheck="false"
        class="w-full rounded-xl border border-line bg-surface py-2.5 pl-10 pr-4 text-sm outline-none transition-colors placeholder:text-muted/70 focus:border-blue-soft/60"
      />
    </div>
    <button
      onclick={() => (editing = { packFile: null, index: null })}
      class="flex items-center gap-2 rounded-xl bg-blue px-4 py-2.5 text-sm font-semibold text-white transition-colors hover:bg-[#0a82cf]"
    >
      <Plus size={16} strokeWidth={2.25} />
      New snippet
    </button>
  </div>

  {#if app.errors.length}
    <div class="mb-6 rounded-xl border border-warn/30 bg-warn/[0.07] px-5 py-4">
      <p class="mb-2 flex items-center gap-2 text-sm font-semibold text-warn">
        <TriangleAlert size={16} />
        {app.errors.length === 1 ? "1 problem" : `${app.errors.length} problems`} in your snippet files
      </p>
      <ul class="space-y-1 font-mono text-xs leading-relaxed text-text/80">
        {#each app.errors as e}<li>{e}</li>{/each}
      </ul>
    </div>
  {/if}

  {#if app.ready && total === 0 && !app.errors.length}
    <div class="grid place-items-center rounded-2xl border border-dashed border-line px-6 py-20 text-center">
      <Keyboard size={36} strokeWidth={1.5} class="mb-4 text-blue-soft" />
      <p class="mb-1 text-base font-semibold">No snippets yet</p>
      <p class="mb-6 max-w-sm text-sm text-muted">Type a short trigger anywhere and KeySense replaces it with your text.</p>
      <button
        onclick={() => (editing = { packFile: null, index: null })}
        class="rounded-xl bg-blue px-4 py-2.5 text-sm font-semibold text-white hover:bg-[#0a82cf]"
      >
        Create your first snippet
      </button>
    </div>
  {/if}

  {#each groups as g (g.file)}
    <section class="mb-8">
      <div class="mb-2.5 flex items-baseline gap-2 px-1">
        <h2 class="text-xs font-semibold uppercase tracking-[0.14em] text-muted">{g.name}</h2>
        <span class="text-xs text-muted/60">{g.snippets.length}</span>
        {#if !g.enabled}<span class="rounded border border-line px-1.5 text-[10px] font-semibold uppercase tracking-wider text-muted">off</span>{/if}
      </div>
      <div class="overflow-hidden rounded-xl border border-line bg-surface {g.enabled ? '' : 'opacity-50'}">
        {#each g.rows as s (s.i)}
          <button
            onclick={() => (editing = { packFile: g.file, index: s.i })}
            class="grid w-full grid-cols-[minmax(90px,150px)_1fr_auto] items-center gap-5 border-b border-line px-5 py-3.5 text-left transition-colors last:border-b-0 hover:bg-surface-2"
          >
            <span class="truncate">
              <code class="rounded-md bg-blue/15 px-2 py-1 font-mono text-[13px] text-blue-soft">{s.trigger}</code>
            </span>
            <span class="truncate text-sm text-text/75"
              >{#each oneLine(s.replace).split(/(\{[^{}]*\})/) as part, k}{#if k % 2}<span class="text-blue-soft">{part}</span
                  >{:else}{part}{/if}{/each}</span
            >
            <span class="flex justify-end gap-1.5">
              {#if s.only_in?.length}
                <span title="Only expands in {s.only_in.join(', ')}" class="max-w-40 truncate rounded-md border border-line px-1.5 py-0.5 font-mono text-[10px] text-muted"
                  >only {s.only_in.join(", ")}</span
                >
              {/if}
              {#if s.word}
                <span
                  title="Waits for space or punctuation"
                  class="rounded-md border border-line px-1.5 py-0.5 text-[10px] font-semibold uppercase tracking-wider text-muted"
                  >after space</span
                >
              {/if}
            </span>
          </button>
        {:else}
          <p class="px-5 py-4 text-sm text-muted">Empty pack.</p>
        {/each}
      </div>
    </section>
  {/each}

  {#if query && !groups.length}
    <p class="py-16 text-center text-sm text-muted">Nothing matches "{query}".</p>
  {/if}
</div>

{#if editing}
  {#key editing}
    <SnippetEditor {...editing} onclose={() => (editing = null)} />
  {/key}
{/if}

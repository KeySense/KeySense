<script lang="ts">
  import { Download, Upload, Plus, Trash2, Check, Package, ShieldAlert } from "@lucide/svelte";
  import {
    app,
    approveCommands,
    createPack,
    deletePack,
    exportPack,
    importPack,
    installTemplate,
    setPackEnabled,
    templates,
    type Template,
  } from "$lib/store.svelte";

  let gallery = $state<Template[]>([]);
  templates().then((t) => (gallery = t));

  let message = $state<{ ok: boolean; text: string } | null>(null);
  let newName = $state("");
  let creating = $state(false);
  let confirmDelete = $state<string | null>(null);

  async function act(action: () => Promise<unknown>, ok?: (r: any) => string | undefined) {
    message = null;
    try {
      const r = await action();
      const text = ok?.(r);
      if (text) message = { ok: true, text };
    } catch (e) {
      message = { ok: false, text: String(e) };
    }
  }

  const installed = (t: Template) => app.packs.some((p) => p.name === t.name);
  const count = (n: number, word: string) => `${n} ${word}${n === 1 ? "" : "s"}`;

  function create(e: SubmitEvent) {
    e.preventDefault();
    act(() => createPack(newName), (f) => `Created ${f}.`).then(() => {
      if (message?.ok) {
        newName = "";
        creating = false;
      }
    });
  }
</script>

<div class="mx-auto max-w-5xl px-8 py-7">
  <div class="mb-6 flex flex-wrap items-center justify-between gap-3">
    <p class="text-sm text-muted">Each pack is one YAML file. Switch packs off to keep them without using them.</p>
    <div class="flex gap-2">
      <button
        onclick={() => act(importPack, (f) => (f ? `Imported as ${f}.` : undefined))}
        class="flex items-center gap-2 rounded-xl border border-line bg-surface px-4 py-2.5 text-sm font-semibold transition-colors hover:bg-surface-2"
      >
        <Upload size={16} /> Import
      </button>
      <button
        onclick={() => (creating = !creating)}
        class="flex items-center gap-2 rounded-xl bg-blue px-4 py-2.5 text-sm font-semibold text-white transition-colors hover:bg-[#0a82cf]"
      >
        <Plus size={16} strokeWidth={2.25} /> New pack
      </button>
    </div>
  </div>

  {#if creating}
    <form onsubmit={create} class="mb-6 flex gap-2 rounded-xl border border-line bg-surface p-3">
      <!-- svelte-ignore a11y_autofocus -->
      <input
        bind:value={newName}
        autofocus
        placeholder="Pack name, e.g. Work"
        class="flex-1 rounded-lg border border-line bg-bg px-3 py-2 text-sm outline-none focus:border-blue-soft/70"
      />
      <button disabled={!newName.trim()} class="rounded-lg bg-blue px-4 py-2 text-xs font-semibold text-white disabled:opacity-40">Create</button>
    </form>
  {/if}

  {#if message}
    <p class="mb-6 rounded-lg border px-4 py-2.5 text-sm {message.ok ? 'border-ok/30 bg-ok/10 text-ok' : 'border-red/40 bg-red/10 text-red'}">
      {message.text}
    </p>
  {/if}

  <h2 class="mb-2.5 px-1 text-xs font-semibold uppercase tracking-[0.14em] text-muted">Installed</h2>
  <div class="mb-10 grid gap-3 sm:grid-cols-2">
    {#each app.packs as p (p.file)}
      <article class="flex flex-col rounded-xl border border-line bg-surface p-5 transition-opacity {p.enabled ? '' : 'opacity-60'}">
        <div class="flex items-start justify-between gap-4">
          <div class="min-w-0">
            <h3 class="truncate font-semibold">{p.name}</h3>
            <p class="mt-0.5 font-mono text-[11px] text-muted/70">{p.file}</p>
          </div>
          <button
            role="switch"
            aria-checked={p.enabled}
            aria-label="{p.name} enabled"
            onclick={() => act(() => setPackEnabled(p.file, !p.enabled))}
            class="relative mt-0.5 h-6 w-11 shrink-0 rounded-full transition-colors {p.enabled ? 'bg-blue' : 'bg-line'}"
          >
            <span class="absolute top-0.5 size-5 rounded-full bg-white shadow transition-all {p.enabled ? 'left-[22px]' : 'left-0.5'}"></span>
          </button>
        </div>
        {#if p.description}<p class="mt-3 text-sm leading-relaxed text-muted">{p.description}</p>{/if}
        {#if p.pendingCommands.length}
          <div class="mt-4 rounded-lg border border-warn/30 bg-warn/[0.07] p-3">
            <p class="mb-2 flex items-center gap-1.5 text-xs font-semibold text-warn">
              <ShieldAlert size={14} /> Wants to run these commands on your PC
            </p>
            <ul class="mb-3 space-y-1">
              {#each p.pendingCommands as c}<li class="break-all rounded bg-bg px-2 py-1 font-mono text-[11px] text-text/85">{c}</li>{/each}
            </ul>
            <button
              onclick={() => act(() => approveCommands(p.file), () => `Approved commands in ${p.name}.`)}
              class="rounded-lg border border-warn/40 px-3 py-1.5 text-xs font-semibold text-warn hover:bg-warn/10"
            >
              I trust these, allow them
            </button>
          </div>
        {/if}
        <div class="mt-auto flex items-center gap-1 pt-4">
          <span class="mr-auto text-xs text-muted">
            {count(p.snippets.length, "snippet")}{#if p.hotkeys.length}&nbsp;· {count(p.hotkeys.length, "hotkey")}{/if}
          </span>
          <button
            onclick={() => act(() => exportPack(p.file), (ok) => (ok ? `Exported ${p.name}.` : undefined))}
            class="flex items-center gap-1.5 rounded-lg px-2.5 py-1.5 text-xs font-semibold text-muted hover:bg-surface-2 hover:text-text"
          >
            <Download size={14} /> Export
          </button>
          <button
            onclick={() => (confirmDelete === p.file ? act(() => deletePack(p.file), () => `Deleted ${p.name}.`) : (confirmDelete = p.file))}
            onblur={() => (confirmDelete = null)}
            class="flex items-center gap-1.5 rounded-lg px-2.5 py-1.5 text-xs font-semibold transition-colors
              {confirmDelete === p.file ? 'bg-red text-white' : 'text-muted hover:bg-red/10 hover:text-red'}"
          >
            <Trash2 size={14} />
            {confirmDelete === p.file ? "Delete file?" : "Delete"}
          </button>
        </div>
      </article>
    {:else}
      <p class="text-sm text-muted">No packs installed.</p>
    {/each}
  </div>

  <h2 class="mb-2.5 px-1 text-xs font-semibold uppercase tracking-[0.14em] text-muted">Templates</h2>
  <div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
    {#each gallery as t (t.id)}
      <article class="flex flex-col rounded-xl border border-dashed border-line p-5">
        <div class="mb-3 grid size-9 place-items-center rounded-lg bg-blue/15 text-blue-soft"><Package size={18} /></div>
        <h3 class="font-semibold">{t.name}</h3>
        <p class="mt-1 mb-4 text-sm leading-relaxed text-muted">{t.description}</p>
        <div class="mt-auto flex items-center justify-between">
          <span class="text-xs text-muted">
            {[t.snippets && count(t.snippets, "snippet"), t.hotkeys && count(t.hotkeys, "hotkey")].filter(Boolean).join(" · ")}
          </span>
          {#if installed(t)}
            <span class="flex h-[30px] items-center gap-1 text-xs font-semibold text-ok"><Check size={14} /> Installed</span>
          {:else}
            <button
              onclick={() => act(() => installTemplate(t.id), () => `Installed ${t.name}.`)}
              class="h-[30px] rounded-lg border border-line px-3 text-xs font-semibold hover:border-blue-soft/50 hover:text-blue-soft"
            >
              Install
            </button>
          {/if}
        </div>
      </article>
    {/each}
  </div>
</div>

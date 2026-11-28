<script lang="ts">
  import { X, Trash2, Zap, Space, CalendarDays, Clock, Clipboard, TextCursor } from "@lucide/svelte";
  import { untrack } from "svelte";
  import { app, savePack, createPack, preview, startsWithWordChar, type Snippet } from "$lib/store.svelte";

  type Props = {
    /** Pack file + index of the snippet being edited; index null = new snippet. */
    packFile: string | null;
    index: number | null;
    onclose: () => void;
  };
  let { packFile, index, onclose }: Props = $props();

  // The editor is keyed per snippet (see +page.svelte), so reading the props once is intended.
  const [original, initialFile] = untrack(() => [
    index === null ? undefined : app.packs.find((p) => p.file === packFile)?.snippets[index],
    packFile ?? app.packs[0]?.file ?? "",
  ]);
  let draft = $state<Snippet>(original ? { ...original } : { trigger: "", replace: "", word: false });
  let targetFile = $state(initialFile);
  let error = $state("");
  let saving = $state(false);
  let confirmDelete = $state(false);
  let textarea: HTMLTextAreaElement;

  const others = $derived(
    app.packs.flatMap((p) =>
      p.snippets
        .map((s, i) => ({ ...s, pack: p.name, file: p.file, i }))
        .filter((s) => !(s.file === packFile && s.i === index)),
    ),
  );
  const trigger = $derived(draft.trigger);
  const duplicate = $derived(others.find((o) => o.trigger === trigger));
  const blocks = $derived(
    !draft.word && trigger ? others.find((o) => o.trigger.length > trigger.length && o.trigger.startsWith(trigger)) : undefined,
  );
  const blockedBy = $derived(
    trigger ? others.find((o) => !o.word && o.trigger.length < trigger.length && trigger.startsWith(o.trigger)) : undefined,
  );
  const invalid = $derived(!trigger ? "A trigger is required." : duplicate ? `Already used in ${duplicate.pack}.` : "");

  // Live preview through the real Rust expander (same code the engine runs).
  let shown = $state<{ before: string; after: string; cursor: boolean }>({ before: "", after: "", cursor: false });
  $effect(() => {
    const template = draft.replace;
    const t = setTimeout(async () => {
      const r = await preview(template);
      const chars = Array.from(r.text); // Rust counts chars, not UTF-16 units
      const at = chars.length - (r.cursorBack ?? 0);
      shown = { before: chars.slice(0, at).join(""), after: chars.slice(at).join(""), cursor: r.cursorBack !== null };
    }, 120);
    return () => clearTimeout(t);
  });

  function insert(token: string) {
    const { selectionStart: a, selectionEnd: b } = textarea;
    draft.replace = draft.replace.slice(0, a) + token + draft.replace.slice(b);
    queueMicrotask(() => {
      textarea.focus();
      textarea.setSelectionRange(a + token.length, a + token.length);
    });
  }

  async function run(action: () => Promise<unknown>) {
    error = "";
    saving = true;
    try {
      await action();
      onclose();
    } catch (e) {
      error = String(e);
    } finally {
      saving = false;
    }
  }

  function withoutOriginal(file: string) {
    const p = app.packs.find((p) => p.file === file)!;
    return { ...p, snippets: p.snippets.filter((_, i) => !(file === packFile && i === index)) };
  }

  const save = () =>
    run(async () => {
      if (invalid) throw invalid;
      const clean: Snippet = { trigger: draft.trigger, replace: draft.replace, word: !!draft.word };
      const file = targetFile || (await createPack("My Snippets"));
      if (packFile && index !== null && file === packFile) {
        const p = app.packs.find((p) => p.file === file)!;
        await savePack({ ...p, snippets: p.snippets.map((s, i) => (i === index ? clean : s)) });
        return;
      }
      if (packFile && index !== null) await savePack(withoutOriginal(packFile)); // moved to another pack
      const target = app.packs.find((p) => p.file === file) ?? { file, name: "My Snippets", snippets: [] };
      await savePack({ ...target, snippets: [...target.snippets, clean] });
    });

  const remove = () => run(() => savePack(withoutOriginal(packFile!)));

  function onkeydown(e: KeyboardEvent) {
    if (e.key === "Escape") onclose();
    if (e.key === "Enter" && e.ctrlKey) save();
  }

  const vars = [
    { token: "{date}", label: "Date", icon: CalendarDays },
    { token: "{time}", label: "Time", icon: Clock },
    { token: "{clipboard}", label: "Clipboard", icon: Clipboard },
    { token: "{cursor}", label: "Cursor", icon: TextCursor },
  ];
</script>

<svelte:window {onkeydown} />

<button class="fixed inset-0 z-10 cursor-default bg-black/50 backdrop-blur-[1px]" aria-label="Close editor" onclick={onclose}></button>

<aside class="fixed inset-y-0 right-0 z-20 flex w-[460px] max-w-full flex-col border-l border-line bg-surface shadow-2xl shadow-black/60">
  <div class="flex h-16 shrink-0 items-center justify-between border-b border-line px-6">
    <h2 class="text-sm font-semibold uppercase tracking-[0.14em]">{index === null ? "New snippet" : "Edit snippet"}</h2>
    <button onclick={onclose} class="grid size-8 place-items-center rounded-lg text-muted hover:bg-surface-2 hover:text-text" aria-label="Close">
      <X size={18} />
    </button>
  </div>

  <div class="flex-1 space-y-6 overflow-y-auto px-6 py-6">
    <label class="block">
      <span class="mb-2 block text-xs font-semibold uppercase tracking-wider text-muted">Trigger</span>
      <!-- svelte-ignore a11y_autofocus -->
      <input
        bind:value={draft.trigger}
        autofocus
        spellcheck="false"
        placeholder=";sig"
        class="w-full rounded-lg border bg-bg px-3.5 py-2.5 font-mono text-[15px] outline-none transition-colors placeholder:text-muted/50
          {duplicate ? 'border-red/60' : 'border-line focus:border-blue-soft/70'}"
      />
      {#if duplicate}
        <p class="mt-2 text-xs text-red">Already used in {duplicate.pack}.</p>
      {/if}
    </label>

    <div>
      <span class="mb-2 block text-xs font-semibold uppercase tracking-wider text-muted">Fires</span>
      <div class="grid grid-cols-2 gap-1 rounded-lg border border-line bg-bg p-1">
        {#each [{ word: false, label: "Instantly", icon: Zap }, { word: true, label: "After space or punctuation", icon: Space }] as opt}
          <button
            onclick={() => (draft.word = opt.word)}
            class="flex items-center justify-center gap-2 rounded-md px-2 py-2 text-xs font-medium transition-colors
              {!!draft.word === opt.word ? 'bg-surface-2 text-text shadow-sm' : 'text-muted hover:text-text'}"
          >
            <opt.icon size={14} />
            {opt.label}
          </button>
        {/each}
      </div>
      {#if blockedBy}
        <p class="mt-2 text-xs text-red">"{blockedBy.trigger}" fires first, so this snippet can never trigger.</p>
      {:else if blocks}
        <p class="mt-2 text-xs text-warn">This fires before the longer trigger "{blocks.trigger}" can be typed. Switch to "After space".</p>
      {:else if !draft.word && trigger && startsWithWordChar(trigger)}
        <p class="mt-2 text-xs leading-relaxed text-muted">
          Also fires at the start of words beginning with "{trigger}", like "{trigger}s". A symbol prefix such as ";{trigger}" avoids that.
        </p>
      {/if}
    </div>

    <label class="block">
      <span class="mb-2 flex items-center justify-between text-xs font-semibold uppercase tracking-wider text-muted">
        Replace with
      </span>
      <textarea
        bind:this={textarea}
        bind:value={draft.replace}
        rows="7"
        spellcheck="false"
        placeholder="Best regards,&#10;Liam"
        class="w-full resize-y rounded-lg border border-line bg-bg px-3.5 py-3 font-mono text-[13px] leading-relaxed outline-none transition-colors placeholder:text-muted/50 focus:border-blue-soft/70"
      ></textarea>
      <div class="mt-2 flex flex-wrap gap-1.5">
        {#each vars as v}
          <button
            onclick={() => insert(v.token)}
            class="flex items-center gap-1.5 rounded-md border border-line px-2 py-1 text-[11px] font-medium text-muted transition-colors hover:border-blue-soft/50 hover:text-blue-soft"
          >
            <v.icon size={12} />
            {v.label}
          </button>
        {/each}
      </div>
    </label>

    <div>
      <span class="mb-2 block text-xs font-semibold uppercase tracking-wider text-muted">Preview</span>
      <div class="min-h-[72px] whitespace-pre-wrap break-words rounded-lg border border-dashed border-line px-3.5 py-3 text-[13px] leading-relaxed">
        {#if !draft.replace}
          <span class="text-muted/60">The expansion appears here.</span>
        {:else}{shown.before}{#if shown.cursor}<span class="mx-px inline-block h-[1.1em] w-[2px] translate-y-[3px] animate-pulse bg-blue-soft"></span>{/if}{shown.after}{/if}
      </div>
    </div>

    {#if app.packs.length > 1}
      <label class="block">
        <span class="mb-2 block text-xs font-semibold uppercase tracking-wider text-muted">Pack</span>
        <select bind:value={targetFile} class="w-full rounded-lg border border-line bg-bg px-3 py-2.5 text-sm outline-none focus:border-blue-soft/70">
          {#each app.packs as p}
            <option value={p.file}>{p.name}</option>
          {/each}
        </select>
      </label>
    {/if}

    {#if error}
      <p class="rounded-lg border border-red/40 bg-red/10 px-3 py-2 text-xs text-red">{error}</p>
    {/if}
  </div>

  <div class="flex shrink-0 items-center gap-2 border-t border-line px-6 py-4">
    {#if index !== null}
      <button
        onclick={() => (confirmDelete ? remove() : (confirmDelete = true))}
        onblur={() => (confirmDelete = false)}
        class="flex items-center gap-1.5 rounded-lg px-3 py-2 text-xs font-semibold transition-colors
          {confirmDelete ? 'bg-red text-white' : 'text-muted hover:bg-red/10 hover:text-red'}"
      >
        <Trash2 size={14} />
        {confirmDelete ? "Click again to delete" : "Delete"}
      </button>
    {/if}
    <span class="ml-auto hidden text-[11px] text-muted/70 sm:inline">Ctrl+Enter to save</span>
    <button onclick={onclose} class="rounded-lg px-4 py-2 text-xs font-semibold text-muted hover:bg-surface-2 hover:text-text">Cancel</button>
    <button
      onclick={save}
      disabled={!!invalid || saving}
      class="rounded-lg bg-blue px-5 py-2 text-xs font-semibold text-white transition-colors hover:bg-[#0a82cf] disabled:cursor-not-allowed disabled:opacity-40"
    >
      Save
    </button>
  </div>
</aside>

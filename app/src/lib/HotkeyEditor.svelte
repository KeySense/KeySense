<script lang="ts">
  import { untrack } from "svelte";
  import { Type, Globe, Terminal } from "@lucide/svelte";
  import { app, saveItem, removeItem, actionOf, type Hotkey, type ActionKind } from "$lib/store.svelte";
  import Drawer from "$lib/Drawer.svelte";
  import KeyRecorder from "$lib/KeyRecorder.svelte";
  import ReplaceField from "$lib/ReplaceField.svelte";
  import PackSelect from "$lib/PackSelect.svelte";
  import OnlyInApps from "$lib/OnlyInApps.svelte";

  let { packFile, index, onclose }: { packFile: string | null; index: number | null; onclose: () => void } = $props();

  // Keyed per hotkey by the page, so reading the props once is intended.
  const [from, at, original, initialFile] = untrack(() => [
    packFile,
    index,
    index === null ? undefined : app.packs.find((p) => p.file === packFile)?.hotkeys[index],
    packFile ?? app.packs[0]?.file ?? "",
  ]);
  let keys = $state(original?.keys ?? "");
  let kind = $state<ActionKind>(original ? actionOf(original) : "replace");
  // Each action keeps its own draft, so switching tabs doesn't lose what was typed.
  let replace = $state(original?.replace ?? "");
  let open = $state(original?.open ?? "https://www.google.com/search?q={selection:url}");
  let run = $state(original?.run ?? "");
  // On for new hotkeys: the default target is a search, where a selected link should just open.
  let followLinks = $state(original ? !!original.follow_links : true);
  let onlyIn = $state<string[]>(original?.only_in ?? []);
  let limited = $state(!!original?.only_in?.length);
  let targetFile = $state(initialFile);

  const taken = $derived.by(() => {
    const k = keys.toLowerCase();
    if (!k) return undefined;
    if (app.settings.pause_hotkey?.toLowerCase() === k) return "the pause shortcut";
    for (const p of app.packs.filter((p) => p.enabled))
      for (const [i, h] of p.hotkeys.entries())
        if (!(p.file === from && i === at) && h.keys.toLowerCase() === k && !h.only_in?.length && !limited) return p.name;
  });
  const canSave = $derived(!!keys && !taken && (kind !== "run" || !!run.trim()) && (kind !== "open" || !!open.trim()));

  function item(): Hotkey {
    const h: Hotkey = { keys };
    if (kind === "replace") h.replace = replace;
    if (kind === "open") h.open = open.trim();
    if (kind === "open" && followLinks) h.follow_links = true;
    if (kind === "run") h.run = run.trim();
    if (limited && onlyIn.length) h.only_in = onlyIn;
    return h;
  }

  const kinds = [
    { id: "replace", label: "Type text", icon: Type },
    { id: "open", label: "Open link", icon: Globe },
    { id: "run", label: "Run command", icon: Terminal },
  ] as const;
</script>

<Drawer
  title={at === null ? "New hotkey" : "Edit hotkey"}
  {canSave}
  {onclose}
  onsave={() => saveItem("hotkeys", from, at, targetFile, item())}
  ondelete={from && at !== null ? () => removeItem("hotkeys", from, at) : undefined}
>
  <div>
    <span class="mb-2 block text-xs font-semibold uppercase tracking-wider text-muted">Shortcut</span>
    <KeyRecorder bind:value={keys} />
    {#if taken}<p class="mt-2 text-xs text-red">Already used by {taken}.</p>{/if}
  </div>

  <div>
    <span class="mb-2 block text-xs font-semibold uppercase tracking-wider text-muted">Does</span>
    <div class="grid grid-cols-3 gap-1 rounded-lg border border-line bg-bg p-1">
      {#each kinds as k}
        <button
          type="button"
          onclick={() => (kind = k.id)}
          class="flex items-center justify-center gap-1.5 rounded-md px-2 py-2 text-xs font-medium transition-colors
            {kind === k.id ? 'bg-surface-2 text-text shadow-sm' : 'text-muted hover:text-text'}"
        >
          <k.icon size={14} />
          {k.label}
        </button>
      {/each}
    </div>
  </div>

  {#if kind === "replace"}
    <ReplaceField bind:value={replace} withSelection />
    <p class="-mt-3 text-xs leading-relaxed text-muted">
      Selection grabs whatever is highlighted, e.g. <code class="text-blue-soft">"{"{selection}"}"</code> wraps it in quotes.
    </p>
  {:else if kind === "open"}
    <ReplaceField bind:value={open} label="Open" rows={2} placeholder="https://..." withSelection typing={false} />
    <p class="-mt-3 text-xs leading-relaxed text-muted">
      Web links, mailto: links or a document on your PC. Programs can't be opened here; use Run command.
    </p>
    <label class="flex items-center justify-between gap-4">
      <span class="text-sm">If the highlighted text is a link, open it directly</span>
      <input type="checkbox" bind:checked={followLinks} class="size-4 shrink-0 accent-blue" />
    </label>
  {:else}
    <label class="block">
      <span class="mb-2 block text-xs font-semibold uppercase tracking-wider text-muted">Command</span>
      <input
        bind:value={run}
        spellcheck="false"
        placeholder="python scripts/clean.py"
        class="w-full rounded-lg border border-line bg-bg px-3.5 py-2.5 font-mono text-[13px] outline-none placeholder:text-muted/50 focus:border-blue-soft/70"
      />
    </label>
    <div class="-mt-3 space-y-1.5 rounded-lg border border-line bg-bg/60 px-3.5 py-3 text-xs leading-relaxed text-muted">
      <p>Runs in your KeySense folder. The highlighted text is sent to the command's input and in <code class="text-text/80">KEYSENSE_SELECTION</code>.</p>
      <p>Whatever the command prints is typed at the caret, so a script can rewrite the selection.</p>
    </div>
  {/if}

  <OnlyInApps bind:limited bind:value={onlyIn} what="hotkey" />

  <PackSelect bind:value={targetFile} />
</Drawer>

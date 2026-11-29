<script lang="ts">
  import { Zap, Space } from "@lucide/svelte";
  import { untrack } from "svelte";
  import { app, saveItem, removeItem, startsWithWordChar, type Snippet } from "$lib/store.svelte";
  import Drawer from "$lib/Drawer.svelte";
  import ReplaceField from "$lib/ReplaceField.svelte";
  import PackSelect from "$lib/PackSelect.svelte";
  import OnlyInApps from "$lib/OnlyInApps.svelte";

  type Props = {
    /** Pack file + index of the snippet being edited; index null = new snippet. */
    packFile: string | null;
    index: number | null;
    onclose: () => void;
  };
  let { packFile, index, onclose }: Props = $props();

  // The editor is keyed per snippet (see +page.svelte), so reading the props once is intended.
  const [from, at, original, initialFile] = untrack(() => [
    packFile,
    index,
    index === null ? undefined : app.packs.find((p) => p.file === packFile)?.snippets[index],
    packFile ?? app.packs[0]?.file ?? "",
  ]);
  let draft = $state<Snippet>(original ? { ...original } : { trigger: "", replace: "", word: false });
  let targetFile = $state(initialFile);
  let onlyIn = $state<string[]>(original?.only_in ?? []);
  let limited = $state(!!original?.only_in?.length);

  function item(): Snippet {
    const s: Snippet = { trigger: draft.trigger, replace: draft.replace, word: !!draft.word };
    if (limited && onlyIn.length) s.only_in = onlyIn;
    return s;
  }

  // Only enabled packs can collide at runtime.
  const others = $derived(
    app.packs
      .filter((p) => p.enabled)
      .flatMap((p) =>
        p.snippets.map((s, i) => ({ ...s, pack: p.name, file: p.file, i })).filter((s) => !(s.file === from && s.i === at)),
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
</script>

<Drawer
  title={at === null ? "New snippet" : "Edit snippet"}
  canSave={!!trigger && !duplicate}
  {onclose}
  onsave={() => saveItem("snippets", from, at, targetFile, item())}
  ondelete={from && at !== null ? () => removeItem("snippets", from, at) : undefined}
>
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

  <ReplaceField bind:value={draft.replace} />
  <OnlyInApps bind:limited bind:value={onlyIn} what="snippet" />
  <PackSelect bind:value={targetFile} />
</Drawer>

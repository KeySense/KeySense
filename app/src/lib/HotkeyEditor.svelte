<script lang="ts">
  import { untrack } from "svelte";
  import { app, saveItem, removeItem, type Hotkey } from "$lib/store.svelte";
  import Drawer from "$lib/Drawer.svelte";
  import KeyRecorder from "$lib/KeyRecorder.svelte";
  import ReplaceField from "$lib/ReplaceField.svelte";
  import PackSelect from "$lib/PackSelect.svelte";

  let { packFile, index, onclose }: { packFile: string | null; index: number | null; onclose: () => void } = $props();

  // Keyed per hotkey by the page, so reading the props once is intended.
  const [from, at, original, initialFile] = untrack(() => [
    packFile,
    index,
    index === null ? undefined : app.packs.find((p) => p.file === packFile)?.hotkeys[index],
    packFile ?? app.packs[0]?.file ?? "",
  ]);
  let draft = $state<Hotkey>(original ? { ...original } : { keys: "", replace: "" });
  let targetFile = $state(initialFile);

  const taken = $derived.by(() => {
    const k = draft.keys.toLowerCase();
    if (!k) return undefined;
    if (app.settings.pause_hotkey?.toLowerCase() === k) return "the pause shortcut";
    for (const p of app.packs.filter((p) => p.enabled))
      for (const [i, h] of p.hotkeys.entries())
        if (!(p.file === from && i === at) && h.keys.toLowerCase() === k) return p.name;
  });
</script>

<Drawer
  title={at === null ? "New hotkey" : "Edit hotkey"}
  canSave={!!draft.keys && !taken}
  {onclose}
  onsave={() => saveItem("hotkeys", from, at, targetFile, { keys: draft.keys, replace: draft.replace })}
  ondelete={from && at !== null ? () => removeItem("hotkeys", from, at) : undefined}
>
  <div>
    <span class="mb-2 block text-xs font-semibold uppercase tracking-wider text-muted">Shortcut</span>
    <KeyRecorder bind:value={draft.keys} />
    {#if taken}
      <p class="mt-2 text-xs text-red">Already used by {taken}.</p>
    {:else}
      <p class="mt-2 text-xs leading-relaxed text-muted">Works in any app, even with nothing typed. Typing starts once you release the keys.</p>
    {/if}
  </div>

  <ReplaceField bind:value={draft.replace} />
  <PackSelect bind:value={targetFile} />
</Drawer>

<script lang="ts">
  import type { Snippet as Children } from "svelte";
  import { X, Trash2 } from "@lucide/svelte";

  type Props = {
    title: string;
    error?: string;
    canSave: boolean;
    onclose: () => void;
    onsave: () => Promise<unknown>;
    /** Omit for new items. */
    ondelete?: () => Promise<unknown>;
    children: Children;
  };
  let { title, error = $bindable(""), canSave, onclose, onsave, ondelete, children }: Props = $props();

  let busy = $state(false);
  let confirmDelete = $state(false);

  async function run(action: () => Promise<unknown>) {
    error = "";
    busy = true;
    try {
      await action();
      onclose();
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
  const save = () => canSave && !busy && run(onsave);

  function onkeydown(e: KeyboardEvent) {
    if (e.key === "Escape") onclose();
    if (e.key === "Enter" && e.ctrlKey) save();
  }
</script>

<svelte:window {onkeydown} />

<button class="fixed inset-x-0 bottom-0 top-12 z-10 cursor-default bg-black/50 backdrop-blur-[1px]" aria-label="Close editor" onclick={onclose}></button>

<aside class="fixed bottom-0 right-0 top-12 z-20 flex w-[460px] max-w-full flex-col border-l border-line bg-surface shadow-2xl shadow-black/60">
  <div class="flex h-14 shrink-0 items-center justify-between border-b border-line px-6">
    <h2 class="text-sm font-semibold uppercase tracking-[0.14em]">{title}</h2>
    <button onclick={onclose} class="grid size-8 place-items-center rounded-lg text-muted hover:bg-surface-2 hover:text-text" aria-label="Close">
      <X size={18} />
    </button>
  </div>

  <div class="flex-1 space-y-6 overflow-y-auto px-6 py-6">
    {@render children()}
    {#if error}
      <p class="rounded-lg border border-red/40 bg-red/10 px-3 py-2 text-xs text-red">{error}</p>
    {/if}
  </div>

  <div class="flex shrink-0 items-center gap-2 border-t border-line px-6 py-4">
    {#if ondelete}
      <button
        onclick={() => (confirmDelete ? run(ondelete) : (confirmDelete = true))}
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
      disabled={!canSave || busy}
      class="rounded-lg bg-blue px-5 py-2 text-xs font-semibold text-white transition-colors hover:bg-[#0a82cf] disabled:cursor-not-allowed disabled:opacity-40"
    >
      Save
    </button>
  </div>
</aside>

<script lang="ts">
  import { X, Plus } from "@lucide/svelte";
  import { runningApps } from "$lib/store.svelte";

  let { value = $bindable(), empty = "No apps." }: { value: string[]; empty?: string } = $props();

  let running = $state<string[]>([]);
  runningApps().then((r) => (running = r));
  let typed = $state("");

  const has = (name: string) => value.some((x) => x.toLowerCase() === name.toLowerCase());
  const suggestions = $derived(running.filter((r) => !has(r)).slice(0, 8));

  function add(name: string) {
    name = name.trim();
    if (name && !has(name)) value = [...value, name];
    typed = "";
  }
</script>

<div class="flex flex-wrap gap-1.5">
  {#each value as name}
    <span class="flex items-center gap-1 rounded-lg border border-line bg-bg py-0.5 pl-2.5 pr-0.5 font-mono text-xs">
      {name}
      <button
        type="button"
        onclick={() => (value = value.filter((x) => x !== name))}
        class="grid size-6 place-items-center rounded-md text-muted hover:bg-red/10 hover:text-red"
        aria-label="Remove {name}"
      >
        <X size={12} />
      </button>
    </span>
  {:else}
    <span class="py-1 text-xs text-muted/70">{empty}</span>
  {/each}
</div>
{#if suggestions.length}
  <div class="mt-2 flex flex-wrap gap-1.5">
    {#each suggestions as name}
      <button
        type="button"
        onclick={() => add(name)}
        class="flex items-center gap-1 rounded-lg border border-dashed border-line px-2 py-0.5 font-mono text-[11px] text-muted transition-colors hover:border-blue-soft/50 hover:text-blue-soft"
      >
        <Plus size={11} />{name}
      </button>
    {/each}
  </div>
{/if}
<input
  bind:value={typed}
  onkeydown={(e) => e.key === "Enter" && (e.preventDefault(), add(typed))}
  placeholder="or type app.exe and press Enter"
  spellcheck="false"
  class="mt-2 w-full rounded-lg border border-line bg-bg px-3 py-2 font-mono text-xs outline-none focus:border-blue-soft/70"
/>

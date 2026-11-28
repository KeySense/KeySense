<script lang="ts">
  import { app } from "$lib/store.svelte";
  let { value = $bindable() }: { value: string } = $props();
</script>

{#if app.packs.length > 1}
  <label class="block">
    <span class="mb-2 block text-xs font-semibold uppercase tracking-wider text-muted">Pack</span>
    <select bind:value class="w-full rounded-lg border border-line bg-bg px-3 py-2.5 text-sm outline-none focus:border-blue-soft/70">
      {#each app.packs as p}
        <option value={p.file}>{p.name}{p.enabled ? "" : " (off)"}</option>
      {/each}
    </select>
  </label>
{/if}

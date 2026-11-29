<script lang="ts">
  import AppPicker from "$lib/AppPicker.svelte";

  type Props = { limited: boolean; value: string[]; what: string };
  let { limited = $bindable(), value = $bindable(), what }: Props = $props();
</script>

<div>
  <label class="flex items-center justify-between gap-4">
    <span class="text-xs font-semibold uppercase tracking-wider text-muted">Only in specific apps</span>
    <input type="checkbox" bind:checked={limited} class="size-4 accent-blue" />
  </label>
  {#if limited}
    <div class="mt-3"><AppPicker bind:value empty="Pick at least one app, or the {what} works everywhere." /></div>
  {/if}
</div>

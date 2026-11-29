<script lang="ts">
  import { altgrConflict, keyParts, setHotkeysSuspended } from "$lib/store.svelte";

  type Props = { value: string | null | undefined; placeholder?: string; onchange?: (keys: string) => void };
  let { value = $bindable(), placeholder = "Click to record", onchange }: Props = $props();
  let recording = $state(false);
  // Ctrl+Alt+key is AltGr on many layouts; binding it would stop that character being typed.
  let blocks = $state<string | null>(null);
  $effect(() => {
    const keys = value;
    blocks = null;
    if (keys) altgrConflict(keys).then((c) => keys === value && (blocks = c));
  });
  let hint = $state("");

  // Output format matches the Rust shortcut parser (tested in commands.rs): "ctrl+alt+k".
  function keyName(code: string) {
    const m = /^(?:Key([A-Z])|Digit(\d)|Numpad(\d))$/.exec(code);
    return m ? (m[1] ?? m[2] ?? `numpad${m[3]}`).toLowerCase() : code.toLowerCase();
  }

  function start() {
    recording = true;
    hint = "";
    setHotkeysSuspended(true); // otherwise an existing shortcut would swallow the keys
  }

  function stop() {
    if (!recording) return;
    recording = false;
    setHotkeysSuspended(false);
  }

  function onkeydown(e: KeyboardEvent) {
    if (!recording) return;
    e.preventDefault();
    e.stopPropagation();
    if (["Control", "Alt", "Shift", "Meta", "AltGraph"].includes(e.key)) return;
    if (e.key === "Escape") return stop();
    const mods = [e.ctrlKey && "ctrl", e.altKey && "alt", e.shiftKey && "shift", e.metaKey && "super"].filter(Boolean);
    const isF = /^F\d+$/.test(e.code);
    if (!mods.length && !isF) {
      hint = "Add Ctrl, Alt or Win so normal typing isn't captured.";
      return;
    }
    value = [...mods, keyName(e.code)].join("+");
    onchange?.(value);
    stop();
  }
</script>

<button
  type="button"
  onclick={start}
  onblur={stop}
  {onkeydown}
  class="flex min-h-11 w-full items-center gap-1.5 rounded-lg border bg-bg px-3 py-2 text-left transition-colors
    {recording ? 'border-blue-soft ring-2 ring-blue-soft/25' : 'border-line hover:border-muted/60'}"
>
  {#if recording}
    <span class="text-sm text-blue-soft">Press the shortcut... <span class="text-muted">(Esc to cancel)</span></span>
  {:else if value}
    {#each keyParts(value) as k}
      <kbd class="rounded-md border border-line border-b-2 bg-surface-2 px-2 py-0.5 font-mono text-xs">{k}</kbd>
    {/each}
  {:else}
    <span class="text-sm text-muted/70">{placeholder}</span>
  {/if}
</button>
{#if hint}<p class="mt-2 text-xs text-warn">{hint}</p>{/if}
{#if blocks && !recording && value}
  <p class="mt-2 text-xs leading-relaxed text-warn">
    On your keyboard {keyParts(value).join("+")} types "{blocks}". While this hotkey exists you can't type that character.
  </p>
{/if}

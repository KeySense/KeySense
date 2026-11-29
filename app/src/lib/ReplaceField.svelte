<script lang="ts">
  import { CalendarDays, Clock, Clipboard, TextCursor, TextSelect, Keyboard } from "@lucide/svelte";
  import { preview } from "$lib/store.svelte";

  type Props = {
    value: string;
    label?: string;
    rows?: number;
    placeholder?: string;
    /** Offer {selection}; only hotkeys have a selection (snippets are typed, not selected). */
    withSelection?: boolean;
    /** Typing-only variables ({cursor}, {key:...}) make no sense for a URL. */
    typing?: boolean;
  };
  let {
    value = $bindable(),
    label = "Replace with",
    rows = 7,
    placeholder = "Best regards,\nLiam",
    withSelection = false,
    typing = true,
  }: Props = $props();
  let textarea: HTMLTextAreaElement;

  // Live preview through the real Rust expander (same code the engine runs).
  let shown = $state({ before: "", after: "", cursor: false });
  $effect(() => {
    const template = value;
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
    value = value.slice(0, a) + token + value.slice(b);
    queueMicrotask(() => {
      textarea.focus();
      textarea.setSelectionRange(a + token.length, a + token.length);
    });
  }

  const vars = $derived(
    [
      withSelection && { token: typing ? "{selection}" : "{selection:url}", label: "Selection", icon: TextSelect },
      { token: "{date}", label: "Date", icon: CalendarDays },
      { token: "{time}", label: "Time", icon: Clock },
      { token: typing ? "{clipboard}" : "{clipboard:url}", label: "Clipboard", icon: Clipboard },
      typing && { token: "{cursor}", label: "Cursor", icon: TextCursor },
      typing && { token: "{key:enter}", label: "Key press", icon: Keyboard },
    ].filter((v) => !!v),
  );
</script>

<label class="block">
  <span class="mb-2 block text-xs font-semibold uppercase tracking-wider text-muted">{label}</span>
  <textarea
    bind:this={textarea}
    bind:value
    {rows}
    spellcheck="false"
    {placeholder}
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
    {#if !value}
      <span class="text-muted/60">The expansion appears here.</span>
    {:else}{shown.before}{#if shown.cursor}<span class="mx-px inline-block h-[1.1em] w-[2px] translate-y-[3px] animate-pulse bg-blue-soft"></span>{/if}{shown.after}{/if}
  </div>
</div>

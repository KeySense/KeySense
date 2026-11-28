<script lang="ts">
  import "../app.css";
  import { page } from "$app/state";
  import { Keyboard, Settings } from "@lucide/svelte";
  import { app, start, setPaused } from "$lib/store.svelte";

  let { children } = $props();
  start();

  const nav = [
    { href: "/", label: "Snippets", icon: Keyboard },
    { href: "/settings", label: "Settings", icon: Settings },
  ];
  const title = $derived(nav.find((n) => n.href === page.url.pathname)?.label ?? "KeySense");
</script>

<div class="flex h-screen overflow-hidden">
  <nav class="flex w-[76px] shrink-0 select-none flex-col items-center gap-1 border-r border-line bg-surface py-5">
    <img src="/logo.png" alt="KeySense" class="mb-6 size-9" draggable="false" />
    {#each nav as item}
      {@const active = page.url.pathname === item.href}
      <a
        href={item.href}
        class="group relative flex w-full flex-col items-center gap-1 py-2.5 text-[11px] font-medium transition-colors
          {active ? 'text-text' : 'text-muted hover:text-text'}"
      >
        {#if active}
          <span class="absolute left-0 top-2 bottom-2 w-[3px] rounded-r-full bg-blue-soft"></span>
        {/if}
        <span
          class="grid size-10 place-items-center rounded-xl transition-colors
            {active ? 'bg-blue/20 text-blue-soft' : 'group-hover:bg-surface-2'}"
        >
          <item.icon size={20} strokeWidth={1.75} />
        </span>
        {item.label}
      </a>
    {/each}
    <span class="mt-auto text-[10px] tracking-wide text-muted/70">v2.0.0</span>
  </nav>

  <div class="flex min-w-0 flex-1 flex-col">
    <header class="flex h-16 shrink-0 select-none items-center justify-between border-b border-line px-8">
      <h1 class="text-[15px] font-semibold uppercase tracking-[0.14em]">{title}</h1>
      <button
        onclick={() => setPaused(!app.paused)}
        title={app.paused ? "Resume expansion" : "Pause expansion"}
        class="flex items-center gap-2 rounded-full border px-3.5 py-1.5 text-xs font-semibold tracking-wide transition-colors
          {app.paused
          ? 'border-red/40 bg-red/10 text-red hover:bg-red/15'
          : 'border-line bg-surface hover:border-ok/40'}"
      >
        <span class="relative flex size-2">
          {#if !app.paused}
            <span class="absolute inline-flex size-full animate-ping rounded-full bg-ok opacity-50"></span>
          {/if}
          <span class="relative inline-flex size-2 rounded-full {app.paused ? 'bg-red' : 'bg-ok'}"></span>
        </span>
        {app.paused ? "PAUSED" : "ACTIVE"}
      </button>
    </header>
    <main class="min-h-0 flex-1 overflow-y-auto">
      {@render children()}
    </main>
  </div>
</div>

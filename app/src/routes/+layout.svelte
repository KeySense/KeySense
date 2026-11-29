<script lang="ts">
  import "../app.css";
  import "$lib/theme.svelte"; // applies the saved theme before first paint
  import { page } from "$app/state";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { getVersion } from "@tauri-apps/api/app";
  import { listen } from "@tauri-apps/api/event";
  import { Keyboard, Command, Package, Settings, Minus, Square, Copy, X, ArrowDownToLine } from "@lucide/svelte";
  import { app, start, setPaused, checkUpdate, installUpdate } from "$lib/store.svelte";

  let { children } = $props();
  start();

  const win = getCurrentWindow();
  let maximized = $state(false);
  let version = $state("");
  getVersion().then((v) => (version = v)); // single source: tauri.conf.json

  // Hotkey actions run in other apps; failures (bad link, script error) land here.
  let toast = $state<string | null>(null);
  listen<string>("action-error", (e) => (toast = e.payload));

  // Offline or no release yet is normal; stay quiet unless an update exists.
  let update = $state<{ version: string } | null>(null);
  let updating = $state(false);
  let updateError = $state("");
  checkUpdate().then((u) => (update = u), () => {});
  async function applyUpdate() {
    updating = true;
    updateError = "";
    try {
      await installUpdate(); // restarts the app on success
    } catch (e) {
      updateError = String(e);
      updating = false;
    }
  }
  const syncMax = async () => (maximized = await win.isMaximized());
  syncMax();
  win.onResized(syncMax);

  const nav = [
    { href: "/", label: "Snippets", icon: Keyboard },
    { href: "/hotkeys", label: "Hotkeys", icon: Command },
    { href: "/packs", label: "Packs", icon: Package },
    { href: "/settings", label: "Settings", icon: Settings },
  ];
  const title = $derived(nav.find((n) => n.href === page.url.pathname)?.label ?? "");
</script>

<div class="flex h-screen flex-col overflow-hidden">
  <!-- Custom title bar: the bar itself and the spacer are drag regions; buttons are not. -->
  <header data-tauri-drag-region class="flex h-12 shrink-0 select-none items-center border-b border-line bg-surface pl-4">
    <img src="/logo.png" alt="" class="pointer-events-none size-6" draggable="false" />
    <span class="pointer-events-none ml-2.5 text-[15px] font-semibold tracking-tight">KeySense</span>
    {#if title}
      <span class="pointer-events-none mx-3 h-4 w-px bg-line"></span>
      <span class="pointer-events-none text-xs font-semibold uppercase tracking-[0.14em] text-muted">{title}</span>
    {/if}
    <div data-tauri-drag-region class="h-full flex-1"></div>

    {#if update}
      <button
        onclick={applyUpdate}
        disabled={updating}
        title={updateError || `Download v${update.version}, install it and restart KeySense`}
        class="mr-2 flex items-center gap-1.5 rounded-full px-3 py-1 text-[11px] font-semibold tracking-wide transition-colors disabled:opacity-60
          {updateError ? 'bg-red/15 text-red' : 'bg-blue text-white hover:bg-[#0a82cf]'}"
      >
        <ArrowDownToLine size={13} />
        {updating ? "UPDATING..." : updateError ? "UPDATE FAILED, RETRY" : `UPDATE TO V${update.version}`}
      </button>
    {/if}
    <button
      onclick={() => setPaused(!app.paused)}
      title={app.paused ? "Resume expansion" : "Pause expansion"}
      class="mr-3 flex items-center gap-2 rounded-full border px-3 py-1 text-[11px] font-semibold tracking-wide transition-colors
        {app.paused ? 'border-red/40 bg-red/10 text-red hover:bg-red/15' : 'border-line bg-bg hover:border-ok/40'}"
    >
      <span class="relative flex size-2">
        {#if !app.paused}
          <span class="absolute inline-flex size-full animate-ping rounded-full bg-ok opacity-50"></span>
        {/if}
        <span class="relative inline-flex size-2 rounded-full {app.paused ? 'bg-red' : 'bg-ok'}"></span>
      </span>
      {app.paused ? "PAUSED" : "ACTIVE"}
    </button>

    <div class="flex h-full">
      <button onclick={() => win.minimize()} aria-label="Minimize" class="grid h-full w-12 place-items-center text-muted hover:bg-surface-2 hover:text-text">
        <Minus size={16} />
      </button>
      <button
        onclick={() => win.toggleMaximize()}
        aria-label={maximized ? "Restore" : "Maximize"}
        class="grid h-full w-12 place-items-center text-muted hover:bg-surface-2 hover:text-text"
      >
        {#if maximized}<Copy size={13} class="-scale-x-100" />{:else}<Square size={13} />{/if}
      </button>
      <button onclick={() => win.close()} aria-label="Close to tray" title="Close to tray" class="grid h-full w-12 place-items-center text-muted hover:bg-red hover:text-white">
        <X size={17} />
      </button>
    </div>
  </header>

  <div class="flex min-h-0 flex-1">
    <nav class="flex w-[76px] shrink-0 select-none flex-col items-center gap-1 border-r border-line bg-surface py-4">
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
          <span class="grid size-10 place-items-center rounded-xl transition-colors {active ? 'bg-blue/20 text-blue-soft' : 'group-hover:bg-surface-2'}">
            <item.icon size={20} strokeWidth={1.75} />
          </span>
          {item.label}
        </a>
      {/each}
      <span class="mt-auto text-[10px] tracking-wide text-muted/70">{version && `v${version}`}</span>
    </nav>

    <main class="min-h-0 flex-1 overflow-y-auto">
      {@render children()}
    </main>
  </div>

  {#if toast}
    <div role="alert" class="fixed bottom-5 left-1/2 z-30 flex max-w-xl -translate-x-1/2 items-start gap-3 rounded-xl border border-red/40 bg-surface px-4 py-3 shadow-2xl shadow-black/60">
      <p class="min-w-0 break-words font-mono text-xs leading-relaxed text-red">{toast}</p>
      <button onclick={() => (toast = null)} aria-label="Dismiss" class="grid size-6 shrink-0 place-items-center rounded-md text-muted hover:bg-surface-2 hover:text-text">
        <X size={14} />
      </button>
    </div>
  {/if}
</div>

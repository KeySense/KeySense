// Typed bridge to the Rust commands (src-tauri/src/commands.rs) plus the reactive app state.
// Rust owns the truth: every change goes through a command, then `state-changed` refreshes us.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type Snippet = { trigger: string; replace: string; word?: boolean; only_in?: string[] };
export type Hotkey = { keys: string; replace?: string; open?: string; run?: string; follow_links?: boolean; only_in?: string[] };
export type ActionKind = "replace" | "open" | "run";
export const actionOf = (h: Hotkey): ActionKind => (h.run != null ? "run" : h.open != null ? "open" : "replace");
export type Pack = {
  file: string;
  name: string;
  description: string;
  enabled: boolean;
  snippets: Snippet[];
  hotkeys: Hotkey[];
  pendingCommands: string[];
};
export type Settings = { exclude: string[]; disabled_packs?: string[]; pause_hotkey?: string | null };
export type Template = { id: string; name: string; description: string; snippets: number; hotkeys: number };
type StateView = {
  packs: Pack[];
  settings: Settings;
  errors: string[];
  paused: boolean;
  autostart: boolean;
  configDir: string;
};

export const app = $state<StateView & { ready: boolean }>({
  packs: [],
  settings: { exclude: [] },
  errors: [],
  paused: false,
  autostart: false,
  configDir: "",
  ready: false,
});

async function refresh() {
  Object.assign(app, await invoke<StateView>("get_state"), { ready: true });
}

let started = false;
export function start() {
  if (started) return;
  started = true;
  refresh();
  listen("state-changed", refresh);
}

export const savePack = (p: Pack) =>
  invoke("save_pack", {
    file: p.file,
    pack: { name: p.name, description: p.description, snippets: p.snippets, hotkeys: p.hotkeys },
  });
export const createPack = (name: string) => invoke<string>("create_pack", { name });
export const deletePack = (file: string) => invoke("delete_pack", { file });
export const setPackEnabled = (file: string, enabled: boolean) => invoke("set_pack_enabled", { file, enabled });
export const importPack = () => invoke<string | null>("import_pack");
export const exportPack = (file: string) => invoke<boolean>("export_pack", { file });
export const templates = () => invoke<Template[]>("templates");
export const installTemplate = (id: string) => invoke<string>("install_template", { id });
export const saveSettings = (settings: Settings) => invoke("save_settings", { settings });
export const setPaused = (paused: boolean) => invoke("set_paused", { paused });
export const setAutostart = (enabled: boolean) => invoke("set_autostart", { enabled });
export const setHotkeysSuspended = (suspended: boolean) => invoke("set_hotkeys_suspended", { suspended });
export const runningApps = () => invoke<string[]>("running_apps");
export const openConfigDir = () => invoke("open_config_dir");
export const altgrConflict = (keys: string) => invoke<string | null>("altgr_conflict", { keys });
export const approveCommands = (file: string) => invoke("approve_commands", { file });
export const checkUpdate = () => invoke<{ version: string } | null>("check_update");
export const installUpdate = () => invoke("install_update");
export const preview = (template: string) =>
  invoke<{ text: string; cursorBack: number | null }>("preview", { template });

/** Letter/digit triggers fire at a word start; symbol-prefixed ones fire anywhere (matcher.rs). */
export const startsWithWordChar = (t: string) => /^[\p{L}\p{N}]/u.test(t);

type Kind = "snippets" | "hotkeys";
const pack = (file: string) => app.packs.find((p) => p.file === file)!;

/**
 * Saves `item` as entry `index` of `from` (null = new), moving it to pack `to` if that differs.
 * Creates "My Snippets" when there is no pack yet.
 */
export async function saveItem<K extends Kind>(
  kind: K,
  from: string | null,
  index: number | null,
  to: string,
  item: Pack[K][number],
) {
  const file = to || (await createPack("My Snippets"));
  if (from && index !== null && from === file) {
    const p = pack(file);
    await savePack({ ...p, [kind]: p[kind].map((x, i) => (i === index ? item : x)) });
    return;
  }
  if (from && index !== null) await removeItem(kind, from, index);
  const p = app.packs.find((p) => p.file === file) ?? {
    file,
    name: "My Snippets",
    description: "",
    enabled: true,
    snippets: [],
    hotkeys: [],
    pendingCommands: [],
  };
  await savePack({ ...p, [kind]: [...p[kind], item] });
}

export function removeItem(kind: Kind, file: string, index: number) {
  const p = pack(file);
  return savePack({ ...p, [kind]: p[kind].filter((_, i) => i !== index) });
}

/** "ctrl+alt+k" -> ["Ctrl", "Alt", "K"] for display. */
export const keyParts = (keys: string) =>
  keys.split("+").map((k) => (k.length === 1 ? k.toUpperCase() : k[0].toUpperCase() + k.slice(1)));

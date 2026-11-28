// Typed bridge to the Rust commands (src-tauri/src/commands.rs) plus the reactive app state.
// Rust owns the truth: every change goes through a command, then `state-changed` refreshes us.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type Snippet = { trigger: string; replace: string; word?: boolean };
export type Pack = { file: string; name: string; snippets: Snippet[] };
export type Settings = { exclude: string[] };
type StateView = {
  packs: Pack[];
  settings: Settings;
  errors: string[];
  paused: boolean;
  configDir: string;
};

export const app = $state<StateView & { ready: boolean }>({
  packs: [],
  settings: { exclude: [] },
  errors: [],
  paused: false,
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
  invoke("save_pack", { file: p.file, pack: { name: p.name, snippets: p.snippets } });
export const createPack = (name: string) => invoke<string>("create_pack", { name });
export const saveSettings = (settings: Settings) => invoke("save_settings", { settings });
export const setPaused = (paused: boolean) => invoke("set_paused", { paused });
export const openConfigDir = () => invoke("open_config_dir");
export const preview = (template: string) =>
  invoke<{ text: string; cursorBack: number | null }>("preview", { template });

/** Letter/digit triggers fire at a word start; symbol-prefixed ones fire anywhere (matcher.rs). */
export const startsWithWordChar = (t: string) => /^[\p{L}\p{N}]/u.test(t);

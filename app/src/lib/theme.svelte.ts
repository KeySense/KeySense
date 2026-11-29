// UI-only preference, so it lives in the webview's storage rather than config.yml.
export type Theme = "system" | "light" | "dark";

const KEY = "keysense.theme";
const systemLight = matchMedia("(prefers-color-scheme: light)");

function stored(): Theme {
  try {
    const t = localStorage.getItem(KEY);
    if (t === "light" || t === "dark") return t;
  } catch {}
  return "system";
}

export const theme = $state({ value: stored() });

function apply() {
  const light = theme.value === "light" || (theme.value === "system" && systemLight.matches);
  document.documentElement.dataset.theme = light ? "light" : "dark";
}

export function setTheme(t: Theme) {
  theme.value = t;
  try {
    localStorage.setItem(KEY, t);
  } catch {}
  apply();
}

systemLight.addEventListener("change", apply);
apply();

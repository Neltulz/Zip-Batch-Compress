export type ThemePreference = "system" | "light" | "dark";
const key = "theme:v1";

export function loadTheme(storage: Storage): ThemePreference {
  const value = storage.getItem(key);
  if (value === null || value === "system") return "system";
  if (value === "light" || value === "dark") return value;
  throw new Error("Invalid saved theme");
}

export function saveTheme(storage: Storage, value: ThemePreference): void {
  storage.setItem(key, value);
}

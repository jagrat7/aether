/** colors.toml keys, in the order the editor groups them. */
export const KEYS = [
  "darker", "dark", "background", "lighter",
  "accent", "selection",
  "bright", "foreground", "light", "dark-fg", "muted",
  "red", "orange", "yellow", "green", "cyan", "blue", "magenta", "brown",
] as const;

export type ColorKey = (typeof KEYS)[number];

export const GROUPS = [
  { name: "surfaces", size: 4 },
  { name: "ui", size: 2 },
  { name: "text", size: 5 },
  { name: "ansi", size: 8 },
] as const;

export type Palette = Record<ColorKey, string>;

export interface Theme {
  name: string;
  mode: "light" | "dark";
  colors: Palette;
}

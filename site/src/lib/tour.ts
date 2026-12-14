/** A rectangle on the editor screenshot, in logical px (the screenshots are 1440×900 @2x). */
export type Rect = [x: number, y: number, w: number, h: number];

const REG = {
  topbar: [0, 0, 1440, 52],
  "theme-switcher": [12, 6, 226, 36],
  "save-actions": [900, 0, 540, 52],
  "live-and-agent": [1000, 6, 240, 36],
  "left-panel-shift": [12, 60, 272, 828],
  "tone-pad": [24, 160, 248, 240],
  "shift-sliders": [24, 410, 248, 240],
  "audit-card": [12, 810, 272, 78],
  "variants-rail": [296, 60, 680, 60],
  "stage-preview": [296, 124, 848, 384],
  "app-tabs": [330, 458, 780, 42],
  "colors-deck": [296, 516, 848, 372],
  "selected-color": [1156, 60, 272, 828],
  "picker-and-fields": [1160, 150, 270, 450],
} satisfies Record<string, Rect>;

const span = (a: Rect, b: Rect): Rect => {
  const x = Math.min(a[0], b[0]), y = Math.min(a[1], b[1]);
  return [x, y, Math.max(a[0] + a[2], b[0] + b[2]) - x, Math.max(a[1] + a[3], b[1] + b[3]) - y];
};

const panel = REG["left-panel-shift"];

export const REGIONS = {
  ...REG,
  /** The Shift tab and its sliders, from the top of the left panel. */
  shift: span([panel[0], panel[1], panel[2], 1], REG["shift-sliders"]),
  /** The audit popover, opened above the audit card. */
  "audit-open": span([panel[0], REG["tone-pad"][1] + REG["tone-pad"][3] - 10, panel[2], 1], REG["audit-card"]),
} satisfies Record<string, Rect>;

export type RegionKey = keyof typeof REGIONS;
export const REGION_KEYS = Object.keys(REGIONS) as [RegionKey, ...RegionKey[]];

/** Screenshots that cross-fade over the base editor shot. */
export const SCENES = ["wallpaper", "apps", "audit"] as const;
export type Scene = (typeof SCENES)[number];

export interface ShotInput {
  stop: string;
  tag?: string;
  region: RegionKey;
  scene?: Scene;
}

/** What the client needs per shot to drive the camera. */
export interface Shot {
  stop: number;
  sub: number;
  tag: string;
  region: Rect;
  scene: Scene | null;
  /** The lifted card this shot shows, and which face of it. */
  card: number;
  face: 0 | 1;
}

export interface TourPlan {
  stops: string[];
  shots: Shot[];
  /** Shot indices per lifted card: one shot, or two when the card flips to a new scene. */
  cards: number[][];
}

export function planTour(inputs: ShotInput[]): TourPlan {
  const stops: string[] = [];
  const shots: Shot[] = [];
  const cards: number[][] = [];
  inputs.forEach((input, i) => {
    let stop = stops.indexOf(input.stop);
    if (stop < 0) stop = stops.push(input.stop) - 1;
    const sub = shots.filter((s) => s.stop === stop).length;
    const scene = input.scene ?? null;

    // A shot that swaps scene within its stop becomes the back face of the
    // previous shot's card, so the card flips over to it.
    const prev = cards.at(-1);
    const first = prev && shots[prev[0]];
    const flips = !!prev && prev.length === 1 && first!.stop === stop && first!.scene !== scene;
    if (flips) prev!.push(i);
    else cards.push([i]);

    shots.push({
      stop, sub, scene,
      tag: input.tag ?? input.stop,
      region: REGIONS[input.region],
      card: cards.length - 1,
      face: flips ? 1 : 0,
    });
  });
  return { stops, shots, cards };
}

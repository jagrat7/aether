import { defineCollection } from "astro:content";
import { file, glob } from "astro/loaders";
import { z } from "astro/zod";
import { KEYS } from "./lib/palette";
import { REGION_KEYS, SCENES } from "./lib/tour";

const hex = z.string().regex(/^#[0-9a-f]{6}$/i, "expected a #rrggbb color");

/** Palettes cycled through in the hero, in colors.toml key order. */
const themes = defineCollection({
  loader: file("src/data/themes.json"),
  schema: z.object({
    /** Position in the hero's cycle; the loader itself returns entries by id. */
    order: z.number().int(),
    name: z.string(),
    mode: z.enum(["light", "dark"]),
    colors: z.object(Object.fromEntries(KEYS.map((k) => [k, hex])) as Record<(typeof KEYS)[number], typeof hex>),
  }),
});

const chip = z.union([
  z.string(),
  z.object({
    label: z.string(),
    swatch: z.enum(KEYS).optional(),
    dot: z.boolean().optional(),
    toggle: z.boolean().optional(),
    kbd: z.string().optional(),
  }),
]);

/** One shot of the scroll tour per file, in filename order. Shots sharing a `stop` form one stop. */
const tour = defineCollection({
  loader: glob({ pattern: "*.md", base: "./src/content/tour" }),
  schema: z.object({
    stop: z.string(),
    tag: z.string().optional(),
    region: z.enum(REGION_KEYS),
    scene: z.enum(SCENES).optional(),
    title: z.string(),
    chips: z.array(chip).default([]),
  }),
});

export const collections = { themes, tour };

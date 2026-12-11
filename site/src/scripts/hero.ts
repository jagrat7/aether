import { hex2lab, type Lab } from "../lib/color";
import type { ColorKey, Theme } from "../lib/palette";
import { ease, reducedMotion as reduce } from "./motion";
import FS from "./field.frag.glsl?raw";
import VS from "./field.vert.glsl?raw";

const html = document.documentElement;
const hero = document.querySelector<HTMLElement>(".hero")!;
const THEMES: Theme[] = JSON.parse(hero.dataset.themes!);
const $ = (id: string) => document.getElementById(id)!;

const stripes = $("hband").querySelectorAll<HTMLElement>("i");
const nameEl = $("theme-name"), idxEl = $("theme-idx"), modeEl = $("theme-mode"), bar = $("bar");

/* ── Palette state ── */
const FIELD_KEYS: ColorKey[] = ["darker", "background", "lighter", "accent", "selection", "red", "yellow", "green", "blue", "magenta", "orange", "cyan"];
const HERO_VARS: [string, ColorKey][] = [
  ["--h-bg", "background"], ["--h-darker", "darker"], ["--h-lighter", "lighter"],
  ["--h-bright", "bright"], ["--h-fg", "foreground"], ["--h-muted", "muted"], ["--h-accent", "accent"],
  ["--h-c1", "red"], ["--h-c2", "yellow"], ["--h-c3", "blue"], ["--h-c4", "magenta"],
];
const fieldSlots = (t: Theme) => FIELD_KEYS.map((key) => hex2lab(t.colors[key]));
const MORPH = 1400, HOLD = 4200;

let k = 0;
let palFrom: Lab[] = fieldSlots(THEMES[0]), palTo = palFrom, morphStart = -1e9;
const morphT = (now: number) => Math.min(1, Math.max(0, (now - morphStart) / MORPH));
function currentPal(): Lab[] {
  const m = morphT(performance.now());
  return palTo.map((c, i) => c.map((v, j) => palFrom[i][j] + (v - palFrom[i][j]) * m) as Lab);
}

function applyTheme(i: number, instant = false) {
  k = (i + THEMES.length) % THEMES.length;
  const t = THEMES[k];
  for (const [prop, key] of HERO_VARS) hero.style.setProperty(prop, t.colors[key]);
  stripes.forEach((s) => s.style.setProperty("--c", t.colors[s.title as ColorKey]));
  nameEl.textContent = t.name;
  if (!instant) { nameEl.classList.remove("swap"); void nameEl.offsetWidth; nameEl.classList.add("swap"); }
  idxEl.textContent = String(k + 1).padStart(2, "0");
  modeEl.textContent = t.mode;
  palFrom = instant ? fieldSlots(t) : currentPal();
  palTo = fieldSlots(t);
  morphStart = instant ? -1e9 : performance.now();
  restartBar();
}

let cycleTimer = 0, heroVisible = true;
function restartBar() {
  clearTimeout(cycleTimer);
  bar.classList.remove("run"); void bar.offsetWidth;
  if (reduce.matches) return;
  bar.style.setProperty("--dur", HOLD + "ms");
  bar.classList.add("run");
  cycleTimer = window.setTimeout(() => (heroVisible && !document.hidden ? applyTheme(k + 1) : restartBar()), HOLD);
}
$("next-theme").addEventListener("click", () => applyTheme(k + 1));

/* ── WebGL2 field ── */
const UNIFORMS = ["uRes", "uTime", "uMouse", "uPull", "uA", "uB", "uMix", "uScrim", "uScale"] as const;
const canvas = document.createElement("canvas");
let gl: WebGL2RenderingContext | null = null;
const U = {} as Record<(typeof UNIFORMS)[number], WebGLUniformLocation | null>;
try {
  gl = canvas.getContext("webgl2", { antialias: false, alpha: false, premultipliedAlpha: false, preserveDrawingBuffer: true });
} catch {}
if (gl) {
  const g = gl;
  const shader = (type: number, src: string) => {
    const s = g.createShader(type)!;
    g.shaderSource(s, src); g.compileShader(s);
    if (!g.getShaderParameter(s, g.COMPILE_STATUS)) throw new Error(g.getShaderInfoLog(s) ?? "shader");
    return s;
  };
  try {
    const prog = g.createProgram();
    g.attachShader(prog, shader(g.VERTEX_SHADER, VS)); g.attachShader(prog, shader(g.FRAGMENT_SHADER, FS));
    g.linkProgram(prog);
    if (!g.getProgramParameter(prog, g.LINK_STATUS)) throw new Error(g.getProgramInfoLog(prog) ?? "link");
    g.useProgram(prog);
    g.bindBuffer(g.ARRAY_BUFFER, g.createBuffer());
    g.bufferData(g.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), g.STATIC_DRAW);
    const loc = g.getAttribLocation(prog, "p");
    g.enableVertexAttribArray(loc); g.vertexAttribPointer(loc, 2, g.FLOAT, false, 0, 0);
    for (const n of UNIFORMS) U[n] = g.getUniformLocation(prog, n);
    hero.querySelector(".field")!.prepend(canvas);
    html.classList.add("has-gl");
  } catch (e) {
    console.warn("Aether hero: WebGL unavailable, using CSS field.", e);
    gl = null;
  }
}

const copyEl = $("hero-copy");
let scrim: [number, number, number, number] = [0, 0, 0, 0], RS = 1;
function sizeField() {
  if (!gl) return;
  const r = hero.getBoundingClientRect();
  RS = Math.min(1.2, Math.max(0.75, (window.devicePixelRatio || 1) * 0.6));
  canvas.width = Math.round(r.width * RS); canvas.height = Math.round(r.height * RS);
  gl.viewport(0, 0, canvas.width, canvas.height);
  // the scrim keeps the headline block legible over the flow
  const c = copyEl.getBoundingClientRect();
  const h1 = copyEl.querySelector("h1")!.getBoundingClientRect();
  const x0 = c.left - r.left, x1 = Math.max(h1.right, c.left + 520) - r.left;
  const y0 = c.top - r.top, y1 = c.bottom - r.top;
  scrim = [((x0 + x1) / 2) * RS, (r.height - (y0 + y1) / 2) * RS, ((x1 - x0) / 2) * RS, ((y1 - y0) / 2) * RS];
  if (reduce.matches) draw(performance.now());
}

const mouse = { x: 0.72, y: 0.6, tx: 0.72, ty: 0.6, pull: 0, tpull: 0 };
hero.addEventListener("pointermove", (e) => {
  const r = hero.getBoundingClientRect();
  mouse.tx = (e.clientX - r.left) / r.width; mouse.ty = 1 - (e.clientY - r.top) / r.height; mouse.tpull = 1;
});
hero.addEventListener("pointerleave", () => (mouse.tpull = 0));

const t0 = performance.now();
function draw(now: number) {
  if (!gl) return;
  const still = reduce.matches;
  mouse.x += (mouse.tx - mouse.x) * 0.06; mouse.y += (mouse.ty - mouse.y) * 0.06; mouse.pull += (mouse.tpull - mouse.pull) * 0.04;
  gl.uniform2f(U.uRes, canvas.width, canvas.height);
  gl.uniform1f(U.uTime, still ? 12 : 12 + (now - t0) / 1000);
  gl.uniform2f(U.uMouse, mouse.x, mouse.y);
  gl.uniform1f(U.uPull, still ? 0 : mouse.pull);
  gl.uniform3fv(U.uA, palFrom.flat()); gl.uniform3fv(U.uB, palTo.flat());
  gl.uniform1f(U.uMix, still ? 1 : ease(morphT(now)));
  gl.uniform4f(U.uScrim, ...scrim);
  gl.uniform1f(U.uScale, RS);
  gl.drawArrays(gl.TRIANGLES, 0, 3);
}
function loop(now: number) {
  if (heroVisible && !document.hidden && !reduce.matches) draw(now);
  requestAnimationFrame(loop);
}
new IntersectionObserver(([e]) => (heroVisible = e.isIntersecting)).observe(hero);

/* ── Mode toggle: switches the page palette and jumps the hero to that theme ── */
const modeButtons = document.querySelectorAll<HTMLButtonElement>("[data-mode]");
const showMode = () => modeButtons.forEach((b) => b.setAttribute("aria-pressed", String(b.dataset.mode === html.dataset.theme)));
const themeFor = (mode: string | undefined) => Math.max(0, THEMES.findIndex((t) => t.mode === mode));
modeButtons.forEach((b) => b.addEventListener("click", () => {
  html.dataset.theme = b.dataset.mode;
  try { localStorage.setItem("theme", b.dataset.mode!); } catch {}
  showMode();
  applyTheme(themeFor(b.dataset.mode));
  if (reduce.matches) draw(performance.now());
}));
showMode();

let rz = 0;
const onResize = () => { cancelAnimationFrame(rz); rz = requestAnimationFrame(sizeField); };
addEventListener("resize", onResize);
reduce.addEventListener("change", () => { onResize(); applyTheme(k, true); });

applyTheme(themeFor(html.dataset.theme), true);
sizeField();
document.fonts?.ready.then(onResize);
draw(performance.now());
requestAnimationFrame(loop);

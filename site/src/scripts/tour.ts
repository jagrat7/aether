import type { Rect, Scene, TourPlan } from "../lib/tour";
import { ease, reducedMotion as reduce } from "./motion";

const $ = (id: string) => document.getElementById(id)!;
const tour = $("tour");
const stage = $("stage");
const cam = $("cam");
const veil = $("veil");
const hud = $("hud");
const hudLabel = $("hud-label");
const spot = $("spot");
const [spT, spB, spL, spR] = spot.querySelectorAll<HTMLElement>("i");
const segs = $("hud-segs").querySelectorAll<HTMLElement>("span");
const caps = [...$("caps").children] as HTMLElement[];
const overlays = [...cam.querySelectorAll<HTMLImageElement>(".ov")];

const { stops: STOPS, shots: SHOTS, cards: CARD_SHOTS }: TourPlan = JSON.parse(tour.dataset.plan!);

interface Card {
  el: HTMLElement;
  cast: HTMLElement;
  imgs: HTMLImageElement[];
  shots: number[];
  /** Lift scale at rest, and at the middle of a flip. */
  L: number;
  Lb: number;
  /** Perspective distance. */
  P: number;
  /** Last written style values, to skip redundant writes. */
  last: Record<string, string>;
}
const CARDS: Card[] = [...$("lifts").children].map((el, ci) => ({
  el: el as HTMLElement,
  cast: el.querySelector<HTMLElement>(".cast")!,
  imgs: [...el.querySelectorAll("img")],
  shots: CARD_SHOTS[ci],
  L: 1, Lb: 1, P: 1, last: {},
}));
const put = (c: Card, key: string, el: HTMLElement, prop: "visibility" | "transform" | "opacity", v: string) => {
  if (c.last[key] !== v) { c.last[key] = v; el.style[prop] = v; }
};

/** A camera keyframe: scale s, with screenshot point F placed at screen point P. */
interface Keyframe {
  kind: "ov" | "shot";
  s: number;
  F: [number, number];
  P: [number, number];
  R: Rect;
  dim: number;
  scene: Scene | null;
  i?: number;
  stop?: number;
  card?: number;
  face?: number;
  dir?: [number, number];
  below?: boolean;
}
interface Segment { type: "hold" | "move"; i: number; len: number; start: number; same?: boolean }

const FW = 2880, FH = 1800, PX = 2;
let W = 0, H = 0, KF: Keyframe[] = [], SEG: Segment[] = [], total = 0;

function layout() {
  W = stage.clientWidth; H = stage.clientHeight;
  const wide = W >= 1180;
  const m = wide ? Math.max(40, W * 0.045) : 16;
  const capW = wide ? Math.min(380, Math.max(320, W * 0.27)) : Math.min(W - 2 * m, 520);
  const s0 = Math.min((W - 2 * m) / FW, (H - (wide ? 150 : 120)) / FH);
  // phones: the zoomed-out frame sits near the top instead of floating mid-screen
  const p0 = W < 700 ? Math.min(H / 2, 40 + (s0 * FH) / 2) : H / 2 - (wide ? 10 : 0);
  const ov: Keyframe = { kind: "ov", s: s0, F: [FW / 2, FH / 2], P: [W / 2, p0], R: [0, 0, FW, FH], dim: 0, scene: null };
  KF = [ov];
  SHOTS.forEach((sh, i) => {
    const R = sh.region.map((v) => v * PX) as Rect;
    const cx = R[0] + R[2] / 2;
    const cap = caps[i];
    cap.style.setProperty("--cw", capW + "px");
    const capH = cap.offsetHeight;
    const below = !wide || R[2] / R[3] > 5;
    const maxS = 1.08;
    let s: number, P: [number, number], capX: number, capY: number, dir: [number, number];
    if (!below) {
      const right = cx < FW / 2; // caption sits opposite the region
      const boxW = W - capW - m * 3;
      const boxH = H - 2 * Math.max(m, 72);
      s = Math.min((boxW * 0.94) / R[2], (boxH * 0.94) / R[3], maxS);
      const boxX = right ? m : m * 2 + capW;
      P = [boxX + boxW / 2, H / 2 - 8];
      const rx = P[0] - (s * R[2]) / 2, rw = s * R[2];
      capX = right ? Math.min(W - m - capW, rx + rw + Math.max(m, 48)) : Math.max(m, rx - capW - Math.max(m, 48));
      capY = Math.min(H - capH - 72, Math.max(m, H / 2 - capH / 2 - 8));
      dir = [right ? 1 : -1, 0];
    } else {
      const top = wide ? 96 : 64, gap = wide ? 36 : 20, bottom = wide ? 90 : 72;
      const boxW = W - 2 * m;
      const boxH = Math.max(140, H - top - gap - capH - bottom);
      s = Math.min((boxW * (wide ? 0.86 : W < 700 ? 1 : 0.9)) / R[2], boxH / R[3], maxS);
      const rh = s * R[3];
      const y0 = Math.max(top, (H - bottom + 24 - (rh + gap + capH)) / 2);
      P = [W / 2, y0 + rh / 2];
      capX = (W - capW) / 2; capY = y0 + rh + gap;
      dir = [0, 1];
    }
    cap.style.left = capX + "px"; cap.style.top = capY + "px";
    KF.push({ kind: "shot", i, stop: sh.stop, card: sh.card, face: sh.face, s, F: [R[0] + R[2] / 2, R[1] + R[3] / 2], P, R, dim: 1, scene: sh.scene, dir, below });
  });
  KF.push({ ...ov });

  /* Lift depth per card. The card grows by L at rest and by Lb mid-flip; when the caption sits
     below, the perspective is chosen so the flip's near edge stays clear of the caption. */
  const phone = W < 700;
  CARDS.forEach((c) => {
    const holds = c.shots.map((si) => KF[si + 1]);
    const below = holds.some((h) => h.below);
    const sw = Math.max(...holds.map((h) => h.s * h.R[2])), sh = Math.max(...holds.map((h) => h.s * h.R[3]));
    const budget = below ? (wide ? 36 : 20) - 8 : Math.max(24, (H - sh) / 2 - 48);
    const G = 1 + (2 * budget) / sh;
    const flip = c.shots.length > 1;
    c.L = Math.min(phone ? 1.035 : 1.05, 1 + (G - 1) * 0.45, 1 + 60 / sw);
    c.Lb = flip ? Math.max(c.L, Math.min(phone ? 1.06 : 1.1, 1 + (G - 1) * 0.6)) : c.L;
    const w = Math.max(...holds.map((h) => h.R[2]));
    c.P = Math.max(3 * w, flip ? w / (2 * (1 / c.Lb - 1 / G)) : 0);
    c.el.style.setProperty("--u", (1 / holds[0].s).toFixed(4));
    c.last = {};
  });

  // timeline, in px of scroll
  SEG = []; total = 0;
  KF.forEach((kf, i) => {
    const hold = kf.kind === "ov" ? (i === 0 ? 0.25 : 0.45) : 0.55;
    SEG.push({ type: "hold", i, len: hold * H, start: total }); total += hold * H;
    if (i < KF.length - 1) {
      const nx = KF[i + 1];
      const same = kf.kind === "shot" && nx.kind === "shot" && kf.stop === nx.stop;
      const len = (same ? 0.6 : 0.95) * H;
      SEG.push({ type: "move", i, same, len, start: total }); total += len;
    }
  });
  tour.style.height = total + H + "px";
  target = current = clampP(-tour.getBoundingClientRect().top);
  render(current);
}

const lerp = (a: number, b: number, t: number) => a + (b - a) * t;
const sm = (a: number, b: number, x: number) => { const t = Math.min(1, Math.max(0, (x - a) / (b - a))); return t * t * (3 - 2 * t); };
const clampP = (p: number) => Math.min(total, Math.max(0, p));
const sceneOpacity = (kf: Keyframe, name: string | undefined) => (kf.scene === name ? 1 : 0);

interface Lift { l: number; f: number; box: Rect; bump?: number; L?: number }

function render(p: number) {
  const seg = SEG.find((sg) => p < sg.start + sg.len) ?? SEG[SEG.length - 1];
  const t = Math.min(1, Math.max(0, (p - seg.start) / seg.len));
  const A = KF[seg.i], B = seg.type === "move" ? KF[seg.i + 1] : A;
  const e = seg.type === "move" ? ease(t) : 0;
  const withOv = A.kind === "ov" || B.kind === "ov";
  const pull = seg.type === "move" && !withOv ? (seg.same ? 0.04 : 0.2) : 0;
  const s = Math.exp(lerp(Math.log(A.s), Math.log(B.s), e)) * (1 - pull * Math.sin(Math.PI * e));
  const F = [lerp(A.F[0], B.F[0], e), lerp(A.F[1], B.F[1], e)];
  const P = [lerp(A.P[0], B.P[0], e), lerp(A.P[1], B.P[1], e)];
  const tx = P[0] - s * F[0], ty = P[1] - s * F[1];
  const R = A.R.map((v, j) => lerp(v, B.R[j], e)) as Rect;

  /* Lift: each card rises as the camera arrives at its shot and settles flush as it leaves.
     Within a card, moving to the next shot turns the card over (face 0 → face 1). */
  const flipMove = seg.type === "move" && A.kind === "shot" && B.kind === "shot" && A.card === B.card;
  const fp = flipMove ? ease(Math.min(1, Math.max(0, (t - 0.08) / 0.84))) : 0;
  const lifts = new Map<number, Lift>();
  // a card whose box changes (Audit card → popover) grows mostly while it is edge-on
  const fbox = flipMove ? (A.R.map((v, j) => lerp(v, B.R[j], sm(0.25, 0.75, fp))) as Rect) : R;
  if (seg.type === "hold") { if (A.kind === "shot") lifts.set(A.card!, { l: 1, f: A.face!, box: A.R }); }
  else if (flipMove) lifts.set(A.card!, { l: 1, f: lerp(A.face!, B.face!, fp), bump: Math.sin(Math.PI * fp), box: fbox });
  else {
    if (A.kind === "shot") lifts.set(A.card!, { l: 1 - sm(0, 0.3, t), f: A.face!, box: A.R });
    if (B.kind === "shot") lifts.set(B.card!, { l: sm(0.62, 1, t), f: B.face!, box: B.R });
  }
  let lead: Lift | null = null;
  lifts.forEach((v, ci) => {
    v.L = 1 + (CARDS[ci].L - 1) * v.l + (CARDS[ci].Lb - CARDS[ci].L) * (v.bump || 0);
    if (!lead || v.l > lead.l) lead = v;
  });
  const lc = lead as Lift | null;

  // the board recedes a touch under the lifted card, about the card's centre
  const rec = lc ? 1 - (W < 700 ? 0.015 : 0.025) * lc.l : 1;
  const cx = lc ? tx + s * (lc.box[0] + lc.box[2] / 2) : 0, cy = lc ? ty + s * (lc.box[1] + lc.box[3] / 2) : 0;
  const bs = s * rec, btx = cx + rec * (tx - cx), bty = cy + rec * (ty - cy);
  cam.style.transform = `translate3d(${btx.toFixed(2)}px, ${bty.toFixed(2)}px, 0) scale(${bs.toFixed(5)})`;

  CARDS.forEach((c, ci) => {
    const v = lifts.get(ci);
    const on = !!v && v.l > 0.001;
    put(c, "vis", c.el, "visibility", on ? "visible" : "hidden");
    if (!v || !on) return;
    const [bx, by, bw, bh] = v.box;
    const size = `${bw}x${bh}`;
    if (c.last.size !== size) {
      c.last.size = size;
      c.el.style.width = bw + "px"; c.el.style.height = bh + "px";
      c.imgs.forEach((img) => (img.style.transform = `translate3d(${-bx}px, ${-by}px, 0)`));
    }
    const z = c.P * (1 - 1 / v.L!);
    put(c, "tf", c.el, "transform",
      `translate3d(${(tx + s * bx).toFixed(2)}px, ${(ty + s * by).toFixed(2)}px, 0) scale(${s.toFixed(5)}) ` +
      `translate3d(${bw / 2}px, ${bh / 2}px, 0) perspective(${c.P.toFixed(0)}px) translate3d(0, 0, ${z.toFixed(2)}px) ` +
      `rotateY(${(v.f * 180).toFixed(2)}deg) translate3d(${-bw / 2}px, ${-bh / 2}px, 0)`);
    put(c, "cast", c.cast, "opacity", v.l.toFixed(3));
    const lo = v.l.toFixed(3);
    if (c.last.lo !== lo) { c.last.lo = lo; c.el.style.setProperty("--lo", lo); }
  });

  // spotlight follows the (interpolated) region, grown to the lifted card
  const g = lc ? lc.L! : 1, pad = 12;
  const hw = (s * fbox[2] * g) / 2 + pad, hh = (s * fbox[3] * g) / 2 + pad;
  const rcx = tx + s * (fbox[0] + fbox[2] / 2), rcy = ty + s * (fbox[1] + fbox[3] / 2);
  const x0 = rcx - hw, y0 = rcy - hh, x1 = rcx + hw, y1 = rcy + hh;
  let dim = lerp(A.dim, B.dim, e);
  if (seg.type === "move" && !seg.same && !withOv) dim *= 1 - 0.92 * Math.sin(Math.PI * e);
  /* mid-flip the board under the turning card is covered by a full veil, so only the card reads;
     spot and veil compose to the same dim outside the hole: 1 - (1 - a)(1 - b) = D */
  const D = dim * 0.84, b = D * (flipMove ? Math.min(1, 1.6 * Math.sin(Math.PI * fp)) : 0);
  spot.style.opacity = (1 - (1 - D) / (1 - b)).toFixed(3);
  veil.style.opacity = b.toFixed(3);
  if (dim > 0.001) {
    spT.style.transform = `translate3d(0, ${(y0 - 2 * H).toFixed(1)}px, 0)`;
    spB.style.transform = `translate3d(0, ${y1.toFixed(1)}px, 0)`;
    spL.style.transform = `translate3d(${(x0 - 2 * W).toFixed(1)}px, 0, 0)`;
    spR.style.transform = `translate3d(${x1.toFixed(1)}px, 0, 0)`;
  }

  // scene crossfades: at the flip's midpoint, or between stops once the old card has settled
  const mixT = seg.type === "hold" ? 0 : flipMove ? sm(0.46, 0.54, fp) : sm(0.3, 0.6, t);
  overlays.forEach((img) => {
    const n = img.dataset.scene;
    img.style.opacity = lerp(sceneOpacity(A, n), sceneOpacity(B, n), mixT).toFixed(3);
  });

  // captions
  caps.forEach((cap, ci) => {
    let v = 0;
    const kfi = ci + 1;
    if (seg.type === "hold" && seg.i === kfi) v = 1;
    else if (seg.type === "move" && seg.i === kfi) v = 1 - sm(0, seg.same ? 0.45 : 0.32, t);
    else if (seg.type === "move" && seg.i + 1 === kfi) v = sm(seg.same ? 0.55 : 0.7, 1, t);
    const dir = KF[kfi].dir!;
    const off = (1 - v) * 32;
    cap.style.opacity = v.toFixed(3);
    cap.style.transform = `translate3d(${(dir[0] * off).toFixed(1)}px, ${(dir[1] * off).toFixed(1)}px, 0)`;
    const vis = v > 0.001 ? "visible" : "hidden";
    if (cap.style.visibility !== vis) cap.style.visibility = vis;
  });

  // hud
  const cur = seg.type === "hold" ? A : t < 0.5 ? A : B;
  const hv = Math.min(1, Math.max(0, p / (0.25 * H) - 0.2)) * Math.min(1, Math.max(0, (total - p) / (0.45 * H)));
  hud.style.opacity = hv.toFixed(3);
  const stopIdx = cur.kind === "shot" ? cur.stop! : p > total / 2 ? STOPS.length : -1;
  const label = cur.kind === "shot"
    ? `<b>${String(cur.stop! + 1).padStart(2, "0")}</b>${SHOTS[cur.i!].tag}`
    : p > total / 2 ? "<b>✓</b>That's the studio" : "<b>00</b>Overview";
  if (hudLabel.innerHTML !== label) hudLabel.innerHTML = label;
  // per-stop fill
  segs.forEach((sg, si) => {
    const shotsOf = KF.map((kf, idx) => (kf.kind === "shot" && kf.stop === si ? idx : -1)).filter((x) => x >= 0);
    const startP = SEG.find((x) => x.type === "hold" && x.i === shotsOf[0])!.start;
    const last = SEG.find((x) => x.type === "hold" && x.i === shotsOf[shotsOf.length - 1])!;
    const f = Math.min(1, Math.max(0, (p - startP) / Math.max(1, last.start + last.len - startP)));
    sg.style.setProperty("--p", si < stopIdx ? "1" : f.toFixed(3));
  });
}

let target = 0, current = 0, running = false, tourOn = false;
function tick() {
  target = clampP(-tour.getBoundingClientRect().top);
  current += (target - current) * 0.2;
  if (Math.abs(target - current) < 0.3) current = target;
  render(current);
  if (tourOn || current !== target) requestAnimationFrame(tick); else running = false;
}
function wake() { if (!running && !reduce.matches) { running = true; requestAnimationFrame(tick); } }
new IntersectionObserver(([e]) => { tourOn = e.isIntersecting; if (tourOn) wake(); }, { rootMargin: "50% 0px" }).observe(tour);
addEventListener("scroll", wake, { passive: true });

let rz = 0;
const onResize = () => { cancelAnimationFrame(rz); rz = requestAnimationFrame(() => { if (!reduce.matches) layout(); }); };
addEventListener("resize", onResize);
reduce.addEventListener("change", onResize);

if (!reduce.matches) layout();
document.fonts?.ready.then(onResize);

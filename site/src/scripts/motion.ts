/** Cubic ease-in-out. */
export const ease = (x: number) => (x < 0.5 ? 4 * x * x * x : 1 - (-2 * x + 2) ** 3 / 2);

export const reducedMotion = matchMedia("(prefers-reduced-motion: reduce)");

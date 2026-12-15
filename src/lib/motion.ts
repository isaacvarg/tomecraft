// Shared motion: the page turn between steps and the wobble on a click.
// Everything here does nothing when the system asks for reduced motion.
import type { TransitionConfig } from "svelte/transition";

export const reducedMotion = () =>
  typeof window !== "undefined" && window.matchMedia("(prefers-reduced-motion: reduce)").matches;

const easeInOut = (t: number) => (t < 0.5 ? 4 * t ** 3 : 1 - (-2 * t + 2) ** 3 / 2);
const easeOut = (t: number) => 1 - (1 - t) ** 3;

export const TURN_MS = 480;

/**
 * Turns between steps like leaves of a book, with the spine on the left. Going
 * forward the old step lifts off and turns away; going back it turns in again
 * on top. The other step lies flat underneath.
 */
export function turnPage(
  _node: Element,
  forward: () => boolean,
  { direction }: { direction?: "in" | "out" | "both" } = {},
): TransitionConfig {
  if (reducedMotion()) return { duration: 0 };
  const turning = (direction === "out") === forward();
  if (turning) {
    return {
      duration: TURN_MS,
      css: (t) => {
        const open = easeInOut(1 - t); // 0 = flat, 1 = turned all the way
        return `z-index: 2; transform-origin: 0 45vh; opacity: ${Math.min(1, (1 - open) * 3.5)};
          transform: perspective(3600px) rotateY(${-88 * open}deg);`;
      },
    };
  }
  return {
    duration: TURN_MS,
    css: (t) => {
      const shown = easeOut(t);
      return `z-index: 1; transform-origin: 50% 45vh; opacity: ${Math.min(1, shown * 1.6)};
        transform: scale(${0.975 + 0.025 * shown});`;
    },
  };
}

/** The scissors run down the page, leaving the cut line behind them. */
export function snip(_node: Element): TransitionConfig {
  return {
    duration: reducedMotion() ? 0 : 260,
    css: (t) => `clip-path: inset(-12px -12px ${(1 - easeInOut(t)) * 100}% -12px);`,
  };
}

/** A jelly wobble as a pressed button lets go. Moves by pixels, so big buttons don't lurch. */
export function wobble(el: HTMLElement) {
  if (reducedMotion()) return;
  const { width, height } = el.getBoundingClientRect();
  const squash = (x: number, y: number) =>
    `scale(${1 + Math.min(0.12, x / Math.max(width, 1))}, ${1 + Math.min(0.12, y / Math.max(height, 1))})`;
  el.animate(
    [
      { transform: squash(-4, -3) },
      { transform: squash(6, -3), offset: 0.3 },
      { transform: squash(-3, 3), offset: 0.55 },
      { transform: squash(1.5, -1), offset: 0.78 },
      { transform: "none" },
    ],
    { duration: 420, easing: "ease-out" },
  );
  el.querySelector("svg")?.animate(
    [
      { transform: "rotate(0)" },
      { transform: "rotate(-13deg)", offset: 0.25 },
      { transform: "rotate(9deg)", offset: 0.55 },
      { transform: "rotate(-4deg)", offset: 0.8 },
      { transform: "rotate(0)" },
    ],
    { duration: 480, easing: "ease-out" },
  );
}

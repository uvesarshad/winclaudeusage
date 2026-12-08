// Flyout open/close motion, driven by the `flyout-shown` / `flyout-hiding`
// events from Rust (src-tauri/src/flyout.rs). Uses the Web Animations API so the
// animations can be replayed on every open without re-rendering anything.
//
// Open: the cards rise in from the taskbar side with a short stagger, the usage
// bars grow from empty and the sparkline wipes in left to right.
// Close: the whole content fades and drifts toward the taskbar; it stays at
// opacity 0 (fill: forwards) so the next open's first frame is blank rather than
// a flash of the old content. Rust hides the window HIDE_DELAY (130 ms) later, so
// EXIT_MS must stay below that.
//
// Reduced motion: opacity only, no movement, no stagger, no bar growth.

export type Edge = "bottom" | "top" | "left" | "right";

export const ENTER_MS = 260;
export const EXIT_MS = 110;
const STAGGER_MS = 28;
const MAX_STAGGERED = 8;
const DISTANCE = 10;

const EASE_OUT = "cubic-bezier(0.16, 1, 0.3, 1)";
const EASE_IN = "cubic-bezier(0.4, 0, 1, 1)";

const reduced = () => typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
const canAnimate = (el: Element | undefined): el is HTMLElement => !!el && typeof (el as HTMLElement).animate === "function";

/** Offset (px) the content starts from / leaves toward, i.e. the taskbar side. */
function offset(edge: Edge, d: number): string {
  switch (edge) {
    case "top": return `translateY(${-d}px)`;
    case "left": return `translateX(${-d}px)`;
    case "right": return `translateX(${d}px)`;
    default: return `translateY(${d}px)`;
  }
}

/** Visible blocks of the content column, in order. Sections are `display:
 *  contents`, and a wrapper marked `data-stagger` (the usage cards) is opened up
 *  so each card rises on its own beat. */
function blocks(parent: HTMLElement): HTMLElement[] {
  const out: HTMLElement[] = [];
  for (const el of Array.from(parent.children) as HTMLElement[]) {
    if (getComputedStyle(el).display === "contents" || el.hasAttribute("data-stagger")) out.push(...blocks(el));
    else out.push(el);
  }
  return out;
}

let exit: Animation | null = null;

export function playEnter(content: HTMLElement | undefined, edge: Edge) {
  if (!canAnimate(content)) return;
  exit?.cancel();
  exit = null;

  if (reduced()) {
    content.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 120, easing: "linear" });
    return;
  }

  content.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 160, easing: "linear" });
  blocks(content).forEach((el, i) => {
    el.animate(
      [{ opacity: 0, transform: offset(edge, DISTANCE) }, { opacity: 1, transform: "none" }],
      { duration: ENTER_MS, delay: Math.min(i, MAX_STAGGERED) * STAGGER_MS, easing: EASE_OUT, fill: "backwards" },
    );
  });

  for (const fill of Array.from(content.querySelectorAll<HTMLElement>(".fill"))) {
    const to = fill.style.width;
    if (!to || to === "0%") continue;
    fill.animate([{ width: "0%" }, { width: to }], { duration: 600, delay: 90, easing: EASE_OUT, fill: "backwards" });
  }

  for (const svg of Array.from(content.querySelectorAll<SVGElement>(".spark svg"))) {
    svg.animate(
      [{ clipPath: "inset(0 100% 0 0)" }, { clipPath: "inset(0 0 0 0)" }],
      { duration: 700, delay: 120, easing: EASE_OUT, fill: "backwards" },
    );
  }
}

export function playExit(content: HTMLElement | undefined, edge: Edge) {
  if (!canAnimate(content)) return;
  exit?.cancel();
  const to = reduced() ? { opacity: 0 } : { opacity: 0, transform: offset(edge, DISTANCE / 2) };
  exit = content.animate([{ opacity: 1, transform: "none" }, to], { duration: EXIT_MS, easing: EASE_IN, fill: "forwards" });
}

import { useEffect, useRef, useState } from "react";
import { drawMachine, type Palette } from "./draw";
import { THEME_EVENT } from "../theme/theme";
import { BOX, MOVING_PARTS, T, VIEW, W, focusX, lerp } from "./timeline";

/** Below this width the whole machine would be too small, so the camera follows the action. */
const FIT_WIDTH = 1000;
const NARROW_HEIGHT = 400;

function palette(el: HTMLElement): Palette {
  const css = getComputedStyle(el);
  const v = (name: string) => css.getPropertyValue(name).trim();
  return { paper: v("--paper"), ink: v("--ink"), muted: v("--muted"), faint: v("--faint"), accent: v("--accent"), mono: v("--font-mono") };
}

type Run = "idle" | "running" | "done";

/**
 * A machine of 2,417 moving parts whose only job is to tick one box. Click
 * the box (or focus it and press Enter) and the click runs down a wire to the
 * motor, then through the whole chain until a plotter draws the tick.
 */
export function Machine() {
  const wrap = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const [run, setRun] = useState<Run>("idle");
  const state = useRef({ startedAt: 0, hover: false, camera: BOX.c.x, run: "idle" as Run });

  useEffect(() => {
    const el = canvas.current;
    const host = wrap.current;
    const btn = button.current;
    if (!el || !host || !btn) return;
    const ctx = el.getContext("2d");
    if (!ctx) return;
    let colors = palette(host);
    let size = { w: 0, h: 0, scale: 1, narrow: false };
    let frame = 0;
    let visible = true;
    const reduced = matchMedia("(prefers-reduced-motion: reduce)");
    const scheme = matchMedia("(prefers-color-scheme: dark)");
    const onScheme = () => (colors = palette(host));
    scheme.addEventListener("change", onScheme);
    document.addEventListener(THEME_EVENT, onScheme);

    const resize = () => {
      const w = host.clientWidth;
      const narrow = w < FIT_WIDTH;
      const h = narrow ? NARROW_HEIGHT : Math.round((w * VIEW.height) / W);
      const scale = h / VIEW.height;
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      el.width = Math.round(w * dpr);
      el.height = Math.round(h * dpr);
      el.style.height = `${h}px`;
      size = { w, h, scale, narrow };
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    };
    const observer = new ResizeObserver(resize);
    observer.observe(host);
    resize();
    const seen = new IntersectionObserver(([entry]) => (visible = entry?.isIntersecting ?? true));
    seen.observe(host);

    const tick = (now: number) => {
      frame = requestAnimationFrame(tick);
      if (!visible) return;
      const s = state.current;
      const started = s.run !== "idle";
      const t = started ? (now - s.startedAt) / 1000 : -1;
      if (s.run === "running" && t >= T.done + 0.6) {
        s.run = "done";
        setRun("done");
      }
      // The camera: the whole machine when it fits, else follow what's moving.
      const viewW = size.w / size.scale;
      const target = size.narrow ? Math.min(Math.max(focusX(t, started), viewW / 2), W - viewW / 2) : W / 2;
      s.camera = reduced.matches ? target : lerp(s.camera, target, 0.08);
      const ox = size.w / 2 - s.camera * size.scale;
      ctx.save();
      ctx.clearRect(0, 0, size.w, size.h);
      ctx.translate(ox, -VIEW.top * size.scale);
      ctx.scale(size.scale, size.scale);
      drawMachine(ctx, { t, clock: now / 1000, started, hover: s.hover }, colors);
      ctx.restore();
      // Keep the real button over the drawn box.
      const box = BOX.size * size.scale + 24;
      btn.style.width = btn.style.height = `${Math.max(box, 48)}px`;
      btn.style.left = `${ox + BOX.c.x * size.scale}px`;
      btn.style.top = `${(BOX.c.y - VIEW.top) * size.scale}px`;
    };
    frame = requestAnimationFrame(tick);
    return () => {
      cancelAnimationFrame(frame);
      observer.disconnect();
      seen.disconnect();
      scheme.removeEventListener("change", onScheme);
      document.removeEventListener(THEME_EVENT, onScheme);
    };
  }, []);

  const start = () => {
    const s = state.current;
    if (s.run === "running") return;
    const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
    // With reduced motion, skip straight to the result.
    s.startedAt = performance.now() - (reduced ? (T.done + 1) * 1000 : 0);
    s.run = "running";
    setRun("running");
  };

  return (
    <section className="www-machine" aria-labelledby="machine-status">
      <div className="www-machine-stage" ref={wrap}>
        <canvas ref={canvas} aria-hidden="true" />
        <button
          ref={button}
          type="button"
          className="www-machine-box"
          role="checkbox"
          aria-checked={run === "done"}
          aria-label="Tick the box"
          disabled={run === "running"}
          onClick={start}
          onPointerEnter={() => (state.current.hover = true)}
          onPointerLeave={() => (state.current.hover = false)}
        />
      </div>
      <div className="www-machine-status">
        <p id="machine-status" aria-live="polite">
          {run === "done" ? (
            <>
              <strong>1 box ticked</strong> in {T.done.toFixed(1)} seconds, by {MOVING_PARTS.toLocaleString("en")} moving parts.
            </>
          ) : run === "running" ? (
            <>
              <strong>Ticking the box.</strong> Please stand clear of the machine.
            </>
          ) : (
            <>
              <strong>1 box, unticked.</strong> {MOVING_PARTS.toLocaleString("en")} moving parts standing by.
            </>
          )}
        </p>
        {run === "done" ? (
          <button type="button" className="www-link-button" onClick={start}>
            Run it again
          </button>
        ) : null}
      </div>
    </section>
  );
}

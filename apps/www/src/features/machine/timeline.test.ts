import { describe, expect, it } from "vitest";
import { BOX, DOMINO, FLOOR, MARBLE_LANDS, T, TICK, W, cupSeat, dominoAngle, focusX, gearAngles, leverAngle, marble, plotter } from "./timeline";

describe("the machine", () => {
  it("stands still until the box is clicked", () => {
    expect(gearAngles(-1)).toEqual(gearAngles(0));
    expect(gearAngles(1)[0]).toBe(0);
    expect(plotter(0).drawn).toBe(0);
    expect(dominoAngle(0, 0)).toBe(0);
  });

  it("runs the chain in order", () => {
    expect(T.gate[1]).toBeLessThanOrEqual(T.marbleStart + 0.1);
    expect(MARBLE_LANDS).toBeLessThanOrEqual(T.lever[0] + 0.01);
    expect(T.hammer[1]).toBeLessThanOrEqual(T.dominoStart);
    const lastDominoDown = T.dominoStart + (DOMINO.count - 1) * T.dominoGap + T.dominoFall;
    expect(lastDominoDown).toBeLessThanOrEqual(T.button[0] + 0.01);
    expect(T.button[1]).toBeLessThanOrEqual(T.hose[0]);
    expect(T.draw[1]).toBeLessThan(T.done);
  });

  it("keeps the marble moving smoothly and lands it in the cup", () => {
    let last = marble(T.marbleStart).at;
    for (let t = T.marbleStart; t < MARBLE_LANDS + 1; t += 1 / 120) {
      const at = marble(t).at;
      // No teleports between frames, and never through the floor.
      expect(Math.hypot(at.x - last.x, at.y - last.y)).toBeLessThan(20);
      expect(at.y).toBeLessThan(FLOOR);
      last = at;
    }
    const end = marble(MARBLE_LANDS + 2);
    expect(end.inCup).toBe(true);
    expect(end.at).toEqual(cupSeat(leverAngle(MARBLE_LANDS + 2)));
  });

  it("ends with the tick drawn in the box, and the pen home", () => {
    const done = plotter(T.done + 1);
    expect(done.drawn).toBe(1);
    expect(done.x).toBeCloseTo(BOX.c.x);
    for (const p of TICK) {
      expect(Math.abs(p.x - BOX.c.x)).toBeLessThan(BOX.size / 2);
      expect(Math.abs(p.y - BOX.c.y)).toBeLessThan(BOX.size / 2);
    }
  });

  it("points the camera at the box before, and at the action during", () => {
    expect(focusX(-1, false)).toBe(BOX.c.x);
    for (let t = 0; t < T.done + 1; t += 0.05) {
      const x = focusX(t, true);
      expect(x).toBeGreaterThanOrEqual(0);
      expect(x).toBeLessThanOrEqual(W);
    }
  });
});

/*
 * The machine: where every part is, and when it moves. Pure functions of time
 * (seconds since the box was clicked), so a frame can be drawn for any moment
 * and the run is the same every time.
 *
 * Coordinates are in a 1600 × 620 scene; y grows downwards, the floor is at
 * FLOOR. The chain, left to right:
 *
 *   signal → motor and gears → rope lifts a gate → marble down three ramps →
 *   cup tips a lever → lever drops the pin holding a hammer → hammer topples
 *   eight dominoes → the last one presses a button → air down a hose →
 *   a plotter draws the tick.
 */

export const W = 1600;
export const H = 620;
export const FLOOR = 520;
/** The band of the scene that's shown: the labels at the top down to those at the bottom. */
export const VIEW = { top: 44, height: 558 };

/** A tongue-in-cheek count of every tooth, link and bolt, for the status line. */
export const MOVING_PARTS = 2417;

export type Point = { x: number; y: number };
/** A path of at least one point. */
export type Path = readonly [Point, ...Point[]];

/** Each consecutive pair of points on a path. */
function segments(points: Path): Array<[Point, Point]> {
  const out: Array<[Point, Point]> = [];
  let prev = points[0];
  for (const p of points.slice(1)) {
    out.push([prev, p]);
    prev = p;
  }
  return out;
}

export const clamp = (v: number, lo = 0, hi = 1) => Math.min(hi, Math.max(lo, v));
export const lerp = (a: number, b: number, t: number) => a + (b - a) * t;
export const mix = (a: Point, b: Point, t: number): Point => ({ x: lerp(a.x, b.x, t), y: lerp(a.y, b.y, t) });
/** Progress (0 to 1) through the window [start, end]. */
export const phase = (t: number, start: number, end: number) => clamp((t - start) / (end - start));

export const ease = {
  inQuad: (t: number) => t * t,
  outQuad: (t: number) => 1 - (1 - t) * (1 - t),
  inOut: (t: number) => (t < 0.5 ? 2 * t * t : 1 - (-2 * t + 2) ** 2 / 2),
  outBack: (t: number) => {
    const c = 1.6;
    return 1 + (c + 1) * (t - 1) ** 3 + c * (t - 1) ** 2;
  },
};

const rad = (deg: number) => (deg * Math.PI) / 180;

/* ---------------------------------------------------------------- timing */

export const T = {
  signal: [0, 1.4],
  spinUp: [1.4, 2.2],
  gate: [2.0, 2.5],
  marbleStart: 2.45,
  lever: [5.03, 5.35],
  hammer: [5.2, 5.6],
  dominoStart: 5.6,
  dominoGap: 0.11,
  dominoFall: 0.26,
  button: [6.63, 6.72],
  hose: [6.72, 7.5],
  carriageIn: [7.5, 7.8],
  penDown: [7.8, 8.05],
  draw: [8.05, 8.9],
  penUp: [8.9, 9.15],
  carriageOut: [9.15, 9.5],
  spinDown: [9.5, 10.5],
  done: 9.6,
} as const;

/* ---------------------------------------------------------------- gears */

export type Gear = { c: Point; r: number; teeth: number };

const gearA: Gear = { c: { x: 150, y: 430 }, r: 58, teeth: 16 };
const toward = (from: Gear, r: number, teeth: number, deg: number): Gear => {
  const d = from.r + r + 3;
  return { c: { x: from.c.x + d * Math.cos(rad(deg)), y: from.c.y + d * Math.sin(rad(deg)) }, r, teeth };
};
const gearB = toward(gearA, 36, 10, -35);
const gearC = toward(gearB, 72, 20, 20);
export const GEARS = [gearA, gearB, gearC] as const;

/** How far the drive gear has turned: idle, spinning up, running, slowing to a stop. */
function driveAngle(t: number): number {
  const w = 5.2; // rad/s at full speed
  const [s, u] = T.spinUp;
  const [d0, d1] = T.spinDown;
  if (t <= s) return 0;
  const ramp = u - s;
  if (t < u) return (w * (t - s) ** 2) / (2 * ramp);
  const atU = (w * ramp) / 2;
  if (t < d0) return atU + w * (t - u);
  const atD = atU + w * (d0 - u);
  const down = d1 - d0;
  const k = Math.min(t, d1) - d0;
  return atD + w * k - (w * k * k) / (2 * down);
}

/** Each gear's angle; neighbours turn the other way, slower as they get bigger. */
export function gearAngles(t: number): [number, number, number] {
  const a = driveAngle(t);
  const b = -a * (gearA.r / gearB.r) + Math.PI / gearB.teeth;
  const c = a * (gearA.r / gearC.r);
  return [a, b, c];
}

/* ---------------------------------------------------------------- rope and gate */

export const SPOOL = { c: gearC.c, r: 14 };
export const PULLEYS: readonly [Point, Point] = [
  { x: gearC.c.x, y: 120 },
  { x: 458, y: 120 },
];
export const GATE = { x: 458, top: 170, height: 36, lift: 38 };
export const gateLift = (t: number) => ease.inOut(phase(t, T.gate[0], T.gate[1])) * GATE.lift;

/* ---------------------------------------------------------------- ramps and marble */

export type Segment = [Point, Point];
export const RAMPS: readonly [Segment, Segment, Segment] = [
  [{ x: 400, y: 202 }, { x: 640, y: 246 }],
  [{ x: 692, y: 278 }, { x: 528, y: 318 }],
  [{ x: 488, y: 350 }, { x: 772, y: 398 }],
];
export const MARBLE_R = 11;

/** Where the marble's centre is when it rolls on `ramp` at horizontal position x. */
function onRamp([a, b]: Segment, x: number): Point {
  const t = (x - a.x) / (b.x - a.x);
  const p = mix(a, b, t);
  const len = Math.hypot(b.x - a.x, b.y - a.y);
  // The normal on the upper side of the ramp, whichever way it runs.
  let nx = (b.y - a.y) / len;
  let ny = -(b.x - a.x) / len;
  if (ny > 0) {
    nx = -nx;
    ny = -ny;
  }
  return { x: p.x + nx * (MARBLE_R + 2), y: p.y + ny * (MARBLE_R + 2) };
}

/* ---------------------------------------------------------------- lever, cup and pin */

export const LEVER = { pivot: { x: 860, y: 470 }, half: 92, up: rad(12), down: rad(-14) };
export const leverAngle = (t: number) => lerp(LEVER.up, LEVER.down, ease.outBack(phase(t, T.lever[0], T.lever[1])));

/** A point fixed to the lever: `along` from the pivot (negative is left), `above` off the beam. */
export function onLever(angle: number, along: number, above: number): Point {
  const cos = Math.cos(angle);
  const sin = Math.sin(angle);
  return {
    x: LEVER.pivot.x + along * cos + above * sin,
    y: LEVER.pivot.y + along * sin - above * cos,
  };
}

export const CUP = { along: -80, depth: 22, width: 34 };
export const PIN = { along: -50, length: 46 };
/** Where the marble sits once it's in the cup. */
export const cupSeat = (angle: number) => onLever(angle, CUP.along, MARBLE_R + 3);

/* ---------------------------------------------------------------- hammer */

export const HAMMER = { pivot: { x: 900, y: 286 }, head: 16 };
const restingOnPin = (() => {
  const top = onLever(LEVER.up, PIN.along, PIN.length);
  const head = { x: top.x, y: top.y - HAMMER.head };
  const dx = head.x - HAMMER.pivot.x;
  const dy = head.y - HAMMER.pivot.y;
  return { length: Math.hypot(dx, dy), angle: Math.atan2(dx, dy) };
})();
export const HAMMER_LENGTH = restingOnPin.length;

/** The hammer's angle from straight down (negative: raised to the left). */
export function hammerAngle(t: number): number {
  const p = phase(t, T.hammer[0], T.hammer[1]);
  // Falls like a pendulum, then rests against the first domino.
  return lerp(restingOnPin.angle, rad(4), ease.inQuad(p));
}
export const hammerHead = (angle: number): Point => ({
  x: HAMMER.pivot.x + HAMMER_LENGTH * Math.sin(angle),
  y: HAMMER.pivot.y + HAMMER_LENGTH * Math.cos(angle),
});

/* ---------------------------------------------------------------- dominoes and button */

export const DOMINO = { count: 8, first: 922, gap: 34, width: 12, height: 96, lean: rad(62) };
export const dominoX = (i: number) => DOMINO.first + i * DOMINO.gap;
/** How far domino i has toppled (radians clockwise, about its bottom-right corner). */
export function dominoAngle(t: number, i: number): number {
  const start = T.dominoStart + i * T.dominoGap;
  return ease.inQuad(phase(t, start, start + T.dominoFall)) * DOMINO.lean;
}

export const BUTTON = { x: 1226, w: 56, h: 30, plunger: { x: 1238, w: 28, h: 12, travel: 9 } };
export const buttonPress = (t: number) => ease.outQuad(phase(t, T.button[0], T.button[1]));

/* ---------------------------------------------------------------- hose and plotter */

export const BOX = { c: { x: 1490, y: 470 }, size: 72 };
export const GANTRY = { y: 190, left: 1416, right: 1566 };
export const HOSE: Path = [
  { x: BUTTON.x + BUTTON.w, y: FLOOR - 14 },
  { x: 1334, y: FLOOR - 14 },
  { x: 1334, y: GANTRY.y - 12 },
];

/** The tick the plotter draws, in the box. */
export const TICK: readonly [Point, Point, Point] = [
  { x: BOX.c.x - 22, y: BOX.c.y + 1 },
  { x: BOX.c.x - 6, y: BOX.c.y + 18 },
  { x: BOX.c.x + 24, y: BOX.c.y - 19 },
];

export function pathLength(points: Path): number {
  return segments(points).reduce((total, [a, b]) => total + Math.hypot(b.x - a.x, b.y - a.y), 0);
}

/** The point `p` (0 to 1) of the way along a path, and the path drawn up to it. */
export function along(points: Path, p: number): { at: Point; drawn: Path } {
  const target = pathLength(points) * clamp(p);
  const drawn: [Point, ...Point[]] = [points[0]];
  let walked = 0;
  for (const [a, b] of segments(points)) {
    const len = Math.hypot(b.x - a.x, b.y - a.y);
    if (walked + len >= target) {
      const at = mix(a, b, len === 0 ? 0 : (target - walked) / len);
      drawn.push(at);
      return { at, drawn };
    }
    walked += len;
    drawn.push(b);
  }
  return { at: drawn[drawn.length - 1] ?? points[0], drawn };
}

export const CARRIAGE_HOME = BOX.c.x;
export const PEN_UP = 312;

/** The plotter: where its carriage is on the gantry, how low the pen is, and how much tick is drawn. */
export function plotter(t: number): { x: number; penY: number; drawn: number } {
  const inP = ease.inOut(phase(t, T.carriageIn[0], T.carriageIn[1]));
  const outP = ease.inOut(phase(t, T.carriageOut[0], T.carriageOut[1]));
  const drawn = ease.inOut(phase(t, T.draw[0], T.draw[1]));
  const down = ease.outQuad(phase(t, T.penDown[0], T.penDown[1])) * (1 - ease.inOut(phase(t, T.penUp[0], T.penUp[1])));
  const { at } = along(TICK, drawn);
  const x = t < T.draw[0] ? lerp(CARRIAGE_HOME, TICK[0].x, inP) : t < T.penUp[1] ? at.x : lerp(TICK[2].x, CARRIAGE_HOME, outP);
  const penY = lerp(PEN_UP, t < T.draw[0] ? TICK[0].y : at.y, down);
  return { x, penY, drawn };
}

/* ---------------------------------------------------------------- the marble's run */

type Leg = { from: Point; to: Point; duration: number; fall: boolean };

const r1Start = onRamp(RAMPS[0], GATE.x - MARBLE_R - 4);
const legs: Leg[] = (() => {
  const r1End = onRamp(RAMPS[0], 634);
  const r2Start = onRamp(RAMPS[1], 634);
  const r2End = onRamp(RAMPS[1], 536);
  const r3Start = onRamp(RAMPS[2], 536);
  const r3End = onRamp(RAMPS[2], 766);
  return [
    { from: r1Start, to: r1End, duration: 0.85, fall: false },
    { from: r1End, to: r2Start, duration: 0.18, fall: true },
    { from: r2Start, to: r2End, duration: 0.55, fall: false },
    { from: r2End, to: r3Start, duration: 0.18, fall: true },
    { from: r3Start, to: r3End, duration: 0.6, fall: false },
    { from: r3End, to: cupSeat(LEVER.up), duration: 0.22, fall: true },
  ];
})();

export const MARBLE_LANDS = T.marbleStart + legs.reduce((sum, leg) => sum + leg.duration, 0);

/** The marble: where it is, how far it has rolled (for its spin), and whether it's in the cup. */
export function marble(t: number): { at: Point; spin: number; inCup: boolean } {
  if (t <= T.marbleStart) return { at: r1Start, spin: 0, inCup: false };
  let start: number = T.marbleStart;
  let rolled = 0;
  for (const leg of legs) {
    const end = start + leg.duration;
    const len = Math.hypot(leg.to.x - leg.from.x, leg.to.y - leg.from.y);
    if (t < end) {
      const p = (t - start) / leg.duration;
      // Rolling speeds up down a ramp; falling accelerates.
      const k = leg.fall ? ease.inQuad(p) : lerp(p, ease.inQuad(p), 0.45);
      return { at: mix(leg.from, leg.to, k), spin: (rolled + len * k) / MARBLE_R, inCup: false };
    }
    rolled += len;
    start = end;
  }
  return { at: cupSeat(leverAngle(t)), spin: rolled / MARBLE_R, inCup: true };
}

/* ---------------------------------------------------------------- the signal */

/** The wire the click travels down to start the motor: from the box, along the floor, to the motor. */
export const SIGNAL: Path = [
  { x: BOX.c.x, y: BOX.c.y + BOX.size / 2 },
  { x: BOX.c.x, y: FLOOR + 14 },
  { x: gearA.c.x, y: FLOOR + 14 },
  { x: gearA.c.x, y: FLOOR },
];

/* ---------------------------------------------------------------- stages, for labels and the camera */

export type Stage = { n: string; label: string; anchor: Point; text: Point; window: readonly [number, number] };

export const STAGES: Stage[] = [
  { n: "01", label: "DRIVE · 3 GEARS", anchor: gearA.c, text: { x: 60, y: 582 }, window: T.spinUp },
  { n: "02", label: "ESCAPEMENT", anchor: { x: GATE.x, y: GATE.top }, text: { x: 470, y: 64 }, window: T.gate },
  { n: "03", label: "GRAVITY DESCENT · 3 RAMPS", anchor: { x: 620, y: 352 }, text: { x: 470, y: 582 }, window: [T.marbleStart, MARBLE_LANDS] },
  { n: "04", label: "LEVER + HAMMER", anchor: HAMMER.pivot, text: { x: 780, y: 64 }, window: [T.lever[0], T.hammer[1]] },
  { n: "05", label: "DOMINO BUS · 8 BIT", anchor: { x: dominoX(3), y: FLOOR - 40 }, text: { x: 900, y: 582 }, window: [T.dominoStart, T.button[0]] },
  { n: "06", label: "TRIGGER", anchor: { x: BUTTON.x + BUTTON.w / 2, y: FLOOR - BUTTON.h }, text: { x: 1176, y: 582 }, window: T.button },
  { n: "07", label: "PNEUMATIC LINE", anchor: { x: 1334, y: 330 }, text: { x: 1120, y: 64 }, window: T.hose },
  { n: "08", label: "XY TICK PLOTTER", anchor: { x: GANTRY.left + 20, y: GANTRY.y }, text: { x: 1360, y: 64 }, window: [T.carriageIn[0], T.carriageOut[1]] },
];

/** What the camera should look at, on screens too narrow for the whole machine. */
export function focusX(t: number, started: boolean): number {
  if (!started) return BOX.c.x;
  if (t < T.signal[1]) return along(SIGNAL, phase(t, T.signal[0], T.signal[1])).at.x;
  if (t < T.marbleStart) return 300;
  if (t < MARBLE_LANDS) return marble(t).at.x;
  if (t < T.dominoStart) return 860;
  if (t < T.button[1]) return lerp(dominoX(0), BUTTON.x, phase(t, T.dominoStart, T.button[1]));
  if (t < T.hose[1]) return 1334;
  return BOX.c.x;
}

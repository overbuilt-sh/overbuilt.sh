import {
  BOX,
  BUTTON,
  CUP,
  DOMINO,
  FLOOR,
  GANTRY,
  GATE,
  GEARS,
  H,
  HAMMER,
  HOSE,
  LEVER,
  MARBLE_R,
  PIN,
  PULLEYS,
  RAMPS,
  SIGNAL,
  SPOOL,
  STAGES,
  T,
  TICK,
  W,
  along,
  buttonPress,
  dominoAngle,
  dominoX,
  gateLift,
  gearAngles,
  hammerAngle,
  hammerHead,
  leverAngle,
  marble,
  onLever,
  phase,
  plotter,
  type Gear,
  type Path,
  type Point,
} from "./timeline";

export type Palette = { paper: string; ink: string; muted: string; faint: string; accent: string; mono: string };

export type Frame = {
  /** Seconds since the box was clicked; negative while waiting. */
  t: number;
  /** Seconds since the page loaded, for idle motion. */
  clock: number;
  started: boolean;
  /** The pointer is over the box. */
  hover: boolean;
};

const LINE = 2.2;

function polyline(ctx: CanvasRenderingContext2D, points: readonly Point[]) {
  ctx.beginPath();
  points.forEach((p, i) => (i === 0 ? ctx.moveTo(p.x, p.y) : ctx.lineTo(p.x, p.y)));
}

function gear(ctx: CanvasRenderingContext2D, g: Gear, angle: number, c: Palette) {
  const depth = 7;
  const n = g.teeth;
  ctx.save();
  ctx.translate(g.c.x, g.c.y);
  ctx.rotate(angle);
  ctx.beginPath();
  for (let i = 0; i < n; i++) {
    const a0 = (i / n) * Math.PI * 2;
    const step = (Math.PI * 2) / n;
    const pts: Array<[number, number]> = [
      [a0, g.r - depth / 2],
      [a0 + step * 0.18, g.r + depth / 2],
      [a0 + step * 0.5, g.r + depth / 2],
      [a0 + step * 0.68, g.r - depth / 2],
    ];
    for (const [a, r] of pts) {
      const x = Math.cos(a) * r;
      const y = Math.sin(a) * r;
      if (i === 0 && a === a0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
  }
  ctx.closePath();
  ctx.fillStyle = c.paper;
  ctx.fill();
  ctx.lineWidth = LINE;
  ctx.strokeStyle = c.ink;
  ctx.stroke();
  // Spokes and hub.
  const spokes = g.r > 50 ? 5 : g.r > 30 ? 4 : 3;
  ctx.lineWidth = 1.4;
  for (let i = 0; i < spokes; i++) {
    const a = (i / spokes) * Math.PI * 2;
    ctx.beginPath();
    ctx.moveTo(Math.cos(a) * 9, Math.sin(a) * 9);
    ctx.lineTo(Math.cos(a) * (g.r - depth - 3), Math.sin(a) * (g.r - depth - 3));
    ctx.stroke();
  }
  ctx.beginPath();
  ctx.arc(0, 0, g.r - depth - 3, 0, Math.PI * 2);
  ctx.stroke();
  ctx.beginPath();
  ctx.arc(0, 0, 7, 0, Math.PI * 2);
  ctx.fillStyle = c.ink;
  ctx.fill();
  ctx.restore();
}

/** A post from a point down to the floor, with a little foot. */
function post(ctx: CanvasRenderingContext2D, x: number, top: number, c: Palette) {
  ctx.strokeStyle = c.muted;
  ctx.lineWidth = 1.6;
  ctx.beginPath();
  ctx.moveTo(x, top);
  ctx.lineTo(x, FLOOR);
  ctx.moveTo(x - 9, FLOOR);
  ctx.lineTo(x + 9, FLOOR);
  ctx.stroke();
}

function label(ctx: CanvasRenderingContext2D, stage: (typeof STAGES)[number], t: number, started: boolean, c: Palette) {
  const [s, e] = stage.window;
  const active = started && t >= s && t <= e + 0.25;
  const done = started && t > e + 0.25;
  const color = active ? c.accent : done ? c.ink : c.muted;
  ctx.font = `500 12.5px ${c.mono}`;
  ctx.textBaseline = "middle";
  const text = `${stage.n}  ${stage.label}`;
  const width = ctx.measureText(text).width;
  const above = stage.text.y < stage.anchor.y;
  // Leader: from the text, a short horizontal run, then to the part.
  const lx = stage.text.x + 6;
  const ly = stage.text.y + (above ? 12 : -12);
  ctx.strokeStyle = color;
  ctx.globalAlpha = active ? 1 : 0.7;
  ctx.lineWidth = 1;
  ctx.setLineDash([2, 3]);
  ctx.beginPath();
  ctx.moveTo(lx, ly);
  ctx.lineTo(stage.anchor.x, stage.anchor.y);
  ctx.stroke();
  ctx.setLineDash([]);
  ctx.beginPath();
  ctx.arc(stage.anchor.x, stage.anchor.y, 2.6, 0, Math.PI * 2);
  ctx.fillStyle = color;
  ctx.fill();
  ctx.globalAlpha = 1;
  ctx.fillStyle = c.paper;
  ctx.fillRect(stage.text.x - 4, stage.text.y - 10, width + 8, 20);
  ctx.fillStyle = color;
  ctx.fillText(text, stage.text.x, stage.text.y);
}

export function drawMachine(ctx: CanvasRenderingContext2D, f: Frame, c: Palette) {
  const { t, started } = f;
  ctx.lineCap = "round";
  ctx.lineJoin = "round";

  // Blueprint dots.
  ctx.fillStyle = c.faint;
  for (let x = 20; x < W; x += 40) for (let y = 20; y < H; y += 40) ctx.fillRect(x - 1, y - 1, 2, 2);

  // Floor.
  ctx.strokeStyle = c.ink;
  ctx.lineWidth = LINE;
  ctx.beginPath();
  ctx.moveTo(20, FLOOR);
  ctx.lineTo(W - 20, FLOOR);
  ctx.stroke();
  ctx.strokeStyle = c.faint;
  ctx.lineWidth = 1;
  for (let x = 30; x < W - 20; x += 14) {
    ctx.beginPath();
    ctx.moveTo(x, FLOOR + 2);
    ctx.lineTo(x - 8, FLOOR + 10);
    ctx.stroke();
  }

  // The signal wire, and the click running down it.
  ctx.strokeStyle = c.muted;
  ctx.lineWidth = 1.2;
  ctx.setLineDash([1, 4]);
  polyline(ctx, SIGNAL);
  ctx.stroke();
  ctx.setLineDash([]);
  const sp = phase(t, T.signal[0], T.signal[1]);
  if (started && sp > 0 && sp < 1) {
    const { at, drawn } = along(SIGNAL, sp);
    ctx.strokeStyle = c.accent;
    ctx.lineWidth = 2;
    polyline(ctx, drawn);
    ctx.stroke();
    glow(ctx, at, 5, c.accent);
  }

  // 01 Motor and gears.
  ctx.strokeStyle = c.ink;
  ctx.lineWidth = LINE;
  ctx.fillStyle = c.paper;
  roundRect(ctx, 96, 470, 108, 50, 6);
  ctx.fill();
  ctx.stroke();
  const running = started && t > T.spinUp[0] && t < T.spinDown[1];
  const blink = running ? 1 : 0.35 + 0.35 * Math.sin(f.clock * 3);
  ctx.globalAlpha = blink;
  glow(ctx, { x: 186, y: 486 }, 3.5, running ? c.accent : c.muted);
  ctx.globalAlpha = 1;
  ctx.font = `500 11px ${c.mono}`;
  ctx.fillStyle = c.muted;
  ctx.textBaseline = "middle";
  ctx.fillText("12V DC", 108, 504);
  for (const g of GEARS.slice(1)) post(ctx, g.c.x, g.c.y, c);
  const angles = gearAngles(t);
  GEARS.forEach((g, i) => gear(ctx, g, angles[i] ?? 0, c));

  // 02 Rope from the spool over two pulleys to the gate.
  const lift = gateLift(t);
  const gateTop = GATE.top - lift;
  ctx.strokeStyle = c.ink;
  ctx.lineWidth = 1.3;
  ctx.beginPath();
  ctx.moveTo(SPOOL.c.x + SPOOL.r, SPOOL.c.y);
  ctx.lineTo(PULLEYS[0].x + 8, PULLEYS[0].y);
  ctx.moveTo(PULLEYS[0].x, PULLEYS[0].y - 8);
  ctx.lineTo(PULLEYS[1].x, PULLEYS[1].y - 8);
  ctx.moveTo(PULLEYS[1].x + 8, PULLEYS[1].y);
  ctx.lineTo(GATE.x, gateTop);
  ctx.stroke();
  for (const p of PULLEYS) {
    ctx.beginPath();
    ctx.arc(p.x, p.y, 8, 0, Math.PI * 2);
    ctx.fillStyle = c.paper;
    ctx.fill();
    ctx.lineWidth = LINE;
    ctx.stroke();
    ctx.beginPath();
    ctx.arc(p.x, p.y, 2, 0, Math.PI * 2);
    ctx.fillStyle = c.ink;
    ctx.fill();
    // Hangers.
    ctx.lineWidth = 1;
    ctx.strokeStyle = c.muted;
    ctx.beginPath();
    ctx.moveTo(p.x, p.y - 8);
    ctx.lineTo(p.x, 96);
    ctx.stroke();
    ctx.strokeStyle = c.ink;
  }
  ctx.strokeStyle = c.muted;
  ctx.lineWidth = 1.6;
  ctx.beginPath();
  ctx.moveTo(PULLEYS[0].x - 40, 96);
  ctx.lineTo(PULLEYS[1].x + 40, 96);
  ctx.stroke();
  ctx.beginPath();
  ctx.arc(SPOOL.c.x, SPOOL.c.y, SPOOL.r, 0, Math.PI * 2);
  ctx.strokeStyle = c.ink;
  ctx.lineWidth = LINE;
  ctx.stroke();
  ctx.fillStyle = c.paper;
  ctx.fillRect(GATE.x - 3, gateTop, 6, GATE.height);
  ctx.strokeRect(GATE.x - 3, gateTop, 6, GATE.height);

  // 03 Ramps, on posts.
  ctx.strokeStyle = c.ink;
  ctx.lineWidth = 3;
  for (const [a, b] of RAMPS) {
    post(ctx, (a.x + b.x) / 2, (a.y + b.y) / 2 + 2, c);
    ctx.strokeStyle = c.ink;
    ctx.lineWidth = 3;
    ctx.beginPath();
    ctx.moveTo(a.x, a.y);
    ctx.lineTo(b.x, b.y);
    ctx.stroke();
  }

  // 04 Lever, cup and pin; hammer.
  const angle = leverAngle(t);
  ctx.fillStyle = c.paper;
  ctx.strokeStyle = c.ink;
  ctx.lineWidth = LINE;
  ctx.beginPath();
  ctx.moveTo(LEVER.pivot.x, LEVER.pivot.y);
  ctx.lineTo(LEVER.pivot.x - 22, FLOOR);
  ctx.lineTo(LEVER.pivot.x + 22, FLOOR);
  ctx.closePath();
  ctx.fill();
  ctx.stroke();
  const left = onLever(angle, -LEVER.half, 0);
  const right = onLever(angle, LEVER.half, 0);
  ctx.lineWidth = 4;
  ctx.beginPath();
  ctx.moveTo(left.x, left.y);
  ctx.lineTo(right.x, right.y);
  ctx.stroke();
  // Counterweight on the right.
  ctx.save();
  ctx.translate(right.x, right.y);
  ctx.rotate(angle);
  ctx.fillStyle = c.ink;
  ctx.fillRect(-26, -16, 22, 14);
  ctx.restore();
  // Cup.
  const cl = onLever(angle, CUP.along - CUP.width / 2, CUP.depth);
  const cbl = onLever(angle, CUP.along - CUP.width / 2 + 4, 0);
  const cbr = onLever(angle, CUP.along + CUP.width / 2 - 4, 0);
  const cr = onLever(angle, CUP.along + CUP.width / 2, CUP.depth);
  ctx.lineWidth = LINE;
  polyline(ctx, [cl, cbl, cbr, cr]);
  ctx.stroke();
  // Pin.
  const pinBase = onLever(angle, PIN.along, 0);
  const pinTop = onLever(angle, PIN.along, PIN.length);
  ctx.lineWidth = 3;
  polyline(ctx, [pinBase, pinTop]);
  ctx.stroke();
  // Pivot bolt.
  ctx.beginPath();
  ctx.arc(LEVER.pivot.x, LEVER.pivot.y, 4, 0, Math.PI * 2);
  ctx.fillStyle = c.ink;
  ctx.fill();
  // Hammer on its stand.
  ctx.strokeStyle = c.muted;
  ctx.lineWidth = 1.6;
  ctx.beginPath();
  ctx.moveTo(HAMMER.pivot.x, HAMMER.pivot.y);
  ctx.lineTo(HAMMER.pivot.x + 70, HAMMER.pivot.y);
  ctx.lineTo(HAMMER.pivot.x + 70, FLOOR);
  ctx.moveTo(HAMMER.pivot.x + 61, FLOOR);
  ctx.lineTo(HAMMER.pivot.x + 79, FLOOR);
  ctx.stroke();
  const head = hammerHead(hammerAngle(t));
  ctx.strokeStyle = c.ink;
  ctx.lineWidth = 2.6;
  ctx.beginPath();
  ctx.moveTo(HAMMER.pivot.x, HAMMER.pivot.y);
  ctx.lineTo(head.x, head.y);
  ctx.stroke();
  ctx.save();
  ctx.translate(head.x, head.y);
  ctx.rotate(-hammerAngle(t));
  ctx.fillStyle = c.ink;
  roundRect(ctx, -HAMMER.head, -HAMMER.head * 0.7, HAMMER.head * 2, HAMMER.head * 1.4, 3);
  ctx.fill();
  ctx.restore();
  ctx.beginPath();
  ctx.arc(HAMMER.pivot.x, HAMMER.pivot.y, 4.5, 0, Math.PI * 2);
  ctx.fillStyle = c.paper;
  ctx.fill();
  ctx.lineWidth = LINE;
  ctx.stroke();

  // The marble.
  const m = marble(t);
  ctx.save();
  ctx.translate(m.at.x, m.at.y);
  ctx.rotate(m.spin);
  ctx.beginPath();
  ctx.arc(0, 0, MARBLE_R, 0, Math.PI * 2);
  ctx.fillStyle = c.accent;
  ctx.fill();
  ctx.strokeStyle = c.paper;
  ctx.globalAlpha = 0.55;
  ctx.lineWidth = 1.6;
  ctx.beginPath();
  ctx.arc(0, 0, MARBLE_R - 4, -0.6, 0.9);
  ctx.stroke();
  ctx.globalAlpha = 1;
  ctx.restore();

  // 05 Dominoes, back to front.
  for (let i = DOMINO.count - 1; i >= 0; i--) {
    const x = dominoX(i);
    const a = dominoAngle(t, i);
    ctx.save();
    ctx.translate(x + DOMINO.width / 2, FLOOR);
    ctx.rotate(a);
    ctx.fillStyle = c.paper;
    ctx.strokeStyle = c.ink;
    ctx.lineWidth = LINE;
    ctx.fillRect(-DOMINO.width, -DOMINO.height, DOMINO.width, DOMINO.height);
    ctx.strokeRect(-DOMINO.width, -DOMINO.height, DOMINO.width, DOMINO.height);
    ctx.fillStyle = c.ink;
    ctx.beginPath();
    ctx.arc(-DOMINO.width / 2, -DOMINO.height * 0.28, 1.8, 0, Math.PI * 2);
    ctx.arc(-DOMINO.width / 2, -DOMINO.height * 0.72, 1.8, 0, Math.PI * 2);
    ctx.fill();
    ctx.restore();
  }

  // 06 The button.
  const press = buttonPress(t);
  const bp = BUTTON.plunger;
  ctx.fillStyle = started && press > 0 ? c.accent : c.paper;
  ctx.strokeStyle = c.ink;
  ctx.lineWidth = LINE;
  const plungerTop = FLOOR - BUTTON.h - bp.h + bp.travel * press;
  roundRect(ctx, bp.x, plungerTop, bp.w, bp.h + 4, 3);
  ctx.fill();
  ctx.stroke();
  ctx.fillStyle = c.paper;
  roundRect(ctx, BUTTON.x, FLOOR - BUTTON.h, BUTTON.w, BUTTON.h, 4);
  ctx.fill();
  ctx.stroke();

  // 07 The hose, with air pulsing along it.
  const pl = plotter(t);
  const hose: Path = [...HOSE, { x: pl.x - 20, y: GANTRY.y - 12 }, { x: pl.x - 20, y: GANTRY.y + 6 }];
  ctx.strokeStyle = c.ink;
  ctx.lineWidth = 3;
  polyline(ctx, hose);
  ctx.stroke();
  const hp = phase(t, T.hose[0], T.hose[1]);
  if (started && hp > 0 && hp < 1) {
    for (let k = 0; k < 4; k++) {
      const p = hp * 1.3 - k * 0.1;
      if (p > 0 && p < 1) glow(ctx, along(hose, p).at, 4 - k * 0.6, c.accent);
    }
  }

  // 08 Gantry, carriage, pen.
  ctx.strokeStyle = c.muted;
  ctx.lineWidth = 1.6;
  post(ctx, GANTRY.left, GANTRY.y, c);
  post(ctx, GANTRY.right, GANTRY.y, c);
  ctx.strokeStyle = c.ink;
  ctx.lineWidth = 4;
  ctx.beginPath();
  ctx.moveTo(GANTRY.left - 8, GANTRY.y);
  ctx.lineTo(GANTRY.right + 8, GANTRY.y);
  ctx.stroke();
  ctx.fillStyle = c.paper;
  ctx.lineWidth = LINE;
  roundRect(ctx, pl.x - 24, GANTRY.y - 10, 48, 22, 4);
  ctx.fill();
  ctx.stroke();
  // Cylinder and rod down to the pen.
  roundRect(ctx, pl.x - 13, GANTRY.y + 12, 26, 92, 4);
  ctx.fill();
  ctx.stroke();
  ctx.lineWidth = 3;
  ctx.beginPath();
  ctx.moveTo(pl.x, GANTRY.y + 104);
  ctx.lineTo(pl.x, pl.penY - 16);
  ctx.stroke();
  ctx.fillStyle = c.ink;
  ctx.beginPath();
  ctx.moveTo(pl.x - 6, pl.penY - 16);
  ctx.lineTo(pl.x + 6, pl.penY - 16);
  ctx.lineTo(pl.x, pl.penY);
  ctx.closePath();
  ctx.fill();

  // The box, and the tick.
  const s = BOX.size;
  const bx = BOX.c.x - s / 2;
  const by = BOX.c.y - s / 2;
  if (!started) {
    // Breathing, to say "click me".
    const pulse = (Math.sin(f.clock * 2.4) + 1) / 2;
    ctx.strokeStyle = c.accent;
    ctx.globalAlpha = 0.18 + 0.3 * pulse * (f.hover ? 0.4 : 1) + (f.hover ? 0.4 : 0);
    ctx.lineWidth = 2;
    roundRect(ctx, bx - 8 - pulse * 4, by - 8 - pulse * 4, s + 16 + pulse * 8, s + 16 + pulse * 8, 14);
    ctx.stroke();
    ctx.globalAlpha = 1;
  }
  ctx.fillStyle = c.paper;
  ctx.strokeStyle = c.ink;
  ctx.lineWidth = 3;
  roundRect(ctx, bx, by, s, s, 10);
  ctx.fill();
  ctx.stroke();
  if (pl.drawn > 0) {
    ctx.strokeStyle = c.accent;
    ctx.lineWidth = 8;
    polyline(ctx, along(TICK, pl.drawn).drawn);
    ctx.stroke();
  }
  ctx.font = `500 12.5px ${c.mono}`;
  ctx.textAlign = "center";
  ctx.fillStyle = started ? c.muted : c.accent;
  ctx.fillText(t >= T.done ? "TICKED" : started ? "WORKING ON IT" : "TICK THIS BOX", BOX.c.x, FLOOR + 36);
  ctx.textAlign = "left";

  for (const stage of STAGES) label(ctx, stage, t, started, c);
}

function glow(ctx: CanvasRenderingContext2D, p: Point, r: number, color: string) {
  ctx.save();
  ctx.fillStyle = color;
  ctx.shadowColor = color;
  ctx.shadowBlur = r * 3;
  ctx.beginPath();
  ctx.arc(p.x, p.y, r, 0, Math.PI * 2);
  ctx.fill();
  ctx.restore();
}

function roundRect(ctx: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, r: number) {
  ctx.beginPath();
  ctx.roundRect(x, y, w, h, r);
}

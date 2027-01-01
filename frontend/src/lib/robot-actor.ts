/**
 * Life for one robot mark on a page.
 *
 * The mark is in the markup as the artwork's own path. An actor turns the solid
 * (`robot.ts`) behind it and writes the view into that path. When nothing is
 * left to do it puts the artwork back and stops its frame loop, so a robot at
 * rest is the logo itself and costs nothing.
 */
import { createFrameLoop } from "./frame-loop.ts";
import { REST, robotView, type Eyes, type Look, type Outline } from "./robot.ts";

const TURN = Math.PI * 2;
/** Spring of the head: it arrives in about a third of a second, with no swing. */
const STIFFNESS = 70;
const DAMPING = 15;
const BLINK_MS = 170;
/** A head let go faster than this, in radians per second, gets dizzy. */
const DIZZY_SPEED = 11;
const DIZZY_MS = 1500;

/** What the visor shows between two blinks. */
type Shown = { eyes: Eyes; screen?: readonly Outline[] };

const NORMAL: Shown = { eyes: "x" };

export type RobotActor = {
  /** Turn the face: radians from straight ahead, right and up are positive. */
  aim(yaw: number, pitch: number): void;
  /** Move the eyes on the visor, in units of the artboard. */
  gaze(u: number, v: number): void;
  /** Go back to the pose of the logo. */
  rest(): void;
  blink(): void;
  spin(turns?: number): void;
  /** Show the back of the head for this long. */
  turnAround(ms: number): void;
  wear(eyes: Eyes, ms: number): void;
  say(text: string, ms: number): void;
  dizzy(): void;
  /** Shut the eyes and let the head sink, until `false`. */
  sleep(on: boolean): void;
  grab(): void;
  /** Turn a grabbed head by this much. */
  drag(yaw: number, pitch: number): void;
  /** Let a grabbed head go, with its speed in radians per second. */
  drop(yaw: number, pitch: number): void;
  dispose(): void;
};

const clamp = (value: number, limit: number) => Math.max(-limit, Math.min(limit, value));

/** The logo tilts its head as far as it turns it. Every other view follows. */
const tilt = (yaw: number) => REST.roll * clamp(Math.sin(yaw) / Math.sin(REST.yaw), 1);

const reducedMotion = () => window.matchMedia("(prefers-reduced-motion: reduce)").matches;

let letters: Promise<typeof import("./robot-letters.ts")> | undefined;
/** The lettering, and the note on the back, once anything needs them. */
const loadLetters = () => (letters ??= import("./robot-letters.ts"));

export function createRobotActor(path: SVGPathElement): RobotActor {
  const artwork = path.getAttribute("d") ?? "";
  const still = reducedMotion();
  const head = { yaw: REST.yaw, pitch: REST.pitch };
  const speed = { yaw: 0, pitch: 0 };
  const target = { yaw: REST.yaw, pitch: REST.pitch };
  const eyes = { u: 0, v: 0 };
  const eyesTo = { u: 0, v: 0 };
  let held = false;
  let coasting = false;
  let asleep = false;
  let clock = 0;
  let dizzyLeft = 0;
  let twist = 0;
  let blinkAt = -1;
  let shown = NORMAL;
  let next: Shown | null = null;
  let note: readonly Outline[] | undefined;
  let back: ReturnType<typeof setTimeout> | undefined;

  const lid = () => {
    if (asleep) return 1;
    if (blinkAt < 0) return 0;
    return Math.sin(Math.PI * Math.min(1, (clock - blinkAt) / BLINK_MS));
  };

  const atRest = () =>
    head.yaw === REST.yaw &&
    head.pitch === REST.pitch &&
    eyes.u === 0 &&
    eyes.v === 0 &&
    twist === 0 &&
    shown === NORMAL &&
    lid() === 0;

  const draw = () => {
    if (atRest()) {
      path.setAttribute("d", artwork);
      return;
    }
    const shut = lid();
    const sway = dizzyLeft > 0 ? Math.sin(clock / 90) * 0.16 * (dizzyLeft / DIZZY_MS) : 0;
    const breath = asleep ? Math.sin(clock / 900) * 0.03 : 0;
    const look: Look = {
      pose: { yaw: head.yaw + sway, pitch: head.pitch + breath, roll: tilt(head.yaw) - sway * 0.6 },
      eyes: shown.eyes,
      lids: [shut, shut],
      gaze: [eyes.u, eyes.v],
      twist,
      note,
      screen: shown.screen?.map((outline) =>
        outline.map(([x, y]) => [x, y * Math.max(0.04, 1 - shut)] as const),
      ),
    };
    path.setAttribute("d", robotView(look));
  };

  /** One step of a spring to `to`. It lands exactly. */
  const settle = (axis: "yaw" | "pitch", dt: number) => {
    const off = target[axis] - head[axis];
    speed[axis] += (off * STIFFNESS - speed[axis] * DAMPING) * dt;
    head[axis] += speed[axis] * dt;
    if (Math.abs(target[axis] - head[axis]) < 0.002 && Math.abs(speed[axis]) < 0.02) {
      head[axis] = target[axis];
      speed[axis] = 0;
      return true;
    }
    return false;
  };

  const step = (ms: number) => {
    clock += ms;
    const dt = ms / 1000;
    let moving = held;
    if (coasting) {
      moving = true;
      head.yaw += speed.yaw * dt;
      head.pitch = clamp(head.pitch + speed.pitch * dt, 1.2);
      const drag = Math.exp(-1.7 * dt);
      speed.yaw *= drag;
      speed.pitch *= drag;
      if (Math.abs(speed.yaw) < 2.4) {
        coasting = false;
        nearest();
      }
    } else if (!held) {
      const yaw = settle("yaw", dt);
      const pitch = settle("pitch", dt);
      moving = !yaw || !pitch;
      if (!moving && Math.abs(head.yaw) > Math.PI) {
        const turns = Math.round(head.yaw / TURN) * TURN;
        // Subtract from the target first, so that the head lands on it exactly.
        target.yaw = Math.abs(target.yaw - turns - REST.yaw) < 1e-9 ? REST.yaw : target.yaw - turns;
        head.yaw = target.yaw;
      }
    }
    for (const axis of ["u", "v"] as const) {
      const off = eyesTo[axis] - eyes[axis];
      eyes[axis] = Math.abs(off) < 0.3 ? eyesTo[axis] : eyes[axis] + off * Math.min(1, dt * 16);
      moving ||= eyes[axis] !== eyesTo[axis];
    }
    if (blinkAt >= 0) {
      const passed = clock - blinkAt;
      if (next && passed >= BLINK_MS / 2) {
        shown = next;
        next = null;
      }
      if (passed >= BLINK_MS) blinkAt = -1;
      moving = true;
    }
    if (dizzyLeft > 0) {
      dizzyLeft -= ms;
      twist += dt * 9;
      if (dizzyLeft <= 0) twist = 0;
      moving = true;
    }
    draw();
    return moving || asleep;
  };

  const loop = createFrameLoop(path.ownerSVGElement ?? path, step);

  /** Aim at the same direction the short way around. */
  function nearest() {
    const turns = Math.round((head.yaw - target.yaw) / TURN);
    target.yaw += turns * TURN;
  }

  const show = (to: Shown, ms: number) => {
    clearTimeout(back);
    next = to;
    blinkAt = clock;
    loop.start();
    if (to !== NORMAL) back = setTimeout(() => show(NORMAL, 0), ms);
  };

  const wake = () => {
    asleep = false;
  };

  /** The back is written on only once somebody turns the head around. */
  const engrave = () => {
    void loadLetters().then(({ lettering }) => {
      note = lettering("TODO", 170, 56);
    });
  };

  const actor: RobotActor = {
    aim(yaw, pitch) {
      if (still || held || coasting) return;
      wake();
      target.yaw = yaw;
      target.pitch = pitch;
      nearest();
      loop.start();
    },
    gaze(u, v) {
      if (still) return;
      eyesTo.u = u;
      eyesTo.v = v;
      loop.start();
    },
    rest() {
      eyesTo.u = 0;
      eyesTo.v = 0;
      target.yaw = REST.yaw;
      target.pitch = REST.pitch;
      if (!held && !coasting) nearest();
      loop.start();
    },
    blink() {
      if (still || blinkAt >= 0 || asleep) return;
      blinkAt = clock;
      loop.start();
    },
    spin(turns = 1) {
      if (still) return;
      wake();
      engrave();
      target.yaw += TURN * turns;
      loop.start();
    },
    turnAround(ms) {
      if (still) return;
      engrave();
      actor.aim(Math.PI, 0);
      setTimeout(() => actor.rest(), ms);
    },
    wear(kind, ms) {
      wake();
      show({ eyes: kind }, ms);
    },
    say(text, ms) {
      wake();
      void loadLetters().then(({ lettering }) => {
        show({ eyes: "x", screen: lettering(text, 206, 66) }, ms);
      });
    },
    dizzy() {
      if (still) return;
      wake();
      dizzyLeft = DIZZY_MS;
      loop.start();
      setTimeout(() => actor.say("OOF!", 1200), DIZZY_MS);
    },
    sleep(on) {
      if (still || on === asleep) return;
      asleep = on;
      target.yaw = on ? 0.35 : REST.yaw;
      target.pitch = on ? -0.3 : REST.pitch;
      nearest();
      if (!on) actor.blink();
      loop.start();
    },
    grab() {
      wake();
      held = true;
      coasting = false;
      speed.yaw = 0;
      speed.pitch = 0;
      engrave();
      loop.start();
    },
    drag(yaw, pitch) {
      head.yaw += yaw;
      head.pitch = clamp(head.pitch + pitch, 1.2);
    },
    drop(yaw, pitch) {
      held = false;
      if (still) {
        loop.start();
        return;
      }
      speed.yaw = clamp(yaw, 40);
      speed.pitch = clamp(pitch, 10);
      coasting = Math.abs(speed.yaw) > 2.4;
      if (Math.abs(speed.yaw) > DIZZY_SPEED) actor.dizzy();
      if (!coasting) nearest();
      loop.start();
    },
    dispose() {
      clearTimeout(back);
      loop.dispose();
      path.setAttribute("d", artwork);
    },
  };
  return actor;
}

/** Blink now and then, never in step with another robot. */
export function keepBlinking(actor: RobotActor): () => void {
  let timer: ReturnType<typeof setTimeout>;
  const wait = () => {
    timer = setTimeout(() => {
      actor.blink();
      wait();
    }, 3500 + Math.random() * 5500);
  };
  wait();
  return () => clearTimeout(timer);
}

/**
 * Face the pointer while it moves, and rest when it stops. `reach` is the
 * largest turn in radians, `from` the pose it is counted from.
 */
export function watchPointer(
  actor: RobotActor,
  element: Element,
  { reach, from }: { reach: readonly [number, number]; from: readonly [number, number] },
): () => void {
  let quiet: ReturnType<typeof setTimeout>;
  const onMove = (event: PointerEvent) => {
    if (event.pointerType === "touch") return;
    const box = element.getBoundingClientRect();
    if (box.width === 0 || box.bottom < 0 || box.top > window.innerHeight) return;
    const x = (event.clientX - box.left - box.width / 2) / (window.innerWidth * 0.5);
    const y = (event.clientY - box.top - box.height / 2) / (window.innerHeight * 0.6);
    actor.aim(from[0] + clamp(x, 1) * reach[0], from[1] - clamp(y, 1) * reach[1]);
    clearTimeout(quiet);
    quiet = setTimeout(() => actor.rest(), 2200);
  };
  window.addEventListener("pointermove", onMove, { passive: true });
  return () => {
    clearTimeout(quiet);
    window.removeEventListener("pointermove", onMove);
  };
}

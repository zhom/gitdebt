/**
 * The robots of a page: the mark in the header, the one on the foot of the
 * sheet, and what they do for a reader who tries things.
 *
 * `Brand.astro` loads this when the page is idle. Without it every mark is the
 * finished logo.
 */
import {
  createRobotActor,
  keepBlinking,
  watchPointer,
  type RobotActor,
} from "./robot-actor.ts";
import { REST } from "./robot.ts";
import { brailleLogo } from "./robot-terminal.ts";

/** Quick pokes in a row, and what each one gets. */
const POKES: ((actor: RobotActor) => void)[] = [
  (actor) => actor.say("HI!", 1600),
  (actor) => actor.wear("happy", 1600),
  (actor) => actor.wear("heart", 1800),
  (actor) => actor.wear("star", 1800),
  (actor) => {
    actor.spin(2);
    actor.dizzy();
  },
];
const POKE_WINDOW_MS = 2600;
const SLEEPY_MS = 30_000;

/** Words that a reader can type anywhere on a page. */
const WORDS: Record<string, (robots: Robots) => void> = {
  stars: ({ all }) => all((actor) => actor.wear("star", 4000)),
  todo: ({ all }) => all((actor) => actor.turnAround(2600)),
  robot: ({ follow }) => follow(),
};

const KONAMI = [
  "ArrowUp",
  "ArrowUp",
  "ArrowDown",
  "ArrowDown",
  "ArrowLeft",
  "ArrowRight",
  "ArrowLeft",
  "ArrowRight",
  "b",
  "a",
].join(" ");

type Robots = {
  all(act: (actor: RobotActor) => void): void;
  /** Let a robot out that follows the pointer, or call it back. */
  follow(): void;
};

/** The robot on the wordmark: turn it by hand, poke it, or let it sleep. */
function perch(button: HTMLElement, path: SVGPathElement): RobotActor {
  const actor = createRobotActor(path);
  let last = { x: 0, y: 0, at: 0 };
  let speed = { yaw: 0, pitch: 0 };
  let travel = 0;
  let pokes = 0;
  let pokedAt = 0;
  let sleepy: ReturnType<typeof setTimeout>;

  const poke = () => {
    const now = performance.now();
    pokes = now - pokedAt < POKE_WINDOW_MS ? pokes + 1 : 0;
    pokedAt = now;
    POKES[pokes % POKES.length](actor);
  };
  const stir = () => {
    actor.sleep(false);
    clearTimeout(sleepy);
    sleepy = setTimeout(() => actor.sleep(true), SLEEPY_MS);
  };

  button.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    button.setPointerCapture(event.pointerId);
    last = { x: event.clientX, y: event.clientY, at: event.timeStamp };
    speed = { yaw: 0, pitch: 0 };
    travel = 0;
    actor.grab();
  });
  button.addEventListener("pointermove", (event) => {
    if (!button.hasPointerCapture(event.pointerId)) return;
    // A full turn for a drag of twice the robot's width.
    const scale = Math.PI / button.clientWidth;
    const yaw = (event.clientX - last.x) * scale;
    const pitch = (last.y - event.clientY) * scale;
    const seconds = Math.max(0.004, (event.timeStamp - last.at) / 1000);
    speed = { yaw: yaw / seconds, pitch: pitch / seconds };
    travel += Math.abs(event.clientX - last.x) + Math.abs(event.clientY - last.y);
    last = { x: event.clientX, y: event.clientY, at: event.timeStamp };
    actor.drag(yaw, pitch);
  });
  const release = (event: PointerEvent) => {
    if (!button.hasPointerCapture(event.pointerId)) return;
    button.releasePointerCapture(event.pointerId);
    const paused = event.timeStamp - last.at > 80;
    actor.drop(paused ? 0 : speed.yaw, paused ? 0 : speed.pitch);
    actor.rest();
  };
  button.addEventListener("pointerup", release);
  button.addEventListener("pointercancel", release);
  // A click comes from the keyboard too, where nothing has traveled.
  button.addEventListener("click", () => {
    if (travel < 6) poke();
    travel = 0;
  });
  button.addEventListener("keydown", (event) => {
    if (event.key === "ArrowLeft") actor.spin(-1);
    else if (event.key === "ArrowRight") actor.spin(1);
    else return;
    event.preventDefault();
  });

  watchPointer(actor, button, { reach: [0.75, 0.4], from: [0, 0] });
  keepBlinking(actor);
  window.addEventListener("pointermove", stir, { passive: true });
  window.addEventListener("scroll", stir, { passive: true });
  stir();

  // It comes up from behind the word each time a reader reaches the foot of
  // the sheet. It goes down only while it is off screen, and only for somebody
  // who scrolls: a screenshot of the whole page shows it in its place.
  const svg = path.ownerSVGElement;
  if (svg && !window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
    const observer = new IntersectionObserver((entries) => {
      const seen = entries[entries.length - 1]?.isIntersecting ?? true;
      svg.toggleAttribute("data-down", !seen);
    });
    for (const type of ["wheel", "touchmove", "keydown"] as const) {
      window.addEventListener(type, () => observer.observe(button), { passive: true, once: true });
    }
  }
  return actor;
}

function listen(robots: Robots) {
  let typed = "";
  let keys: string[] = [];
  window.addEventListener("keydown", (event) => {
    const target = event.target instanceof Element ? event.target : null;
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    if (target?.closest("input, textarea, select, [contenteditable]")) return;
    keys = [...keys, event.key.length === 1 ? event.key.toLowerCase() : event.key].slice(-10);
    if (keys.join(" ") === KONAMI) {
      robots.all((actor) => {
        actor.wear("star", 6000);
        actor.spin(3);
      });
      robots.follow();
    }
    if (event.key.length !== 1) return;
    typed = (typed + event.key.toLowerCase()).slice(-12);
    for (const [word, act] of Object.entries(WORDS)) {
      if (typed.endsWith(word)) act(robots);
    }
  });
}

export function animateMarks(): void {
  const actors: RobotActor[] = [];
  for (const mark of document.querySelectorAll<HTMLElement>("[data-robot]")) {
    const path = mark.querySelector<SVGPathElement>("path");
    if (!path) continue;
    if (mark.dataset.robot === "perch") {
      actors.push(perch(mark, path));
      continue;
    }
    const actor = createRobotActor(path);
    // A small mark only glances: it is the logo first.
    watchPointer(actor, mark, { reach: [0.22, 0.16], from: [REST.yaw - 0.12, 0] });
    keepBlinking(actor);
    const link = mark.closest("a");
    link?.addEventListener("click", (event) => {
      if (window.location.pathname !== "/" || event.metaKey || event.ctrlKey) return;
      event.preventDefault();
      window.scrollTo({ top: 0 });
      actor.spin();
    });
    actors.push(actor);
  }

  const robots: Robots = {
    all: (act) => actors.forEach(act),
    follow: () => void import("./robot-pet.ts").then(({ togglePet }) => togglePet()),
  };
  listen(robots);

  console.log(
    `%c${brailleLogo(34)}\n%cType "robot" on this page, or run: curl https://gitdebt.com/robot`,
    "font-family: monospace; line-height: 1;",
    "font-family: monospace;",
  );
}

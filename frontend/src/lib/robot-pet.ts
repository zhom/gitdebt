/**
 * A robot that is out of its place on the sheet and follows the pointer.
 *
 * It keeps some distance, faces the way it moves, and falls asleep when the
 * pointer stands still. Nothing on the page reacts to it: it takes no pointer
 * events. Escape, or the same word again, sends it home.
 */
import logoSource from "../../../assets/gitdebt-logo.svg?raw";
import { createRobotActor, keepBlinking } from "./robot-actor.ts";
import { MARK_VIEWBOX, robotPath } from "./robot-path.ts";

const WIDTH = 84;
const HEIGHT = 59;
/** It stops this far from the pointer, so that it never covers the target. */
const DISTANCE = 78;
const SLEEPY_MS = 7000;

let recall: (() => void) | undefined;

export function togglePet(): void {
  if (recall) recall();
  else recall = letOut();
}

function letOut(): () => void {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("viewBox", MARK_VIEWBOX);
  svg.setAttribute("aria-hidden", "true");
  svg.setAttribute("class", "robot-pet");
  svg.setAttribute("width", String(WIDTH));
  svg.setAttribute("height", String(HEIGHT));
  const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
  path.setAttribute("fill", "currentColor");
  path.setAttribute("fill-rule", "evenodd");
  path.setAttribute("d", robotPath(logoSource));
  svg.append(path);
  document.body.append(svg);

  const actor = createRobotActor(path);
  const stopBlinking = keepBlinking(actor);
  const still = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  const home = { x: window.innerWidth / 2, y: window.innerHeight + HEIGHT };
  const at = { ...home };
  const pointer = { x: window.innerWidth / 2, y: window.innerHeight * 0.7 };
  let quietSince = performance.now();
  let asleep = false;
  let last = performance.now();
  let frame = 0;

  const onMove = (event: PointerEvent) => {
    pointer.x = event.clientX;
    pointer.y = event.clientY;
    quietSince = performance.now();
    if (!asleep) return;
    asleep = false;
    actor.sleep(false);
    actor.wear("happy", 900);
  };

  const tick = (now: number) => {
    const dt = Math.min(0.05, (now - last) / 1000);
    last = now;
    const [dx, dy] = [pointer.x - at.x, pointer.y - at.y];
    const far = Math.hypot(dx, dy);
    if (far > DISTANCE) {
      const pace = still ? 1 : 1 - Math.exp(-4.5 * dt);
      const part = ((far - DISTANCE) / far) * pace;
      at.x += dx * part;
      at.y += dy * part;
      actor.aim(Math.max(-1.1, Math.min(1.1, dx / 160)), Math.max(-0.6, Math.min(0.6, -dy / 300)));
    } else if (!asleep && now - quietSince > SLEEPY_MS) {
      asleep = true;
      actor.sleep(true);
    }
    const hop = far > DISTANCE + 6 && !still ? Math.abs(Math.sin(now / 90)) * 6 : 0;
    svg.style.transform = `translate(${at.x - WIDTH / 2}px, ${at.y - HEIGHT / 2 - hop}px)`;
    frame = requestAnimationFrame(tick);
  };
  frame = requestAnimationFrame(tick);

  const onKey = (event: KeyboardEvent) => {
    if (event.key === "Escape") togglePet();
  };
  window.addEventListener("pointermove", onMove, { passive: true });
  window.addEventListener("keydown", onKey);
  actor.say("HI!", 1500);

  return () => {
    recall = undefined;
    cancelAnimationFrame(frame);
    window.removeEventListener("pointermove", onMove);
    window.removeEventListener("keydown", onKey);
    stopBlinking();
    actor.dispose();
    svg.remove();
  };
}

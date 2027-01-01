import { useEffect, useRef } from "react";
import logoSource from "../../../assets/gitdebt-logo.svg?raw";
import { createRobotActor, keepBlinking } from "@/lib/robot-actor";
import { MARK_VIEWBOX, robotPath } from "@/lib/robot-path";
import { REST } from "@/lib/robot";
import { cn } from "@/lib/utils";

const ARTWORK = robotPath(logoSource);

/** Where the eyes stand while they read one line, and for how long. */
const LINE = [-22, -8, 6, 20] as const;
const WORD_MS = 230;

export type Mood = "reading" | "lost";

/**
 * The robot at work, where a page has to wait or has nothing to show.
 *
 * `reading` runs its eyes along lines, as gitdebt does with a history. `lost`
 * looks to both sides. The words beside it carry the state, so it is hidden
 * from assistive technology.
 */
export function Robot({
  mood,
  says = "??",
  className,
}: {
  mood: Mood;
  /** What a lost robot shows on its visor, in the letters it has. */
  says?: string;
  className?: string;
}) {
  const pathRef = useRef<SVGPathElement>(null);

  useEffect(() => {
    const path = pathRef.current;
    if (!path) return;
    const actor = createRobotActor(path);
    const stopBlinking = keepBlinking(actor);
    let step = 0;
    let timer: ReturnType<typeof setTimeout>;
    const act = () => {
      let pause: number;
      if (mood === "reading") {
        const word = step % LINE.length;
        if (step === 0) actor.aim(REST.yaw * 0.55, -0.16);
        actor.gaze(LINE[word], 10 + (Math.floor(step / LINE.length) % 3) * 5);
        pause = word === LINE.length - 1 ? WORD_MS * 2 : WORD_MS;
      } else {
        const turn = step % 4;
        if (turn === 0) actor.aim(-0.7, 0.05);
        else if (turn === 1) actor.aim(0.75, 0.1);
        else if (turn === 2) {
          actor.aim(0, 0);
          actor.say(says, 1800);
        } else actor.rest();
        pause = turn === 2 ? 2300 : 1300;
      }
      step += 1;
      timer = setTimeout(act, pause);
    };
    timer = setTimeout(act, 400);
    return () => {
      clearTimeout(timer);
      stopBlinking();
      actor.dispose();
    };
  }, [mood, says]);

  return (
    <svg
      className={cn("block overflow-visible text-ink", className)}
      viewBox={MARK_VIEWBOX}
      fill="currentColor"
      aria-hidden="true"
      focusable="false"
    >
      <path ref={pathRef} fillRule="evenodd" d={ARTWORK} />
    </svg>
  );
}

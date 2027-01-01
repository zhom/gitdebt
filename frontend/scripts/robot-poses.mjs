import { REST, robotView } from "../src/lib/robot.ts";
import { lettering } from "../src/lib/robot-letters.ts";

const turned = (yaw, pitch = 0, roll = 0) => ({ yaw, pitch, roll });

/** Views that reach every branch: each face, each ear, each pair of eyes. */
const LOOKS = [
  { pose: REST },
  { pose: { yaw: -REST.yaw, pitch: REST.pitch, roll: -REST.roll } },
  { pose: turned(0), text: "5,138" },
  { pose: turned(0.3, 0.1, -0.05), eyes: "star" },
  { pose: turned(-0.2, -0.3, 0.1), eyes: "heart", gaze: [-12, 6] },
  { pose: turned(0.8, 0.2), eyes: "happy" },
  { pose: turned(1.2), eyes: "line" },
  { pose: turned(1.57) },
  { pose: turned(1.9, 0.1) },
  { pose: turned(2.6, -0.2) },
  { pose: turned(3.14) },
  { pose: turned(4.1, 0.3, 0.2) },
  { pose: turned(5.4), lids: [0, 1] },
  { pose: turned(0.4, 0.9), lids: [0.5, 0.5], twist: 0.7 },
  { pose: turned(-0.5, -1.2, 0.3) },
  { pose: turned(0.55, 0, -0.1), text: "12.3K" },
];

export function recordedPoses() {
  const note = lettering("TODO", 170, 56);
  return LOOKS.map(({ text, ...look }) => ({
    ...look,
    ...(text ? { text } : {}),
    d: robotView({ ...look, note, ...(text ? { screen: lettering(text, 206, 66) } : {}) }),
  }));
}

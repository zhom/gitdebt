/**
 * Write the files that are made from the robot's model.
 *
 *     node --experimental-strip-types scripts/robot-files.mjs
 *
 * `assets/robot-poses.json` records views for the tests of both engines. Run
 * this after a wanted change to `src/lib/robot.ts` or to the model, look at the
 * result, and make the same change in `backend/src/robot.rs`. The images come
 * from `cargo run -p backend --example logo_assets`.
 */
import { mkdir, writeFile } from "node:fs/promises";

import { robotStl } from "../src/lib/robot-stl.ts";
import { recordedPoses } from "./robot-poses.mjs";

const rows = recordedPoses().map((row) => JSON.stringify(row));
await writeFile(
  new URL("../../assets/robot-poses.json", import.meta.url),
  `[\n${rows.join(",\n")}\n]\n`,
);

const folder = new URL("../public/robot/", import.meta.url);
await mkdir(folder, { recursive: true });
await writeFile(new URL("gitdebt-robot.stl", folder), robotStl());

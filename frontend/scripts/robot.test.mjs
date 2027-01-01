import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

import { REST, robotOutlines, robotView } from "../src/lib/robot.ts";
import { robotShells, robotStl, volume } from "../src/lib/robot-stl.ts";
import { lettering } from "../src/lib/robot-letters.ts";
import { brailleLogo, terminalFilm } from "../src/lib/robot-terminal.ts";
import { recordedPoses } from "./robot-poses.mjs";

const asset = (name) => new URL(`../../assets/${name}`, import.meta.url);

test("the recorded views are what the engine draws", async () => {
  const recorded = JSON.parse(await readFile(asset("robot-poses.json"), "utf8"));
  assert.deepEqual(recorded, recordedPoses());
});

/** Where a horizontal line enters and leaves the ink, under the evenodd rule. */
function crossings(outlines, y) {
  const found = [];
  for (const outline of outlines) {
    outline.forEach(([ax, ay], index) => {
      const [bx, by] = outline[(index + 1) % outline.length];
      if (ay <= y !== by <= y) found.push(ax + ((y - ay) / (by - ay)) * (bx - ax));
    });
  }
  return found.sort((a, b) => a - b);
}

/** The artwork's curves as points. It uses few of the path commands. */
async function artwork() {
  const svg = await readFile(asset("gitdebt-logo.svg"), "utf8");
  const tokens = svg.match(/ d="(M320[^"]+)"/)[1].match(/[a-zA-Z]|-?(?:\d+\.\d+|\.\d+|\d+)/g);
  const outlines = [];
  let [x, y, cx, cy, command, i] = [0, 0, 0, 0, "", 0];
  let points = [];
  const read = () => Number(tokens[i++]);
  const curve = (x1, y1, x2, y2, ex, ey) => {
    for (let step = 1; step <= 12; step += 1) {
      const [t, u] = [step / 12, 1 - step / 12];
      const mix = (a, b, c, d) => u ** 3 * a + 3 * u * u * t * b + 3 * u * t * t * c + t ** 3 * d;
      points.push([mix(x, x1, x2, ex), mix(y, y1, y2, ey)]);
    }
    [cx, cy, x, y] = [x2, y2, ex, ey];
  };
  while (i < tokens.length) {
    if (/[a-z]/i.test(tokens[i])) command = tokens[i++];
    if (command === "M" || command === "m") {
      if (points.length) outlines.push(points);
      const [px, py] = [read(), read()];
      [x, y] = command === "m" ? [x + px, y + py] : [px, py];
      points = [[x, y]];
      [cx, cy] = [x, y];
    } else if (command === "c") {
      const v = Array.from({ length: 6 }, read);
      curve(x + v[0], y + v[1], x + v[2], y + v[3], x + v[4], y + v[5]);
    } else if (command === "s") {
      const v = Array.from({ length: 4 }, read);
      curve(2 * x - cx, 2 * y - cy, x + v[0], y + v[1], x + v[2], y + v[3]);
    } else if (command === "q") {
      const v = Array.from({ length: 4 }, read);
      const [qx, qy, ex, ey] = [x + v[0], y + v[1], x + v[2], y + v[3]];
      const two = 2 / 3;
      curve(x + two * (qx - x), y + two * (qy - y), ex + two * (qx - ex), ey + two * (qy - ey), ex, ey);
    } else if (command === "l") {
      points.push([(x += read()), (y += read())]);
    } else if (command === "H") {
      points.push([(x = read()), y]);
    } else if (command === "S") {
      const v = Array.from({ length: 4 }, read);
      curve(2 * x - cx, 2 * y - cy, v[0], v[1], v[2], v[3]);
    } else if (command === "z") {
      [x, y] = points[0];
    } else {
      throw new Error(`the artwork uses ${command}, which this test cannot read`);
    }
  }
  outlines.push(points);
  return outlines;
}

test("the robot at rest is the artwork", async () => {
  const [logo, robot] = [await artwork(), robotOutlines({ pose: REST })];
  let [ink, wrong] = [0, 0];
  for (let y = 100.5; y < 416; y += 1) {
    const [drawn, solid] = [crossings(logo, y), crossings(robot, y)];
    const inked = (edges, x) => edges.filter((edge) => edge < x).length % 2 === 1;
    for (let x = 36.5; x < 478; x += 1) {
      const wanted = inked(drawn, x);
      ink += Number(wanted);
      wrong += Number(wanted !== inked(solid, x));
    }
  }
  assert.ok(ink > 20_000, `${ink} points of ink`);
  assert.ok(wrong / ink < 0.008, `${((100 * wrong) / ink).toFixed(2)}% differs`);
});

test("a view has no broken coordinate", () => {
  for (let step = 0; step < 48; step += 1) {
    const pose = { yaw: (step * Math.PI) / 24, pitch: Math.sin(step) * 1.2, roll: 0 };
    assert.match(robotView({ pose, note: lettering("TODO", 170, 56) }), /^(M[-\d. L]+Z)+$/);
  }
});

test("every shell of the printed robot is closed", () => {
  for (const shell of robotShells()) {
    assert.ok(volume(shell) > 0);
    const edges = new Map();
    for (const corners of shell) {
      corners.forEach((from, index) => {
        const to = corners[(index + 1) % 3];
        if (from.join() === to.join()) return;
        edges.set(`${from}|${to}`, (edges.get(`${from}|${to}`) ?? 0) + 1);
      });
    }
    for (const [edge, count] of edges) {
      const [from, to] = edge.split("|");
      assert.equal(edges.get(`${to}|${from}`), count, `an open edge at ${edge}`);
    }
  }
});

test("the published file is the robot of this model", async () => {
  const file = new URL("../public/robot/gitdebt-robot.stl", import.meta.url);
  assert.ok(Buffer.from(robotStl()).equals(await readFile(file)));
});

test("the terminal film opens and ends on the logo", () => {
  const film = terminalFilm(44, lettering);
  assert.equal(film.cuts[0][0], film.cuts.at(-1)[0]);
  for (const view of film.views) assert.equal(view.split("\n").length, film.height);
  const seconds = film.cuts.reduce((sum, [, ms]) => sum + ms, 0) / 1000;
  assert.ok(seconds > 8 && seconds < 16, `${seconds}s`);
  assert.match(brailleLogo(34), /[\u2801-\u28ff]{8}/);
});

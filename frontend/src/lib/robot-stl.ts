/**
 * The robot as a file for a 3D printer.
 *
 * The parts of the model become closed shells: the head with a sunken visor,
 * the eyes, the ears, and the note on the back. The gaps of the logo are cut
 * into it as grooves.
 */
import model from "../../../assets/robot-model.json" with { type: "json" };
import type { Outline, Point } from "./robot.ts";
import { lettering } from "./robot-letters.ts";

type Vertex = readonly [number, number, number];
export type Triangle = readonly [Vertex, Vertex, Vertex];

const WIDTH_MM = 80;
const GROOVE = 9;
const PLATE = 14;
const VISOR_DEPTH = 13;
const BACK_EDGE = 22;

const { depth, halfWidth, halfHeight, ear } = model;

const MM = WIDTH_MM / (2 * (halfWidth + ear.stand));

/** The printed head without its ears, in millimeters. */
export const HEAD_MM = {
  width: 2 * halfWidth * MM,
  height: 2 * halfHeight * MM,
  depth: depth * MM,
};

/** A ring of an outline at one height. */
type Ring = Vertex[];

const inset = (outline: Outline, by: number, [w, h]: Point, [cx, cy]: Point = [0, 0]): Outline =>
  outline.map(([u, v]) => [cx + (u - cx) * (1 - by / w), cy + (v - cy) * (1 - by / h)]);

/** The wall between rings of one length, with a lid on the first and the last. */
function shell(rings: Ring[]): Triangle[] {
  const out: Triangle[] = [];
  const count = rings[0].length;
  for (let level = 0; level + 1 < rings.length; level += 1) {
    const [a, b] = [rings[level], rings[level + 1]];
    for (let index = 0; index < count; index += 1) {
      const next = (index + 1) % count;
      out.push([a[index], a[next], b[next]], [a[index], b[next], b[index]]);
    }
  }
  const [first, last] = [rings[0], rings[rings.length - 1]];
  for (let index = 1; index + 1 < count; index += 1) {
    out.push([first[0], first[index + 1], first[index]], [last[0], last[index], last[index + 1]]);
  }
  return facingOut(out);
}

/** Volume of a closed shell. It is negative when the triangles face inward. */
export function volume(triangles: readonly Triangle[]): number {
  return triangles.reduce(
    (sum, [a, b, c]) =>
      sum +
      (a[0] * (b[1] * c[2] - b[2] * c[1]) -
        a[1] * (b[0] * c[2] - b[2] * c[0]) +
        a[2] * (b[0] * c[1] - b[1] * c[0])) /
        6,
    0,
  );
}

function facingOut(triangles: Triangle[]): Triangle[] {
  return volume(triangles) > 0 ? triangles : triangles.map(([a, b, c]) => [a, c, b]);
}

const cross = (o: Point, a: Point, b: Point) =>
  (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);

const area = (outline: Outline) =>
  outline.reduce((sum, [x, y], index) => {
    const [nx, ny] = outline[(index + 1) % outline.length];
    return sum + (x * ny - nx * y) / 2;
  }, 0);

/** Triangles of a simple outline, by cutting off one corner after the other. */
function triangulate(outline: Outline): [Point, Point, Point][] {
  const left = area(outline) > 0 ? [...outline] : [...outline].reverse();
  const out: [Point, Point, Point][] = [];
  while (left.length > 3) {
    const at = left.findIndex((tip, index) => {
      const before = left[(index + left.length - 1) % left.length];
      const after = left[(index + 1) % left.length];
      if (cross(before, tip, after) <= 1e-9) return false;
      return !left.some(
        (point) =>
          !same(point, before) &&
          !same(point, tip) &&
          !same(point, after) &&
          cross(before, tip, point) >= 0 &&
          cross(tip, after, point) >= 0 &&
          cross(after, before, point) >= 0,
      );
    });
    const index = at < 0 ? 0 : at;
    out.push([
      left[(index + left.length - 1) % left.length],
      left[index],
      left[(index + 1) % left.length],
    ]);
    left.splice(index, 1);
  }
  out.push([left[0], left[1], left[2]]);
  return out;
}

const same = (a: Point, b: Point) => a[0] === b[0] && a[1] === b[1];

/** One outline and its holes as a single outline, joined by a cut to each. */
function joined(outer: Outline, holes: Outline[]): Outline {
  let out = area(outer) > 0 ? [...outer] : [...outer].reverse();
  for (const hole of holes) {
    const ring = area(hole) < 0 ? [...hole] : [...hole].reverse();
    let best = { from: 0, to: 0, distance: Infinity };
    out.forEach(([x, y], from) =>
      ring.forEach(([u, v], to) => {
        const distance = Math.hypot(x - u, y - v);
        if (distance < best.distance) best = { from, to, distance };
      }),
    );
    out = [
      ...out.slice(0, best.from + 1),
      ...ring.slice(best.to),
      ...ring.slice(0, best.to + 1),
      ...out.slice(best.from),
    ];
  }
  return out;
}

/** An outline with holes, raised from `bottom` to `top`. */
function prism(outer: Outline, holes: Outline[], place: (point: Point, z: number) => Vertex, bottom: number, top: number): Triangle[] {
  const out: Triangle[] = [];
  for (const [a, b, c] of triangulate(joined(outer, holes))) {
    out.push([place(a, top), place(b, top), place(c, top)]);
    out.push([place(a, bottom), place(c, bottom), place(b, bottom)]);
  }
  const walls = [
    area(outer) > 0 ? outer : [...outer].reverse(),
    ...holes.map((hole) => (area(hole) < 0 ? hole : [...hole].reverse())),
  ];
  for (const wall of walls) {
    wall.forEach((a, index) => {
      const b = wall[(index + 1) % wall.length];
      out.push([place(a, bottom), place(b, bottom), place(b, top)]);
      out.push([place(a, bottom), place(b, top), place(a, top)]);
    });
  }
  return facingOut(out);
}

/** Every closed shell of the robot, upright, in millimeters. */
export function robotShells(): Triangle[][] {
  // The model looks along z with y down. A printer has z up.
  const put = (x: number, y: number, z: number): Vertex => [
    x * MM,
    -(z + depth / 2) * MM,
    (halfHeight - y) * MM,
  ];
  const at = (outline: Outline, z: number): Ring => outline.map(([u, v]) => put(u, v, z));
  const size: Point = [halfWidth, halfHeight];
  const face = model.face.map(([u, v]): Point => [u, v]);
  const visor = model.visor.map(([u, v]): Point => [u, v]);
  const groove = inset(face, GROOVE, size);

  const head = shell([
    at(visor, -VISOR_DEPTH),
    at(visor, 0),
    at(face, 0),
    at(face, -PLATE),
    at(groove, -PLATE),
    at(groove, -PLATE - GROOVE),
    at(face, -PLATE - GROOVE),
    at(face, BACK_EDGE - depth),
    at(inset(face, BACK_EDGE * 0.3, size), BACK_EDGE * 0.3 - depth),
    at(inset(face, BACK_EDGE, size), -depth),
  ]);

  const eyes = model.eyes.map(({ at: [u, v], outline }) =>
    prism(
      outline.map(([du, dv]): Point => [u + du, v + dv]),
      [],
      ([x, y], z) => put(x, y, z),
      -VISOR_DEPTH - 2,
      -2,
    ),
  );

  const lobe = ear.outline.map(([z, y]): Point => [z, y]);
  const middle: Point = [
    (Math.max(...lobe.map(([z]) => z)) + Math.min(...lobe.map(([z]) => z))) / 2,
    (Math.max(...lobe.map(([, y]) => y)) + Math.min(...lobe.map(([, y]) => y))) / 2,
  ];
  const stem = inset(lobe, GROOVE, [50, 50], middle);
  const ears = [-1, 1].map((side) => {
    const ring = (outline: Outline, x: number) => outline.map(([z, y]) => put(side * x, y, z));
    return shell([
      ring(stem, halfWidth - 6),
      ring(stem, halfWidth + GROOVE),
      ring(lobe, halfWidth + GROOVE),
      ring(lobe, halfWidth + ear.stand),
    ]);
  });

  // A letter with a counter comes as its outline and then the counter.
  const letters = lettering("TODO", 170, 56);
  const inside = (hole: Outline, outer: Outline) => {
    const xs = outer.map(([x]) => x);
    const ys = outer.map(([, y]) => y);
    return hole.every(
      ([x, y]) =>
        x > Math.min(...xs) && x < Math.max(...xs) && y > Math.min(...ys) && y < Math.max(...ys),
    );
  };
  const outers = letters.filter((letter) => !letters.some((other) => other !== letter && inside(letter, other)));
  const note = outers.map((outer) =>
    prism(
      outer,
      letters.filter((letter) => letter !== outer && inside(letter, outer)),
      ([x, y], z) => put(-x, y, z),
      -depth - 8,
      -depth + 4,
    ),
  );

  return [head, ...eyes, ...ears, ...note];
}

/** All shells as a binary STL file. */
export function robotStl(): Uint8Array {
  const triangles = robotShells().flat();
  const bytes = new Uint8Array(84 + triangles.length * 50);
  bytes.set(new TextEncoder().encode("gitdebt robot, millimeters. gitdebt.com/robot"));
  const view = new DataView(bytes.buffer);
  view.setUint32(80, triangles.length, true);
  triangles.forEach(([a, b, c], index) => {
    const [ux, uy, uz] = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    const [vx, vy, vz] = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    const normal = [uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx];
    const length = Math.hypot(...normal) || 1;
    [...normal.map((part) => part / length), ...a, ...b, ...c].forEach((value, slot) => {
      view.setFloat32(84 + index * 50 + slot * 4, value, true);
    });
  });
  return bytes;
}

/**
 * The README check, read while it runs.
 *
 * The API streams three kinds of event: `readme` (the shape of the file, sent
 * at once), `answer` (one image, the moment it answers) and `report` (the whole
 * result). `takeEvents` and `pictures` are pure, so
 * `scripts/readme-check.test.mjs` runs them under `node --test`.
 */

import type { ReadmeTarget } from "./readme-target";

export type ImageStatus = "ok" | "broken" | "unknown";

/** An image address in the file. `source` is one version of a `<picture>`. */
export type Place = { line: number; url: string; source: boolean };

export type Shape = { path: string; outline: string; images: Place[] };

export type CheckedImage = Place & {
  status: ImageStatus;
  reason?: string;
  replacement?: { url: string; shows: string };
};

export type Report = {
  owner: string;
  repo: string;
  path: string;
  edit_url: string;
  images: CheckedImage[];
  broken: number;
  replaced: number;
  fixed: string;
};

export type Answer = { url: string; status: ImageStatus };

export type StreamEvent = { name: string; data: string };

/** The complete events at the start of `buffer`, and what is left of it. */
export function takeEvents(buffer: string): { events: StreamEvent[]; rest: string } {
  const blocks = buffer.split("\n\n");
  const rest = blocks.pop() ?? "";
  const events: StreamEvent[] = [];
  for (const block of blocks) {
    let name = "";
    const data: string[] = [];
    for (const line of block.split("\n")) {
      if (line.startsWith("event:")) name = line.slice(6).trim();
      else if (line.startsWith("data:")) data.push(line.slice(5).replace(/^ /, ""));
    }
    if (name && data.length > 0) events.push({ name, data: data.join("\n") });
  }
  return { events, rest };
}

/** One picture on the page: the image, and every address that can fill it. */
export type Picture<T extends Place> = { image: T; versions: T[] };

/** A `<picture>` is one picture, however many `<source>` lines it has. */
export function pictures<T extends Place>(images: T[]): Picture<T>[] {
  const found: Picture<T>[] = [];
  let versions: T[] = [];
  for (const image of images) {
    versions.push(image);
    if (image.source) continue;
    found.push({ image, versions });
    versions = [];
  }
  const last = versions.at(-1);
  if (last) found.push({ image: last, versions });
  return found;
}

/** The state of a picture is the state of its worst version. */
export function pictureStatus<T extends Place>(
  picture: Picture<T>,
  statusOf: (version: T) => ImageStatus | undefined,
): ImageStatus | "asked" {
  const all = picture.versions.map(statusOf);
  if (all.includes("broken")) return "broken";
  if (all.includes(undefined)) return "asked";
  return all.includes("unknown") ? "unknown" : "ok";
}

export function checkAddress(apiBase: string, target: ReadmeTarget): string {
  return `${apiBase}/api/readme/${target.owner}/${target.repo}/check`;
}

type HeadStart = { url: string; response: Promise<Response | null> };

declare global {
  interface Window {
    /** Set by the inline script of `/fix`, before this code has loaded. */
    readmeCheck?: HeadStart;
  }
}

/** The request that the page sent before its scripts were here, once. */
function headStart(url: string): Promise<Response | null> | null {
  const early = window.readmeCheck;
  window.readmeCheck = undefined;
  return early?.url === url ? early.response : null;
}

export class CheckError extends Error {
  readonly missing: boolean;
  constructor(missing: boolean) {
    super(missing ? "no README" : "the check did not finish");
    this.missing = missing;
  }
}

/** Run a check. `hear` gets the shape and the answers. Resolves to the report. */
export async function runCheck(
  apiBase: string,
  target: ReadmeTarget,
  hear: { shape: (shape: Shape) => void; answers: (answers: Answer[]) => void },
  signal: AbortSignal,
): Promise<Report> {
  const url = checkAddress(apiBase, target);
  const response = (await headStart(url)) ?? (await fetch(url, { signal }));
  if (!response.ok || !response.body) throw new CheckError(response.status === 404);
  const reader = response.body.pipeThrough(new TextDecoderStream()).getReader();
  let buffer = "";
  let report: Report | null = null;
  while (report === null) {
    const { value, done } = await reader.read();
    if (done || signal.aborted) break;
    const taken = takeEvents(buffer + value);
    buffer = taken.rest;
    const answers: Answer[] = [];
    for (const event of taken.events) {
      if (event.name === "readme") hear.shape(JSON.parse(event.data) as Shape);
      else if (event.name === "answer") answers.push(JSON.parse(event.data) as Answer);
      else if (event.name === "report") report = JSON.parse(event.data) as Report;
    }
    if (answers.length > 0) hear.answers(answers);
  }
  void reader.cancel().catch(() => {});
  if (!report) throw new CheckError(false);
  return report;
}

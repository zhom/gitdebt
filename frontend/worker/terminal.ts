/**
 * The robot's page for a terminal: `curl https://gitdebt.com/robot` plays it.
 *
 * The build has drawn every view into `robot/terminal.json`, so the Worker only
 * sends one after the other. The film ends by itself.
 */
import type { TerminalFilm } from "../src/lib/robot-terminal.ts";
import type { Assets } from "./readers.ts";

export const ROBOT_PAGE = "/robot";

const FILM = "/robot/terminal.json";
const TERMINALS = /^(?:curl|wget|httpie|xh|powershell)\b|WindowsPowerShell/i;

/** Whether a command-line client asks, and takes whatever the page is. */
export function isTerminal(request: Request): boolean {
  const accept = request.headers.get("accept") ?? "*/*";
  return (
    request.method === "GET" &&
    accept.startsWith("*/*") &&
    TERMINALS.test(request.headers.get("user-agent") ?? "")
  );
}

/** The parts of the answer: each view is drawn over the one before it. */
export function* filmParts(film: TerminalFilm, site: string): Generator<[string, number]> {
  let first = true;
  for (const [index, wait] of film.cuts) {
    // Up to the first line of the last view, and clear each line on the way.
    const back = first ? "\n" : `\x1b[${film.height}A`;
    first = false;
    const lines = film.views[index].split("\n").map((line) => `\x1b[2K${line}\n`);
    yield [back + lines.join(""), wait];
  }
  yield [`\n  gitdebt: star history of any GitHub repository\n  ${site}\n\n`, 0];
}

export async function playRobot(request: Request, assets: Assets): Promise<Response | null> {
  const url = new URL(request.url);
  const file = await assets.fetch(new Request(new URL(FILM, url)));
  if (!file.ok) return null;
  const parts = filmParts((await file.json()) as TerminalFilm, url.origin);
  const encoder = new TextEncoder();
  const body = new ReadableStream<Uint8Array>({
    async pull(controller) {
      const next = parts.next();
      if (next.done) {
        controller.close();
        return;
      }
      const [text, wait] = next.value;
      controller.enqueue(encoder.encode(text));
      if (wait > 0) await new Promise((resolve) => setTimeout(resolve, wait));
    },
  });
  return new Response(body, {
    headers: {
      "content-type": "text/plain; charset=utf-8",
      "cache-control": "no-store",
      "x-robots-tag": "noindex",
    },
  });
}

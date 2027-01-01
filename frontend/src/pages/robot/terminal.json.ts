import type { APIRoute } from "astro";
import { lettering } from "@/lib/robot-letters";
import { terminalFilm } from "@/lib/robot-terminal";

/** What the Worker plays to a terminal at `/robot` (`worker/terminal.ts`). */
export const prerender = true;

export const GET: APIRoute = () =>
  new Response(JSON.stringify(terminalFilm(52, lettering)), {
    headers: { "Content-Type": "application/json" },
  });

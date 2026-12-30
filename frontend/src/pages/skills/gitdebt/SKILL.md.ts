import type { APIRoute } from "astro";

import skill from "../../../../../skills/gitdebt/SKILL.md?raw";

/** The agent skill, from the folder that `npx skills add zhom/gitdebt` reads. */
export const prerender = true;

export const GET: APIRoute = () =>
  new Response(skill, {
    headers: { "Content-Type": "text/markdown; charset=utf-8" },
  });

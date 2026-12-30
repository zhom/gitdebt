import type { APIRoute } from "astro";

import { FAQ, KEY_FACTS } from "@/data/facts";
import { allDocs } from "@/lib/docs";

/** The whole documentation in one file, from the sources of `/docs`. */
export const prerender = true;

export const GET: APIRoute = async ({ site }) => {
  const origin = (site ?? new URL("https://gitdebt.com")).origin;
  const docs = await allDocs();

  const body = [
    "# gitdebt documentation",
    KEY_FACTS.map((fact) => `- ${fact.term}: ${fact.text}`).join("\n"),
    ...docs.flatMap((doc) => [
      `# ${doc.data.title}`,
      doc.data.description,
      (doc.body ?? "").trim().replaceAll("](/", `](${origin}/`),
    ]),
    "# Questions",
    ...FAQ.flatMap((item) => [`## ${item.question}`, item.answer]),
  ].join("\n\n");

  return new Response(`${body}\n`, {
    headers: { "Content-Type": "text/plain; charset=utf-8" },
  });
};

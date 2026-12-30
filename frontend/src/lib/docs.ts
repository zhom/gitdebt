import { getCollection, type CollectionEntry } from "astro:content";

export type Doc = CollectionEntry<"docs">;

/** The documentation in reading order. */
export async function allDocs(): Promise<Doc[]> {
  const docs = await getCollection("docs");
  return docs.sort((a, b) => a.data.order - b.data.order);
}

export function docPath(doc: Doc): string {
  return doc.id === "index" ? "/docs" : `/docs/${doc.id}`;
}

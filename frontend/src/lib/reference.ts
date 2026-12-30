import { getCollection, type CollectionEntry } from "astro:content";

export type Alternative = CollectionEntry<"alternatives">;
export type Integration = CollectionEntry<"integrations">;
export type UseCase = CollectionEntry<"useCases">;

/** Every "alternative to" page, in reading order. */
export async function allAlternatives(): Promise<Alternative[]> {
  return (await getCollection("alternatives")).sort((a, b) => a.data.order - b.data.order);
}

/** Every integration, the one with the most readers first. */
export async function allIntegrations(): Promise<Integration[]> {
  return (await getCollection("integrations")).sort((a, b) => a.data.order - b.data.order);
}

/** Every use case, in reading order. */
export async function allUseCases(): Promise<UseCase[]> {
  return (await getCollection("useCases")).sort((a, b) => a.data.order - b.data.order);
}

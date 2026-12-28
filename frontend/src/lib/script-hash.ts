/**
 * What `Astro.csp.insertScriptHash` needs for an inline script. Astro hashes
 * the scripts that it bundles, and leaves an `is:inline` one to its page.
 */
export async function scriptHash(text: string): Promise<`sha256-${string}`> {
  const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text));
  return `sha256-${btoa(String.fromCharCode(...new Uint8Array(digest)))}`;
}

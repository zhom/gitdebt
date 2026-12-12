/**
 * The signed-in viewer, if any. `/api/me` answers 200 with the account for a
 * live session and 204 for everyone else, so an anonymous page view asks once
 * and logs no error.
 */

export type SessionUser = {
  login?: string;
  name?: string | null;
  avatar_url?: string | null;
};

export async function fetchSessionUser(
  apiBase: string,
  signal?: AbortSignal,
): Promise<SessionUser | null> {
  const response = await fetch(`${apiBase}/api/me`, {
    credentials: "include",
    headers: { accept: "application/json" },
    signal,
  });
  return response.status === 200 ? ((await response.json()) as SessionUser) : null;
}

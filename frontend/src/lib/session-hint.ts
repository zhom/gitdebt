/**
 * Whether this browser has signed in, as far as the site can tell.
 *
 * The session cookie is the API's and is HttpOnly, so the site cannot see it,
 * and asking `/api/me` on every page made every anonymous visit end in a 401.
 * So the site remembers a sign-in itself: the hint is set when a sign-in link
 * is followed and cleared by a 401 or a sign-out. A browser that never signed
 * in never asks.
 */

const SESSION_HINT = "gitdebt:signed-in";

/** True when a sign-in may be live, so asking `/api/me` can succeed. */
export function maybeSignedIn(): boolean {
  try {
    return localStorage.getItem(SESSION_HINT) === "1";
  } catch {
    return false;
  }
}

export function rememberSignIn(on: boolean): void {
  try {
    if (on) localStorage.setItem(SESSION_HINT, "1");
    else localStorage.removeItem(SESSION_HINT);
  } catch {
    // Storage refused: the page simply stays signed out.
  }
}

/** Remember a sign-in the moment any sign-in link is followed. */
export function watchSignInLinks(): void {
  document.addEventListener(
    "click",
    (event) => {
      const link = (event.target as Element | null)?.closest?.("a[href]");
      if (link && /\/auth\/github\/start\b/.test(link.getAttribute("href") ?? "")) {
        rememberSignIn(true);
      }
    },
    true,
  );
}

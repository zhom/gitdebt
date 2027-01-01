/**
 * The icon of a tab that nobody looks at. Its robot gets star eyes when a
 * report that the reader waited for is ready, and is the icon again as soon as
 * they are back.
 */
import { REST, robotView } from "./robot.ts";

/** Place of the glyph on the plate, as in `public/favicon.svg`. */
const GLYPH = "translate(256 256) scale(1.12156) translate(-255.993 -258.044)";

export function cheerFromTab(): void {
  const icon = document.head.querySelector<HTMLLinkElement>('link[rel="icon"][type="image/svg+xml"]');
  if (!icon || !document.hidden) return;
  const served = icon.href;
  const d = robotView({ pose: REST, eyes: "star" }, 0);
  const svg =
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512"><rect width="512" height="512" rx="112" fill="#000"/>` +
    `<path fill="#fff" fill-rule="evenodd" transform="${GLYPH}" d="${d}"/></svg>`;
  icon.href = `data:image/svg+xml,${encodeURIComponent(svg)}`;
  document.addEventListener(
    "visibilitychange",
    () => {
      icon.href = served;
    },
    { once: true },
  );
}

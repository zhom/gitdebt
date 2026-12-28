/**
 * Copy within the click itself.
 *
 * The asynchronous clipboard needs the page to keep its focus, and a click that
 * also opens a tab gives the focus away. `execCommand` is done before the click
 * returns. The asynchronous way stays as the second one.
 */
export function copyNow(text: string): void {
  const area = document.createElement("textarea");
  area.value = text;
  area.setAttribute("readonly", "");
  area.style.cssText = "position:fixed;top:0;opacity:0";
  document.body.append(area);
  area.select();
  let copied = false;
  try {
    copied = document.execCommand("copy");
  } catch {
    copied = false;
  }
  area.remove();
  if (!copied) void navigator.clipboard?.writeText(text).catch(() => {});
}

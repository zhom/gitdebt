/**
 * Asset URLs: a chart's SVG path carried to another format and given the
 * options a reader chose on the page. Pure, so the README snippet and the
 * compare page's GIF link build the same URL for the same choices.
 */

export type EmbedState = {
  type?: "date" | "timeline";
  log?: boolean;
  from?: string;
  to?: string;
  /** Count from zero at `from`; ignored without one. */
  rebase?: boolean;
};

export type AssetFormat = "svg" | "gif" | "png" | "webp";

const DATE_RE = /^\d{4}-\d{2}-\d{2}$/;

/** The same asset in another format: `chart.svg?…` becomes `chart.gif?…`. */
export function withFormat(path: string, format: AssetFormat): string {
  const qi = path.indexOf("?");
  const base = qi === -1 ? path : path.slice(0, qi);
  const query = qi === -1 ? "" : path.slice(qi);
  return base.replace(/\.svg$/, `.${format}`) + query;
}

/**
 * A URL as a `srcset` value. GitHub splits a README's `srcset` at each comma,
 * so `metrics=stars,forks` would reach the reader as `metrics=stars` without
 * the rest of the query. The API decodes `%2C` back to a comma.
 */
export function srcsetUrl(url: string): string {
  return url.replaceAll(",", "%2C");
}

/** Set each `key=value` on the URL's query, replacing any value it had. */
export function appendParams(url: string, params: string[]): string {
  if (params.length === 0) return url;
  const [base, query = ""] = url.split("?", 2);
  const search = new URLSearchParams(query);
  for (const param of params) {
    const [key, value = ""] = param.split("=", 2);
    search.set(key, value);
  }
  const next = search.toString();
  return next ? `${base}?${next}` : base;
}

/** The query parameters for a chart's axis, scale and range. */
export function stateParams(state: EmbedState | undefined): string[] {
  if (!state) return [];
  const params: string[] = [];
  if (state.type) params.push(`type=${state.type}`);
  if (state.log) params.push("log=1");
  if (state.from && DATE_RE.test(state.from)) params.push(`from=${state.from}`);
  if (state.to && DATE_RE.test(state.to)) params.push(`to=${state.to}`);
  if (state.rebase && state.from && DATE_RE.test(state.from)) params.push("rebase=1");
  return params;
}

/** On the comparison GIF, the star race is asked for by name. */
export const RACE_PARAMS = ["motion=race"];

/**
 * The comparison drawn as a star race, as a GIF file to save: the overlay's
 * own repositories, axis, scale and range. The asset is on the API's origin,
 * where a link's `download` attribute is ignored, so `download=1` has the
 * response itself ask to be saved.
 */
export function raceGifUrl(apiBase: string, chartPath: string, state: EmbedState): string {
  return appendParams(`${apiBase}${withFormat(chartPath, "gif")}`, [
    ...stateParams(state),
    ...RACE_PARAMS,
    "download=1",
  ]);
}

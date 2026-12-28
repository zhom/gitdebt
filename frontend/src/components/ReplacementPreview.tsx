import { useEffect, useRef, useState } from "react";

import { CAPTION } from "@/components/style-tokens";

/**
 * The image that replaces a broken one, live.
 *
 * gitdebt draws the cards of somebody new from their repositories, which takes
 * a moment. Until then the API sends a short-lived stand-in, so the preview
 * asks again and the real card arrives without a reload.
 */

/** The API's lifetime for an image that is still being prepared. */
const STAND_IN = /\bmax-age=60\b/;
const AGAIN_MS = 6000;
const TURNS = 25;

export function ReplacementPreview({
  url,
  shows,
  onReady,
}: {
  url: string;
  shows: string;
  /** Called once, with the finished image. */
  onReady: (src: string) => void;
}) {
  const [image, setImage] = useState<{ src: string; ready: boolean } | null>(null);
  const [failed, setFailed] = useState(false);
  const ready = useRef(onReady);
  ready.current = onReady;

  useEffect(() => {
    const stop = new AbortController();
    let timer = 0;
    let shown = "";
    const turn = async (n: number) => {
      try {
        const address = n === 0 ? url : `${url}${url.includes("?") ? "&" : "?"}again=${n}`;
        const response = await fetch(address, { signal: stop.signal });
        if (!response.ok) throw new Error(String(response.status));
        const waiting = STAND_IN.test(response.headers.get("cache-control") ?? "");
        const blob = await response.blob();
        if (stop.signal.aborted) return;
        URL.revokeObjectURL(shown);
        shown = URL.createObjectURL(blob);
        setImage({ src: shown, ready: !waiting });
        if (!waiting) ready.current(shown);
        else if (n < TURNS) timer = window.setTimeout(() => void turn(n + 1), AGAIN_MS);
      } catch {
        if (!stop.signal.aborted) setFailed(true);
      }
    };
    void turn(0);
    return () => {
      stop.abort();
      window.clearTimeout(timer);
      URL.revokeObjectURL(shown);
    };
  }, [url]);

  return (
    <div className="flex min-h-40 min-w-0 flex-col items-start justify-center gap-2">
      {image && <img src={image.src} alt={`Replacement: ${shows}`} className="h-auto max-w-full" />}
      {!image?.ready && (
        <p className={CAPTION}>
          {failed
            ? "The preview did not load. The address is right."
            : image
              ? "gitdebt is reading the repositories. The finished image appears here by itself."
              : `Loading the ${shows}.`}
        </p>
      )}
    </div>
  );
}

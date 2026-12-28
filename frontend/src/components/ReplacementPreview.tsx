import { useEffect, useRef, useState } from "react";

import { CAPTION } from "@/components/style-tokens";

/**
 * The image that replaces a broken one, live.
 *
 * gitdebt draws the cards of somebody new from their repositories, which takes
 * a moment. Until then the API sends a short-lived stand-in, so the preview
 * asks again and the real card arrives without a reload.
 *
 * The request reads the lifetime, and the `<img>` then takes the same address
 * out of the browser's cache.
 */

/** The API's lifetime for an image that is still being prepared. */
const STAND_IN = /\bmax-age=60\b/;
const AGAIN_MS = 6000;
const TURNS = 25;

export function ReplacementPreview({
  url,
  shows,
  onImage,
}: {
  url: string;
  shows: string;
  /** Called with each image that loads, the finished one last. */
  onImage: (src: string) => void;
}) {
  const [image, setImage] = useState<{ src: string; ready: boolean } | null>(null);
  const [failed, setFailed] = useState(false);
  const tell = useRef(onImage);
  tell.current = onImage;

  useEffect(() => {
    const stop = new AbortController();
    let timer = 0;
    const turn = async (n: number) => {
      try {
        const address = n === 0 ? url : `${url}${url.includes("?") ? "&" : "?"}again=${n}`;
        const response = await fetch(address, { signal: stop.signal });
        if (!response.ok) throw new Error(String(response.status));
        const waiting = STAND_IN.test(response.headers.get("cache-control") ?? "");
        await response.arrayBuffer();
        if (stop.signal.aborted) return;
        setImage({ src: address, ready: !waiting });
        tell.current(address);
        if (waiting && n < TURNS) timer = window.setTimeout(() => void turn(n + 1), AGAIN_MS);
      } catch {
        if (!stop.signal.aborted) setFailed(true);
      }
    };
    void turn(0);
    return () => {
      stop.abort();
      window.clearTimeout(timer);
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

import { useRef, useState } from "react";

import { RepoCombobox } from "@/components/RepoCombobox";
import { CAPTION } from "@/components/style-tokens";
import { isFramed } from "@/lib/embed-mode";
import { lookupHref, parseLookup } from "@/lib/repo-lookup";
import { cn } from "@/lib/utils";

/**
 * The home page's main action: name a repository and open its report.
 *
 * It takes what people actually paste: `owner/repo`, a GitHub URL, a clone
 * URL. Several, separated by commas or spaces, open the comparison of all of
 * them. The field suggests from the build catalog as you type, and Enter
 * opens the report.
 */

const EXAMPLES = ["facebook/react", "vercel/next.js", "donutbrowser/donutbrowser"];

const HINT = "Separate several with commas to compare them.";

export function LandingRepoLookup() {
  const [input, setInput] = useState("");
  const [error, setError] = useState<string | null>(null);
  const inputRef = useRef<HTMLInputElement>(null);

  function open(value: string) {
    const lookup = parseLookup(value);
    if (lookup.kind === "empty" || lookup.kind === "invalid") {
      setError(
        lookup.kind === "invalid"
          ? `"${lookup.entry}" is not a repository. Enter it as owner/repo or paste its GitHub URL.`
          : "Enter a repository as owner/repo or paste its GitHub URL.",
      );
      inputRef.current?.focus();
      return;
    }
    const href = lookupHref(lookup);
    // Inside X's frame the report would be refused framing; it opens in a tab.
    if (isFramed(window)) window.open(href, "_blank", "noopener");
    else window.location.assign(href);
  }

  return (
    <div className="w-full">
      <RepoCombobox
        value={input}
        onChange={(value) => {
          setInput(value);
          setError(null);
        }}
        onSubmit={open}
        label="GitHub repository, as owner/repo. Separate several with commas to compare them."
        submitLabel="Open the report"
        size="lg"
        invalid={error !== null}
        describedBy="landing-repo-note"
        inputRef={inputRef}
      />

      {/* One line, held whether it carries the hint or an error, so a
          rejected entry corrects the field instead of shoving the page down. */}
      <p
        id="landing-repo-note"
        aria-live="polite"
        className={cn("mt-2 min-h-[1.125rem] text-[0.75rem] leading-[1.5]", error ? "text-signal" : "text-ink-3")}
      >
        {error ?? HINT}
      </p>

      <div className="mt-1 flex flex-wrap items-center gap-x-5">
        <span className={CAPTION}>Try</span>
        {EXAMPLES.map((example) => (
          <a
            key={example}
            href={`/${example}`}
            className="inline-flex min-h-11 items-center font-mono text-[0.8125rem] text-ink-2 outline-none transition-colors duration-[--duration-ui] hover:text-signal focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-signal"
          >
            {example}
          </a>
        ))}
      </div>
    </div>
  );
}

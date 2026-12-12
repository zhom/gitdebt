import { useId, useState } from "react";

import { RepoCombobox } from "@/components/RepoCombobox";
import { FIELD } from "@/components/style-tokens";
import { compareHref, parseLookup } from "@/lib/repo-lookup";

/**
 * Compare from the chart: name another repository and open the comparison of
 * both. Several names, separated by commas or spaces, all join it.
 */
export function CompareField({ repo }: { repo: string }) {
  const id = useId();
  const [value, setValue] = useState("");
  const [error, setError] = useState<string | null>(null);

  function submit(next: string) {
    const lookup = parseLookup(next);
    if (lookup.kind === "empty") return;
    if (lookup.kind === "invalid") {
      setError(`"${lookup.entry}" is not a repository. Enter it as owner/repo.`);
      return;
    }
    const others = lookup.kind === "repo" ? [lookup.slug] : lookup.slugs;
    const slugs = [repo, ...others.filter((slug) => slug !== repo)];
    if (slugs.length < 2) {
      setError("Name a different repository to compare with.");
      return;
    }
    setError(null);
    window.location.assign(compareHref(slugs));
  }

  return (
    <div className="flex flex-wrap items-center gap-x-4 gap-y-1">
      <span className={FIELD}>Compare with</span>
      <div className="min-w-0 flex-1 basis-64 sm:max-w-md">
        <RepoCombobox
          value={value}
          onChange={(next) => {
            setValue(next);
            setError(null);
          }}
          onSubmit={submit}
          label={`Compare ${repo} with another repository, as owner/repo`}
          submitLabel={`Compare ${repo} with this repository`}
          invalid={error !== null}
          describedBy={error ? `${id}-error` : undefined}
        />
      </div>
      {error && (
        <p id={`${id}-error`} role="alert" className="basis-full text-[0.75rem] leading-[1.5] text-signal">
          {error}
        </p>
      )}
    </div>
  );
}

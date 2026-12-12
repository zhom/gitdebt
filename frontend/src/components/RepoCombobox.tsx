import { useId, useMemo, useState, type KeyboardEvent, type Ref } from "react";

import { POPOVER } from "@/components/ui/controls";
import { Terminator } from "@/components/ui/marks";
import { lookupEntries, suggestRepos } from "@/lib/repo-lookup";
import { parseRepoSlug } from "@/lib/repo-slug";
import { cn } from "@/lib/utils";

/**
 * The repository field: a field on a drawing, with suggestions.
 *
 * The rule under the entry is a dimension line that spans it, and the
 * terminator at its right end is the submit control. The visible `github.com/`
 * is the fixed part of the value, not a label; the accessible name rides on
 * the input.
 *
 * Suggestions come from the build catalog, fetched once as `/repos.json` the
 * first time the field is focused, and ranked in the browser. A field that
 * takes several repositories suggests for the one being typed.
 */

let catalog: Promise<string[]> | null = null;

function loadCatalog(): Promise<string[]> {
  catalog ??= fetch("/repos.json", { headers: { accept: "application/json" } })
    .then((response) => (response.ok ? response.json() : null))
    .then((body: { repos?: unknown } | null) =>
      Array.isArray(body?.repos)
        ? body.repos.filter((slug): slug is string => typeof slug === "string")
        : [],
    )
    .catch(() => {
      catalog = null;
      return [];
    });
  return catalog;
}

type Props = {
  value: string;
  onChange: (value: string) => void;
  /** Called with the field's value, the chosen suggestion already in it. */
  onSubmit: (value: string) => void;
  /** The accessible name. */
  label: string;
  submitLabel: string;
  placeholder?: string;
  size?: "md" | "lg";
  invalid?: boolean;
  describedBy?: string;
  inputRef?: Ref<HTMLInputElement>;
};

/** The entry being typed, or "" right after a separator. */
function typing(value: string): string {
  return /[\s,]$/.test(value) ? "" : (lookupEntries(value).at(-1) ?? "");
}

/** The value with the entry being typed replaced by `slug`. */
function withChoice(value: string, slug: string): string {
  const entry = typing(value);
  return entry ? `${value.slice(0, value.length - entry.length)}${slug}` : `${value}${slug}`;
}

export function RepoCombobox({
  value,
  onChange,
  onSubmit,
  label,
  submitLabel,
  placeholder = "owner/repo",
  size = "md",
  invalid = false,
  describedBy,
  inputRef,
}: Props) {
  const id = useId();
  const listId = `${id}-suggestions`;
  const [slugs, setSlugs] = useState<string[]>([]);
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(-1);

  const entry = typing(value);
  const suggestions = useMemo(
    () => (open ? suggestRepos(slugs, entry).filter((slug) => slug !== entry.toLowerCase()) : []),
    [entry, open, slugs],
  );
  const expanded = suggestions.length > 0;

  function submit(choice?: string) {
    // A name that is not yet a repository takes the best suggestion, so
    // "react" and Enter opens facebook/react rather than an error.
    const fallback = !parseRepoSlug(entry) ? suggestions[0] : undefined;
    const pick = choice ?? fallback;
    const next = pick ? withChoice(value, pick) : value;
    if (pick) onChange(next);
    setOpen(false);
    setActive(-1);
    onSubmit(next);
  }

  function onKeyDown(event: KeyboardEvent<HTMLInputElement>) {
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      if (!expanded) return;
      event.preventDefault();
      const step = event.key === "ArrowDown" ? 1 : -1;
      const count = suggestions.length;
      // -1 is the field itself: the list wraps through it.
      setActive((current) => {
        const next = current + step;
        return next < -1 ? count - 1 : next >= count ? -1 : next;
      });
      return;
    }
    if (event.key === "Escape" && expanded) {
      event.preventDefault();
      setOpen(false);
      setActive(-1);
    }
  }

  const large = size === "lg";

  return (
    <div className="relative w-full">
      <form
        noValidate
        onSubmit={(event) => {
          event.preventDefault();
          submit(active >= 0 ? suggestions[active] : undefined);
        }}
      >
        <div className="flex items-center border-b border-rule-strong transition-colors duration-[--duration-ui] focus-within:border-signal">
          <label
            htmlFor={`${id}-input`}
            className={cn(
              "shrink-0 cursor-text font-mono text-ink-3 select-none",
              large ? "py-3 text-[1rem]" : "py-2.5 text-[0.8125rem]",
            )}
          >
            github.com/
          </label>
          <input
            ref={inputRef}
            id={`${id}-input`}
            name="repo"
            value={value}
            onChange={(event) => {
              onChange(event.target.value);
              setOpen(true);
              setActive(-1);
            }}
            onFocus={() => {
              void loadCatalog().then(setSlugs);
              setOpen(true);
            }}
            onBlur={() => setOpen(false)}
            onKeyDown={onKeyDown}
            placeholder={placeholder}
            autoCapitalize="off"
            autoCorrect="off"
            autoComplete="off"
            spellCheck={false}
            enterKeyHint="go"
            role="combobox"
            aria-label={label}
            aria-autocomplete="list"
            aria-expanded={expanded}
            aria-controls={listId}
            aria-activedescendant={active >= 0 ? `${listId}-${active}` : undefined}
            aria-invalid={invalid || undefined}
            aria-describedby={describedBy}
            className={cn(
              "min-w-0 flex-1 bg-transparent font-mono text-ink outline-none placeholder:text-ink-3",
              large ? "py-3 text-[1rem]" : "py-2.5 text-[0.8125rem]",
            )}
          />
          <button
            type="submit"
            aria-label={submitLabel}
            title={submitLabel}
            className="grid size-11 shrink-0 place-items-center text-ink-2 outline-none transition-colors duration-[--duration-ui] hover:text-signal focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-signal"
          >
            <Terminator size={large ? 20 : 18} />
          </button>
        </div>
      </form>

      <ul
        id={listId}
        role="listbox"
        aria-label="Suggested repositories"
        hidden={!expanded}
        className={cn(POPOVER, "absolute inset-x-0 top-full z-40 mt-1 py-1")}
      >
        {suggestions.map((slug, index) => (
          <li
            key={slug}
            id={`${listId}-${index}`}
            role="option"
            aria-selected={index === active}
            // Choosing with the pointer must not blur the field first.
            onMouseDown={(event) => event.preventDefault()}
            onClick={() => submit(slug)}
            onPointerEnter={() => setActive(index)}
            className={cn(
              "flex min-h-11 cursor-pointer items-center px-3 font-mono text-[0.8125rem] text-ink-2",
              index === active && "bg-table text-ink",
            )}
          >
            {slug}
          </li>
        ))}
      </ul>
    </div>
  );
}

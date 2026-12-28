import { useEffect, useMemo, useRef, useState, type FormEvent } from "react";

import { ButtonLink } from "@/components/ButtonLink";
import { CodeBlock } from "@/components/CodeBlock";
import { CopyButton } from "@/components/CopyButton";
import { ReadmeSheet, type FrameState } from "@/components/ReadmeSheet";
import { ReplacementPreview } from "@/components/ReplacementPreview";
import {
  BODY,
  CAPTION,
  DATUM,
  FIELD,
  HEADING,
  MEASURE,
  PROSE_LINK,
} from "@/components/style-tokens";
import { Button } from "@/components/ui/button";
import { CONTROL } from "@/components/ui/controls";
import { copyNow } from "@/lib/copy-now";
import {
  CheckError,
  pictures,
  pictureStatus,
  runCheck,
  type CheckedImage,
  type ImageStatus,
  type Picture,
  type Report,
  type Shape,
} from "@/lib/readme-check";
import {
  agentLine,
  patchCommand,
  readmeTarget,
  type ReadmeTarget,
} from "@/lib/readme-target";
import { cn } from "@/lib/utils";

/**
 * The README checker: one field, the README drawn as its images answer, then
 * the fixed file ready to take away.
 *
 * `/fix?repo=ada` runs on its own, so a link can hand somebody their result.
 */

type Run = {
  target: ReadmeTarget;
  shape: Shape | null;
  answers: ReadonlyMap<string, ImageStatus>;
  report: Report | null;
};

type State =
  | { kind: "idle" }
  | { kind: "invalid" }
  | { kind: "failed"; target: ReadmeTarget; missing: boolean }
  | { kind: "run"; run: Run };

const nameOf = (target: ReadmeTarget) =>
  target.profile ? target.owner : `${target.owner}/${target.repo}`;

const entryId = (picture: number) => `picture-${picture + 1}`;
const NONE: ReadonlyMap<number, string> = new Map();

export function ReadmeFixer({ apiBase }: { apiBase: string }) {
  const [value, setValue] = useState("");
  const [state, setState] = useState<State>({ kind: "idle" });
  const running = useRef<AbortController | null>(null);

  async function check(target: ReadmeTarget) {
    running.current?.abort();
    const stop = new AbortController();
    running.current = stop;
    const change = (update: (run: Run) => Run) => {
      if (stop.signal.aborted) return;
      setState((now) => (now.kind === "run" ? { kind: "run", run: update(now.run) } : now));
    };
    setState({ kind: "run", run: { target, shape: null, answers: new Map(), report: null } });
    let warmed = false;
    try {
      const report = await runCheck(
        apiBase,
        target,
        {
          shape: (shape) => change((run) => ({ ...run, shape })),
          answers: (answers) => {
            change((run) => {
              const all = new Map(run.answers);
              for (const answer of answers) all.set(answer.url, answer.status);
              return { ...run, answers: all };
            });
            // A replacement is drawn from the person's repositories, so that
            // read starts with the first broken image.
            if (!warmed && answers.some((answer) => answer.status === "broken")) {
              warmed = true;
              void fetch(`${apiBase}/api/users/${target.owner}/analyze`).catch(() => {});
            }
          },
        },
        stop.signal,
      );
      change((run) => ({ ...run, report }));
    } catch (error) {
      if (stop.signal.aborted) return;
      setState({
        kind: "failed",
        target,
        missing: error instanceof CheckError && error.missing,
      });
    }
  }

  useEffect(() => {
    const query = new URLSearchParams(window.location.search);
    const target = readmeTarget(query.get("repo") ?? query.get("user") ?? "");
    if (target) {
      setValue(nameOf(target));
      void check(target);
    }
    return () => running.current?.abort();
    // The address is read once, when the page opens.
  }, []);

  function submit(event: FormEvent) {
    event.preventDefault();
    const target = readmeTarget(value);
    if (!target) {
      setState({ kind: "invalid" });
      return;
    }
    window.history.replaceState(null, "", `/fix?repo=${nameOf(target)}`);
    void check(target);
  }

  return (
    <div>
      <form onSubmit={submit} className="flex max-w-2xl flex-col gap-3 sm:flex-row">
        <label className="min-w-0 flex-1">
          <span className="sr-only">GitHub login, or repository as owner/repo</span>
          <input
            value={value}
            onChange={(event) => setValue(event.target.value)}
            placeholder="your-login or owner/repo"
            autoCapitalize="none"
            autoCorrect="off"
            autoComplete="off"
            enterKeyHint="go"
            spellCheck={false}
            aria-invalid={state.kind === "invalid"}
            aria-describedby="fix-note"
            className={cn(CONTROL, "min-h-12 w-full bg-paper px-4 font-mono text-base outline-none")}
          />
        </label>
        <Button
          type="submit"
          // One red action at a time: with a result here, that is the copy.
          variant={state.kind === "run" ? "quiet" : "primary"}
          size="lg"
        >
          Check the README
        </Button>
      </form>
      {state.kind !== "run" && (
        <p id="fix-note" role="status" className={cn(CAPTION, "mt-3")}>
          {state.kind === "idle" && "Public READMEs only. You need no account."}
          {state.kind === "invalid" && "Enter a GitHub login, or a repository as owner/repo."}
          {state.kind === "failed" &&
            (state.missing
              ? state.target.profile
                ? `${state.target.owner} has no profile README. Enter one of the repositories, as ${state.target.owner}/name.`
                : `${nameOf(state.target)} has no public README.`
              : "The check did not finish.")}
          {state.kind === "failed" && !state.missing && (
            <>
              {" "}
              <button
                type="button"
                onClick={() => void check(state.target)}
                className={cn(PROSE_LINK, "text-ink")}
              >
                Try again
              </button>
            </>
          )}
        </p>
      )}
      {state.kind === "run" && (
        <Check apiBase={apiBase} run={state.run} again={() => void check(state.run.target)} />
      )}
    </div>
  );
}

/** What the result says about one picture. */
type Entry = { index: number; picture: Picture<CheckedImage>; state: FrameState };

function Check({ apiBase, run, again }: { apiBase: string; run: Run; again: () => void }) {
  const { shape, answers, report, target } = run;
  const [loaded, setLoaded] = useState({ report, images: NONE });
  const replacements = loaded.report === report ? loaded.images : NONE;
  const drawn = useMemo(() => {
    if (!shape) return null;
    const all = pictures(shape.images);
    return { all, outline: shape.outline, pictures: all.map((one) => one.image) };
  }, [shape]);
  const entries = useMemo<Entry[]>(
    () =>
      report
        ? pictures(report.images).map((picture, index) => {
            const state = pictureStatus(picture, (version) => version.status);
            const swapped = picture.versions.some((version) => version.replacement);
            return { index, picture, state: state === "broken" && swapped ? "replaced" : state };
          })
        : [],
    [report],
  );
  const states: FrameState[] = report
    ? entries.map((entry) => entry.state)
    : (drawn?.all.map((picture) => pictureStatus(picture, (one) => answers.get(one.url))) ?? []);
  const answered = states.filter((state) => state !== "asked").length;
  const crossed = entries.filter(({ state }) => state === "broken" || state === "replaced");
  const replaced = entries.filter(({ state }) => state === "replaced").length;
  const slug = `${target.owner}/${target.repo}`;

  return (
    <section className="mt-10" aria-label={`The README of ${slug}`}>
      <div className="grid grid-cols-[7.5rem_minmax(0,1fr)] gap-x-5 gap-y-8 lg:grid-cols-[20rem_minmax(0,1fr)] lg:grid-rows-[auto_1fr] lg:gap-x-14">
        <ReadmeSheet
          shape={drawn}
          states={states}
          answered={answered}
          replacements={replacements}
          entryId={entryId}
          className="lg:row-span-2"
        />
        <div className="min-w-0">
          <p className={cn(DATUM, "break-words text-ink-3")}>
            {shape ? `${slug}/${shape.path}` : slug}
          </p>
          <div role="status">
            <h2 className={cn(HEADING, "mt-3 lg:text-[1.75rem]")}>
              {report
                ? verdict(entries.length, crossed.length, states.includes("unknown"))
                : shape
                  ? `Checking ${states.length} ${states.length === 1 ? "image" : "images"}`
                  : "Reading the README"}
            </h2>
          </div>
          <p className={cn(BODY, MEASURE, "mt-2 min-h-[3.3em]")}>
            {report ? advice(crossed.length, replaced) : waitingFor(drawn?.all ?? [], states)}
          </p>
          {report && (
            <Button variant="link" size="sm" onClick={again} className="mt-1">
              Check again
            </Button>
          )}
        </div>
        {report && (
          <div className="col-span-2 min-w-0 lg:col-span-1 lg:col-start-2">
            {replaced > 0 && <TakeAway apiBase={apiBase} target={target} report={report} />}
            <Unclear entries={entries} />
            <More target={target} />
          </div>
        )}
      </div>

      {crossed.length > 0 && (
        <ul role="list" className="mt-12 grid gap-px border border-rule-strong bg-rule">
          {crossed.map((entry) => (
            <BrokenPicture
              key={entry.index}
              entry={entry}
              onImage={(src) =>
                setLoaded((now) => ({
                  report,
                  images: new Map(now.report === report ? now.images : NONE).set(entry.index, src),
                }))
              }
            />
          ))}
        </ul>
      )}
    </section>
  );
}

function verdict(total: number, broken: number, unclear: boolean): string {
  if (total === 0) return "No images in this README";
  if (broken === 0) {
    if (unclear) return "No broken images";
    return total === 1 ? "The image loads" : `All ${total} images load`;
  }
  if (total === 1) return "The image is broken";
  return `${broken} of ${total} images ${broken === 1 ? "is" : "are"} broken`;
}

function advice(broken: number, replaced: number): string {
  if (broken === 0) return "There is nothing to fix.";
  const left = broken - replaced;
  if (left === 0) {
    return broken === 1
      ? "gitdebt has a replacement for it."
      : "gitdebt has a replacement for each one.";
  }
  if (replaced === 0) {
    return `gitdebt has no replacement for ${broken === 1 ? "it" : "them"}. Remove ${
      broken === 1 ? "it, or give it a new address" : "them, or give them new addresses"
    }.`;
  }
  return `gitdebt has a replacement for ${replaced}. The other ${
    left === 1 ? "one needs a new address, or can go" : `${left} need new addresses, or can go`
  }.`;
}

/** Which host the reader waits for, so that a slow one has a name. */
function waitingFor(all: Picture<Shape["images"][number]>[], states: FrameState[]): string {
  const hosts = new Set<string>();
  all.forEach((picture, index) => {
    if (states[index] === "asked") hosts.add(new URL(picture.image.url).host);
  });
  const [first] = hosts;
  if (!first) return "";
  return `Waiting for ${first}${hosts.size > 1 ? ` and ${hosts.size - 1} more` : ""}.`;
}

function TakeAway({
  apiBase,
  target,
  report,
}: {
  apiBase: string;
  target: ReadmeTarget;
  report: Report;
}) {
  const [copied, setCopied] = useState(false);
  return (
    <div>
      <div className="flex flex-wrap items-center gap-x-6 gap-y-3">
        <ButtonLink
          href={report.edit_url}
          target="_blank"
          rel="noopener noreferrer"
          variant="primary"
          size="lg"
          onClick={() => {
            copyNow(report.fixed);
            setCopied(true);
          }}
        >
          Copy the fix and open GitHub
        </ButtonLink>
        <CopyButton
          value={report.fixed}
          ariaLabel="Copy the fixed README"
          idleLabel="Only copy it"
          variant="link"
        />
      </div>
      <p className={cn(BODY, MEASURE, "mt-3")}>
        {copied
          ? "The fixed file is on your clipboard. In GitHub's editor, select everything, paste and commit. Then check again here."
          : "GitHub opens on the file. Select everything, paste and commit. Only the broken addresses are different."}
      </p>
      <h3 className={cn(FIELD, "mt-9")}>Or give it to your coding agent</h3>
      <CodeBlock
        className="mt-3"
        code={agentLine(apiBase, target)}
        label="One line is enough"
        copyAriaLabel="Copy the line for a coding agent"
        wrap
      />
      <h3 className={cn(FIELD, "mt-7")}>Or run it in a checkout</h3>
      <CodeBlock
        className="mt-3"
        code={patchCommand(apiBase, target)}
        language="bash"
        label="git"
        copyAriaLabel="Copy the command"
      />
    </div>
  );
}

function Unclear({ entries }: { entries: Entry[] }) {
  const unclear = entries.filter((entry) => entry.state === "unknown");
  if (unclear.length === 0) return null;
  const one = unclear.length === 1;
  const lines = [...new Set(unclear.map((entry) => entry.picture.image.line))];
  return (
    <p className={cn(CAPTION, MEASURE, "mt-6 first:mt-0")}>
      {one ? "One image" : `${unclear.length} images`} gave no clear answer, so{" "}
      {one ? "it stays as it is" : "they stay as they are"}: line {lines.join(", ")}.
    </p>
  );
}

function More({ target }: { target: ReadmeTarget }) {
  const slug = `${target.owner}/${target.repo}`.toLowerCase();
  return (
    <p className={cn(BODY, MEASURE, "mt-6 first:mt-0")}>
      {target.profile
        ? "More images for this README: the projects you helped build, the people you build with, and your stars over time, on "
        : "More images for this README: star history, contributors you can click, and the commit skyline, on "}
      <a
        href={target.profile ? `/${target.owner.toLowerCase()}#readme-assets` : `/${slug}`}
        className={cn(PROSE_LINK, "text-ink")}
      >
        {target.profile ? "your page" : `the report of ${slug}`}
      </a>
      .
    </p>
  );
}

function BrokenPicture({ entry, onImage }: { entry: Entry; onImage: (src: string) => void }) {
  const { image, versions } = entry.picture;
  const swap = image.replacement ?? versions.find((one) => one.replacement)?.replacement;
  const reason = versions.find((one) => one.status === "broken")?.reason ?? "broken";
  return (
    <li id={entryId(entry.index)} className="grid scroll-mt-24 gap-5 bg-paper p-5 target:bg-table lg:grid-cols-2">
      <div className="min-w-0">
        <p className={FIELD}>
          Line {image.line} · {reason}
        </p>
        <p className={cn(DATUM, "mt-2 break-all text-ink-3 line-through")}>{image.url}</p>
        {swap ? (
          <p className={cn(DATUM, "mt-2 break-all text-ink")}>{swap.url}</p>
        ) : (
          <p className={cn(CAPTION, "mt-2")}>
            gitdebt has no image for this one. Remove it or give it a new address.
          </p>
        )}
        {versions.length > 1 && (
          <p className={cn(CAPTION, "mt-2")}>
            The picture has {versions.length} versions, for light and dark.
          </p>
        )}
      </div>
      {swap && <ReplacementPreview url={swap.url} shows={swap.shows} onImage={onImage} />}
    </li>
  );
}

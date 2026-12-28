import { useEffect, useRef, useState, type FormEvent } from "react";

import { CodeBlock } from "@/components/CodeBlock";
import { CopyButton } from "@/components/CopyButton";
import { ButtonLink } from "@/components/ButtonLink";
import {
  BODY,
  CAPTION,
  DATUM,
  FIELD,
  HEADING,
  MEASURE,
} from "@/components/style-tokens";
import { Button } from "@/components/ui/button";
import { CONTROL } from "@/components/ui/controls";
import {
  agentLine,
  patchCommand,
  readmeTarget,
  type ReadmeTarget,
} from "@/lib/readme-target";
import { cn } from "@/lib/utils";

/**
 * The README checker: one field, then the broken images beside what replaces
 * them, and the fixed file ready to take away.
 *
 * `/fix?repo=ada` runs on its own, so a link can hand somebody their result.
 */

type CheckedImage = {
  line: number;
  url: string;
  status: "ok" | "broken" | "unknown";
  reason?: string;
  replacement?: { url: string; shows: string };
};

type Report = {
  owner: string;
  repo: string;
  path: string;
  edit_url: string;
  images: CheckedImage[];
  broken: number;
  replaced: number;
  fixed: string;
};

type State =
  | { kind: "idle" }
  | { kind: "invalid" }
  | { kind: "checking"; target: ReadmeTarget }
  | { kind: "failed"; target: ReadmeTarget; missing: boolean }
  | { kind: "done"; target: ReadmeTarget; report: Report };

const count = (n: number, unit: string) => `${n} ${unit}${n === 1 ? "" : "s"}`;

function verdict(report: Report): string {
  if (report.images.length === 0) return "This README has no images.";
  if (report.broken === 0) {
    return `${report.images.length === 1 ? "The one image loads" : `None of the ${report.images.length} images is broken`}.`;
  }
  const left = report.broken - report.replaced;
  return (
    `${count(report.broken, "broken image")} of ${report.images.length}. ` +
    (left === 0
      ? report.broken === 1
        ? "It has a replacement."
        : "Each one has a replacement."
      : `${report.replaced} ${report.replaced === 1 ? "has" : "have"} a replacement. ` +
        (left === 1
          ? "The other one needs a new address, or can go."
          : `The other ${left} need a new address, or can go.`))
  );
}

export function ReadmeFixer({ apiBase }: { apiBase: string }) {
  const [value, setValue] = useState("");
  const [state, setState] = useState<State>({ kind: "idle" });
  const run = useRef(0);

  async function check(target: ReadmeTarget) {
    const turn = ++run.current;
    setState({ kind: "checking", target });
    // The cards of somebody new are drawn from their repositories, so the read
    // starts now and the previews below fill in.
    void fetch(`${apiBase}/api/users/${target.owner}/analyze`).catch(() => {});
    try {
      const response = await fetch(
        `${apiBase}/api/readme/${target.owner}/${target.repo}/check.json`,
        { headers: { accept: "application/json" } },
      );
      if (turn !== run.current) return;
      if (!response.ok) {
        setState({ kind: "failed", target, missing: response.status === 404 });
        return;
      }
      const report = (await response.json()) as Report;
      if (turn === run.current) setState({ kind: "done", target, report });
    } catch {
      if (turn === run.current) setState({ kind: "failed", target, missing: false });
    }
  }

  useEffect(() => {
    const query = new URLSearchParams(window.location.search);
    const wanted = query.get("repo") ?? query.get("user") ?? "";
    const target = readmeTarget(wanted);
    if (!target) return;
    setValue(target.profile ? target.owner : `${target.owner}/${target.repo}`);
    void check(target);
    // The address is read once, when the page opens.
  }, []);

  function submit(event: FormEvent) {
    event.preventDefault();
    const target = readmeTarget(value);
    if (!target) {
      setState({ kind: "invalid" });
      return;
    }
    const name = target.profile ? target.owner : `${target.owner}/${target.repo}`;
    window.history.replaceState(null, "", `/fix?repo=${name}`);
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
            spellCheck={false}
            aria-invalid={state.kind === "invalid"}
            aria-describedby="fix-note"
            className={cn(CONTROL, "min-h-12 w-full bg-paper px-4 font-mono text-base outline-none")}
          />
        </label>
        <Button type="submit" variant="primary" size="lg" disabled={state.kind === "checking"}>
          {state.kind === "checking" ? "Checking" : "Check the README"}
        </Button>
      </form>
      <p id="fix-note" aria-live="polite" className={cn(CAPTION, "mt-3")}>
        {state.kind === "invalid"
          ? "Enter a GitHub login, or a repository as owner/repo."
          : state.kind === "checking"
            ? `Asking for each image in the README of ${state.target.owner}/${state.target.repo}.`
            : state.kind === "failed"
              ? state.missing
                ? `${state.target.owner}/${state.target.repo} has no public README.`
                : "The check did not finish. Try again in a minute."
              : "Public READMEs only. You need no account."}
      </p>

      {state.kind === "done" && (
        <Result apiBase={apiBase} target={state.target} report={state.report} />
      )}
    </div>
  );
}

function Result({
  apiBase,
  target,
  report,
}: {
  apiBase: string;
  target: ReadmeTarget;
  report: Report;
}) {
  const broken = report.images.filter((image) => image.status === "broken");
  const unknown = report.images.filter((image) => image.status === "unknown");
  const slug = `${report.owner}/${report.repo}`;
  return (
    <section className="mt-12" aria-labelledby="fix-result">
      <h2 id="fix-result" className={HEADING}>
        {report.path} of {slug}
      </h2>
      <p className={cn(BODY, MEASURE, "mt-3")}>{verdict(report)}</p>

      {report.replaced > 0 && (
        <div className="mt-6 grid gap-8 lg:grid-cols-2">
          <div>
            <h3 className={FIELD}>Paste it</h3>
            <p className={cn(BODY, "mt-2")}>
              Copy the fixed file, open the editor on GitHub, select everything
              and paste. Only the broken addresses are different.
            </p>
            <div className="mt-4 flex flex-wrap items-center gap-4">
              <CopyButton
                value={report.fixed}
                ariaLabel="Copy the fixed README"
                idleLabel="Copy fixed README"
              />
              <ButtonLink
                href={report.edit_url}
                target="_blank"
                rel="noopener noreferrer"
                variant="link"
                leader
              >
                Open the editor
              </ButtonLink>
            </div>
          </div>
          <div>
            <h3 className={FIELD}>Or let your coding agent do it</h3>
            <p className={cn(BODY, "mt-2")}>
              This line is all it needs. It can also add more images from there.
            </p>
            <CodeBlock
              className="mt-4"
              code={agentLine(apiBase, target)}
              label="For your agent"
              copyAriaLabel="Copy the line for a coding agent"
            />
          </div>
        </div>
      )}

      {report.replaced > 0 && (
        <div className="mt-8">
          <CodeBlock code={patchCommand(apiBase, target)} language="bash" label="In a checkout" />
        </div>
      )}

      {broken.length > 0 && (
        <ul role="list" className="mt-10 grid gap-px border border-rule-strong bg-rule">
          {broken.map((image, index) => (
            <li key={`${image.line}-${index}`} className="grid gap-5 bg-paper p-5 lg:grid-cols-2">
              <div className="min-w-0">
                <p className={FIELD}>
                  Line {image.line}: {image.reason ?? "broken"}
                </p>
                <p className={cn(DATUM, "mt-2 break-all text-ink-3 line-through")}>{image.url}</p>
                {image.replacement ? (
                  <p className={cn(DATUM, "mt-2 break-all text-ink")}>{image.replacement.url}</p>
                ) : (
                  <p className={cn(CAPTION, "mt-2")}>
                    gitdebt has no image for this one. Remove it or give it a new address.
                  </p>
                )}
              </div>
              {image.replacement && (
                <img
                  src={image.replacement.url}
                  alt={`Replacement: ${image.replacement.shows}`}
                  loading="lazy"
                  decoding="async"
                  className="h-auto max-w-full self-center"
                />
              )}
            </li>
          ))}
        </ul>
      )}

      {unknown.length > 0 && (
        <p className={cn(CAPTION, MEASURE, "mt-4")}>
          {count(unknown.length, "more image")} gave no clear answer, so{" "}
          {unknown.length === 1 ? "it stays" : "they stay"} as{" "}
          {unknown.length === 1 ? "it is" : "they are"}: line{" "}
          {[...new Set(unknown.map((image) => image.line))].join(", ")}.
        </p>
      )}

      <p className={cn(BODY, MEASURE, "mt-10")}>
        {target.profile ? (
          <>
            More for this README: the projects you helped build, the people you
            build with, and your stars over time, on{" "}
            <a href={`/${report.owner.toLowerCase()}#readme-assets`} className="text-ink underline underline-offset-4">
              your page
            </a>
            .
          </>
        ) : (
          <>
            More for this README: star history, contributors you can click, and
            the commit skyline, on{" "}
            <a href={`/${slug.toLowerCase()}`} className="text-ink underline underline-offset-4">
              the report of {slug}
            </a>
            .
          </>
        )}
      </p>
    </section>
  );
}

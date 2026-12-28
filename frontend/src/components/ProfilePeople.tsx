import { useEffect, useState } from "react";

import { LivePicture } from "@/components/BadgeStudio";
import { BODY, CAPTION, HEADING, MEASURE } from "@/components/style-tokens";
import { cn } from "@/lib/utils";

/**
 * What a person built with others: their projects outside their own account,
 * and the people in the same projects. Each tile is the README tile, so what
 * is on the page is what the snippet below publishes.
 */

type People = {
  ready: boolean;
  helped: { repo: string; commits: number }[];
  crew: { login: string; shared_projects: number }[];
};

type Tile = { key: string; href: string; title: string; external: boolean };

function Tiles({
  id,
  heading,
  note,
  route,
  apiBase,
  tiles,
}: {
  id: string;
  heading: string;
  note: string;
  route: string;
  apiBase: string;
  tiles: Tile[];
}) {
  return (
    <section className="mt-16 scroll-mt-24" id={id} aria-labelledby={`${id}-title`}>
      <h2 id={`${id}-title`} className={HEADING}>
        {heading}
      </h2>
      <p className={cn(BODY, MEASURE, "mt-3")}>{note}</p>
      <ul role="list" className="mt-6 grid grid-cols-2 gap-4 sm:grid-cols-4 lg:grid-cols-6">
        {tiles.map((tile, rank) => (
          <li key={tile.key}>
            <a
              href={tile.href}
              title={tile.title}
              className="block outline-none focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-signal"
              {...(tile.external ? { target: "_blank", rel: "noopener noreferrer" } : {})}
            >
              <LivePicture
                apiBase={apiBase}
                path={`${route}/${rank}/tile.svg`}
                alt={tile.title}
                width={132}
              />
            </a>
          </li>
        ))}
      </ul>
    </section>
  );
}

export function ProfilePeople({ apiBase, login }: { apiBase: string; login: string }) {
  const [people, setPeople] = useState<People | null>(null);

  useEffect(() => {
    const stop = new AbortController();
    fetch(`${apiBase}/api/users/${login}/people.json`, {
      headers: { accept: "application/json" },
      signal: stop.signal,
    })
      .then((response) => (response.ok ? (response.json() as Promise<People>) : null))
      .then((body) => body && setPeople(body))
      .catch(() => {
        // The rest of the page does not depend on these lists.
      });
    return () => stop.abort();
  }, [apiBase, login]);

  if (!people) return null;
  const base = `/api/users/${login}`;
  return (
    <>
      {people.helped.length > 0 && (
        <Tiles
          id="helped"
          heading="Projects helped build"
          note={`Other people's projects with commits by ${login}. Each one opens its report.`}
          route={`${base}/helped`}
          apiBase={apiBase}
          tiles={people.helped.map((project) => ({
            key: project.repo,
            href: `/${project.repo}`,
            title: `${project.repo}: ${project.commits.toLocaleString("en-US")} commit${project.commits === 1 ? "" : "s"}`,
            external: false,
          }))}
        />
      )}
      {people.crew.length > 0 && (
        <Tiles
          id="crew"
          heading="Builds with"
          note={`People with commits in the same projects as ${login}. Each one opens their own page.`}
          route={`${base}/crew`}
          apiBase={apiBase}
          tiles={people.crew.map((person) => ({
            key: person.login,
            href: `/${person.login.toLowerCase()}`,
            title: `${person.login}: ${person.shared_projects} shared project${person.shared_projects === 1 ? "" : "s"}`,
            external: false,
          }))}
        />
      )}
      {(people.helped.length > 0 || people.crew.length > 0) && (
        <p className={cn(CAPTION, MEASURE, "mt-4")}>
          Counted from public commits in the repositories gitdebt has read.
        </p>
      )}
    </>
  );
}

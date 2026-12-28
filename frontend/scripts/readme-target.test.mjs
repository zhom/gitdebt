import assert from "node:assert/strict";
import { test } from "node:test";

import { agentLine, patchCommand, readmeTarget } from "../src/lib/readme-target.ts";

test("a login means its profile README", () => {
  for (const value of ["ada", "@ada", " https://github.com/ada ", "github.com/ada/", "ada/ada"]) {
    assert.deepEqual(readmeTarget(value), { owner: "ada", repo: "ada", profile: true }, value);
  }
});

test("a repository is taken in any common form", () => {
  for (const value of [
    "ada/engine",
    "https://github.com/ada/engine.git",
    "https://www.github.com/ada/engine/blob/main/README.md?plain=1#L3",
  ]) {
    assert.deepEqual(readmeTarget(value), { owner: "ada", repo: "engine", profile: false }, value);
  }
});

test("anything else is refused", () => {
  for (const value of ["", "  ", "a b", "-ada", "ada/..", "https://example.com/ada", "ada/<x>"]) {
    assert.equal(readmeTarget(value), null, value);
  }
});

test("the agent line and the command name the same repository", () => {
  const target = readmeTarget("ada/engine");
  assert.match(agentLine("https://api.gitdebt.com", target), /\/api\/md\/fix\/ada\/engine /);
  assert.match(patchCommand("https://api.gitdebt.com", target), /ada\/engine\/fix\.patch \| git apply --allow-empty$/);
});

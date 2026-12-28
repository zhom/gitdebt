import assert from "node:assert/strict";
import { test } from "node:test";

import { pictures, pictureStatus, takeEvents } from "../src/lib/readme-check.ts";

test("events are taken whole, and a cut one waits for its end", () => {
  const first = takeEvents('event: readme\ndata: {"path":"README.md"}\n\nevent: ans');
  assert.deepEqual(first.events, [{ name: "readme", data: '{"path":"README.md"}' }]);
  assert.equal(first.rest, "event: ans");
  const second = takeEvents(`${first.rest}wer\ndata: {"url":"a"}\n\n: keep-alive\n\n`);
  assert.deepEqual(second.events, [{ name: "answer", data: '{"url":"a"}' }]);
  assert.equal(second.rest, "");
});

const place = (url, source = false) => ({ line: 1, url, source });

test("a picture with light and dark versions is one picture", () => {
  const found = pictures([place("dark", true), place("light", true), place("img"), place("next")]);
  assert.deepEqual(
    found.map(({ image, versions }) => [image.url, versions.length]),
    [["img", 3], ["next", 1]],
  );
  assert.deepEqual(pictures([]), []);
  assert.equal(pictures([place("alone", true)]).length, 1);
});

test("a picture is as good as its worst version, and asked until each one answered", () => {
  const [picture] = pictures([place("dark", true), place("img")]);
  const with_ = (answers) => pictureStatus(picture, (one) => answers[one.url]);
  assert.equal(with_({}), "asked");
  assert.equal(with_({ dark: "ok" }), "asked");
  assert.equal(with_({ dark: "broken" }), "broken");
  assert.equal(with_({ dark: "unknown", img: "ok" }), "unknown");
  assert.equal(with_({ dark: "ok", img: "ok" }), "ok");
});

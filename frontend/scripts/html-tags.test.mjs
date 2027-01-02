import assert from "node:assert/strict";
import { test } from "node:test";
import {
  attribute,
  decodeEntities,
  metaContent,
  titleText,
} from "./html-tags.mjs";

test("decodes each entity once", () => {
  assert.equal(decodeEntities("a &amp; b &lt;c&gt; &quot;d&quot;"), 'a & b <c> "d"');
  assert.equal(decodeEntities("it&#39;s, it&apos;s"), "it's, it's");
  assert.equal(decodeEntities("&amp;lt;script&amp;gt;"), "&lt;script&gt;");
  assert.equal(decodeEntities("&amp;amp;quot;"), "&amp;quot;");
});

test("reads an escaped address from an attribute", () => {
  assert.equal(
    attribute('<link href="/chart?a=1&amp;b=2&amp;lt=3">', "href"),
    "/chart?a=1&b=2&lt=3",
  );
  assert.equal(
    metaContent('<meta name="description" content="A &amp;amp; B">', "name", "description"),
    "A &amp; B",
  );
});

test("keeps a title as the text that a browser shows", () => {
  assert.equal(titleText("<title> Stars &amp; health </title>"), "Stars & health");
  assert.equal(titleText("<title>The <script> tag</title>"), "The <script> tag");
  assert.equal(titleText("<title></title>"), "");
  assert.equal(titleText("<p>No title</p>"), null);
});

import assert from "node:assert/strict";
import test from "node:test";

import { ARTICLE_IMAGE_ALT } from "../src/data/article-image-alt.ts";

test("each illustration's description fits an alt attribute", () => {
  for (const [image, alt] of Object.entries(ARTICLE_IMAGE_ALT)) {
    assert.match(image, /^[\w-]+\.webp$/);
    assert.ok(alt.length >= 40 && alt.length <= 140 && !alt.includes('"'), image);
  }
});

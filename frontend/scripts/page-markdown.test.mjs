import assert from "node:assert/strict";
import { test } from "node:test";
import { pageMarkdown } from "../src/lib/page-markdown.mjs";

const page = (main) => `<!doctype html><html><head>
<link rel="canonical" href="https://gitdebt.com/docs"></head>
<body><header><a href="/">gitdebt</a></header><main>${main}</main><footer>Footer</footer></body></html>`;

test("a page becomes its title, its address and the text of <main>", () => {
  assert.equal(
    pageMarkdown(
      page(`<nav aria-label="Breadcrumb"><a href="/">gitdebt</a></nav>
<h1>Read a<br>repository</h1><p>Open <a href="/facebook/react">a report</a>.</p>`),
    ),
    `# Read a repository

Canonical HTML: https://gitdebt.com/docs

Open [a report](https://gitdebt.com/facebook/react).
`,
  );
});

test("chrome, drawings and marked elements are left out, and noscript is kept", () => {
  const markdown = pageMarkdown(
    page(`<h1>T</h1><button>Copy</button><svg><text>9</text></svg><script>x()</script>
<!--astro:end--><span aria-hidden="true">/</span><div data-mdast="ignore">Lookup</div>
<noscript><p>Without a script</p></noscript>`),
  );
  assert.equal(markdown, "# T\n\nCanonical HTML: https://gitdebt.com/docs\n\nWithout a script\n");
});

test("a definition list keeps each term beside its text", () => {
  const markdown = pageMarkdown(
    page(`<h1>T</h1><dl><div><dt>Price</dt><dd>Free.</dd><dd><a href="/pricing">Pricing</a></dd></div>
<div><dt>Start</dt><dd><p>Open it.</p></dd></div></dl>`),
  );
  assert.match(
    markdown,
    /- \*\*Price\*\*: Free\. \[Pricing\]\(https:\/\/gitdebt\.com\/pricing\)\n- \*\*Start\*\*: Open it\.\n$/,
  );
});

test("tables survive, and code keeps its exact characters", () => {
  const markdown = pageMarkdown(
    page(`<h1>T</h1><table><thead><tr><th>Path</th></tr></thead><tbody><tr><td><code>a|b</code></td></tr></tbody></table>
<pre><code><span>curl</span><span> -L</span> x</code></pre><p><span>one</span><span>two</span></p>`),
  );
  assert.match(markdown, /\| `a\\\|b` \|/);
  assert.match(markdown, /```\ncurl -L x\n```/);
  assert.match(markdown, /one two/);
});

test("a page with no title or no canonical address stops the build", () => {
  assert.throws(() => pageMarkdown(page("<p>Text</p>")), /has no <h1>/);
  assert.throws(() => pageMarkdown("<main><h1>T</h1></main>"), /canonical/);
});

// @ts-nocheck: run by Node directly (npm test), outside the app's type check.
import { test } from "node:test";
import assert from "node:assert/strict";
import { markdown, markdownLine } from "./markdown.ts";

test("a note's first line for the game list: inline Markdown, no list or heading mark, escaped", () => {
  assert.equal(markdownLine("- **Atraxa** won"), "<strong>Atraxa</strong> won");
  assert.equal(markdownLine("## Flooded"), "Flooded");
  assert.equal(markdownLine("<b>x</b> {T}"), '&lt;b&gt;x&lt;/b&gt; <i class="ms ms-tap ms-cost"></i>');
});

test("notes: lists and escaping", () => {
  assert.equal(markdown("- a\n- b").replace(/\n/g, ""), "<ul><li>a</li><li>b</li></ul>");
  assert.ok(!markdown("<script>").includes("<script>"));
});

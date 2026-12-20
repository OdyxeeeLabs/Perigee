// SkipLink must move real keyboard focus to the main-content target (#696/#698)
// so the next Tab continues from the destination, not from the header.
//
// The repository's tests run without a DOM or React renderer, so this follows
// the existing focus tests: it checks the component source for the wiring, and
// exercises a CJS mirror of `focusSkipTarget` against a minimal fake document.
// If you change focusSkipTarget in SkipLink.tsx, mirror the change here.

"use strict";

const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");

const WEB_ROOT = path.join(__dirname, "..", "..", "..");
const read = (rel) => fs.readFileSync(path.join(WEB_ROOT, rel), "utf8");

/* ── Source wiring ───────────────────────────────────────────────────── */

test("SkipLink handles activation through React onClick", () => {
  const src = read("components/common/SkipLink/SkipLink.tsx");
  assert.match(src, /href=\{`#\$\{targetId\}`\}/, "keeps the anchor fallback");
  assert.match(src, /onClick=\{onClick\}/, "activation is handled on the link");
  assert.match(src, /focusSkipTarget\(targetId\)/, "activation focuses the target");
  assert.match(src, /event\.preventDefault\(\)/, "default hash jump is replaced once focus moved");
  assert.doesNotMatch(src, /addEventListener/, "no post-mount native listener to miss early activations");
});

test("focusSkipTarget makes the target focusable and focuses it", () => {
  const src = read("components/common/SkipLink/SkipLink.tsx");
  assert.match(src, /setAttribute\("tabindex", "-1"\)/, "adds tabindex=-1 when missing");
  assert.match(src, /target\.focus\(/, "moves real focus");
  assert.match(src, /document\.activeElement === target/, "reports whether focus landed");
});

test("_app renders the skip link before a focusable main-content target", () => {
  const app = read("pages/_app.tsx");
  assert.match(app, /<main id="main-content" tabIndex=\{-1\}>/);
  assert.ok(app.indexOf("<SkipLink") !== -1, "SkipLink is rendered");
  assert.ok(app.indexOf("<SkipLink") < app.indexOf('<main id="main-content" tabIndex'), "skip link precedes main");
});

/* ── Behaviour mirror ────────────────────────────────────────────────── */

function focusSkipTarget(document, targetId) {
  const target = document.getElementById(targetId);
  if (!target) return false;
  if (!target.hasAttribute("tabindex")) target.setAttribute("tabindex", "-1");
  target.focus({ preventScroll: true });
  target.scrollIntoView?.({ block: "start" });
  return document.activeElement === target;
}

function fakeDocument(elements) {
  const doc = { activeElement: null };
  for (const el of Object.values(elements)) {
    el.attrs = el.attrs || {};
    el.hasAttribute = (n) => n in el.attrs;
    el.setAttribute = (n, v) => { el.attrs[n] = String(v); };
    el.focus = () => {
      // Like the DOM: a non-interactive element only takes focus with tabindex.
      if (el.interactive || "tabindex" in el.attrs) doc.activeElement = el;
    };
    el.scrollIntoView = () => { el.scrolled = true; };
  }
  doc.getElementById = (id) => elements[id] || null;
  return doc;
}

test("activation moves focus to main-content", () => {
  const main = { attrs: { tabindex: "-1" } };
  const doc = fakeDocument({ "main-content": main });
  assert.equal(focusSkipTarget(doc, "main-content"), true);
  assert.equal(doc.activeElement, main);
  assert.equal(main.scrolled, true);
});

test("a target without tabindex is made focusable rather than silently skipped", () => {
  const main = {};
  const doc = fakeDocument({ "main-content": main });
  assert.equal(focusSkipTarget(doc, "main-content"), true);
  assert.equal(main.attrs.tabindex, "-1");
  assert.equal(doc.activeElement, main);
});

test("an existing tabindex is left untouched", () => {
  const main = { attrs: { tabindex: "0" } };
  const doc = fakeDocument({ "main-content": main });
  focusSkipTarget(doc, "main-content");
  assert.equal(main.attrs.tabindex, "0");
});

test("a missing target falls back to the native anchor", () => {
  const doc = fakeDocument({});
  assert.equal(focusSkipTarget(doc, "main-content"), false);
  assert.equal(doc.activeElement, null);
});

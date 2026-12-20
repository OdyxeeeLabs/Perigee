// W14: ConfirmDialog must return keyboard focus to the opener when it closes,
// whether the user confirmed or cancelled. The repository's tests run without a
// DOM or React renderer, so this follows the existing focus/confirmation tests:
// it checks the real component and focus-trap source for the wiring that makes
// restoration happen on every close path.

"use strict";

const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");

const WEB_ROOT = path.join(__dirname, "..");
const read = (rel) => fs.readFileSync(path.join(WEB_ROOT, rel), "utf8");

test("ConfirmDialog opts into focus restoration for every close", () => {
  const src = read("components/ui/ConfirmDialog.tsx");
  assert.match(src, /restoreFocus:\s*true/, "dialog explicitly restores focus on close");
  assert.match(src, /active:\s*open/, "trap and restoration follow the open prop");
});

test("both confirm and cancel close the dialog through the open prop", () => {
  const src = read("components/ui/ConfirmDialog.tsx");
  assert.match(src, /onClick=\{onCancel\}[\s\S]{0,160}?data-testid="confirm-cancel"/, "cancel closes");
  assert.match(src, /onClick=\{onConfirm\}[\s\S]{0,160}?data-testid="confirm-action"/, "confirm closes");
  assert.match(src, /onEscape:\s*onCancel/, "Escape follows the cancel path");
  assert.doesNotMatch(
    src,
    /data-testid="confirm-action"[\s\S]*?preventDefault/,
    "confirm is not swallowed",
  );
});

test("closing the trap restores the previously focused opener", () => {
  const hook = read("hooks/useFocusTrap.ts");
  assert.match(
    hook,
    /previouslyFocused\.current\s*=\s*\n?\s*document\.activeElement/,
    "records the opener when the dialog opens",
  );
  assert.match(hook, /restoreFocusTarget\(previouslyFocused\.current\)/);
  assert.match(
    hook,
    /if \(!restoreFocus\) return;[\s\S]*?restoreFocusTarget\(previouslyFocused\.current\)/,
    "effect cleanup restores focus when active turns false",
  );
});

test("restoration falls back to a usable control when the opener is gone or disabled", () => {
  const hook = read("hooks/useFocusTrap.ts");
  assert.match(hook, /pickFocusRestoreTarget<HTMLElement>\(target, fallback\)/);
  assert.match(hook, /getElementById\("main-content"\)/);
  const focus = read("lib/a11y/focus.ts");
  assert.match(focus, /if \(!target\.isConnected\) return false/);
  assert.match(focus, /if \(target\.disabled\) return false/);
  assert.match(focus, /if \(target\.tabIndex < 0\) return false/);
});

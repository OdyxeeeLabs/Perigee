// NetworkStatusRegion regression tests — issue #990.
// Run with: node --test ./components/NetworkStatusRegion.test.cjs
// React components use source-contract tests in this workspace because the
// test runner does not install a React renderer or DOM implementation.

"use strict";

const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");

const source = fs.readFileSync(path.join(__dirname, "NetworkStatusRegion.tsx"), "utf8");

test("unchanged connectivity is ignored before announcement side effects", () => {
  const guard = source.indexOf("if (next === state) return;");
  const policy = source.indexOf("connectivityAnnouncement({", guard);
  const stateUpdate = source.indexOf("setState(next);", guard);
  const announcement = source.indexOf("announce(result.message);", guard);

  assert.notEqual(guard, -1, "unchanged state has an early-return guard");
  assert.ok(policy > guard, "announcement policy runs only after the guard");
  assert.ok(stateUpdate > guard, "state is not updated for an unchanged status");
  assert.ok(announcement > guard, "no announcement is emitted for an unchanged status");
});

test("the effect tracks connectivity inputs and remembers the last announced message", () => {
  assert.ok(source.includes("const next = connectionState({"));
  assert.ok(source.includes("if (next === state) return;"));
  assert.ok(source.includes("const lastMessage = useRef<string | null>(null);"));
  assert.ok(source.includes("shouldAnnounce(lastMessage.current, result.message)"));
  assert.ok(source.includes("[state, online, browserOnline, reachable, settleMs, announce]"));
});

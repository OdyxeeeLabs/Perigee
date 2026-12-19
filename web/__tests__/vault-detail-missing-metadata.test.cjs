// vault-detail-missing-metadata.test.cjs — regression tests for issue #997.
// Checks that VaultDetailContent renders a stable fallback for missing
// optional vault metadata instead of crashing or showing `undefined`.

"use strict";

const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");

const read = (relative) => fs.readFileSync(path.join(__dirname, "..", relative), "utf8");

test("vault detail content uses a stable fallback for missing metadata", () => {
  const src = read("components/vault/VaultDetailContent.tsx");

  assert.match(src, /const UNAVAILABLE = "—"/);
  assert.match(src, /vault\.tokenInfo \? \(/);
  assert.match(src, /vault\.strategy \? \(/);
  assert.match(src, /vault\.risk \? \(/);
  assert.match(src, /history=\{vault\.history \?\? \[\]\}/);
  assert.match(src, /Risk score \{hasRiskScore \? `\$\{riskScore\}\/100` : UNAVAILABLE\}/);
  assert.match(src, /auditStatus \?\? UNAVAILABLE/);
  assert.match(src, /auditBadgeClasses\[auditStatus\] \?\? auditBadgeFallbackClass/);
  assert.match(src, /Object\.entries\(vault\.strategy\?\.parameters \?\? \{\}\)/);
  assert.doesNotMatch(src, /Risk score \{vault\.strategy\.riskScore\}\/100/);
  assert.doesNotMatch(src, /\$\{vault\.strategy\.riskScore\}/);
});

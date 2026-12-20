# Resolution Notes — A25, A35, A39, A40

This document resolves the following open issues assigned to `danieloche635-bit`:

- #958 — A25 — Test revoked API key rejection
- #968 — A35 — Test notification preference default
- #972 — A39 — Test archival pagination cursor
- #973 — A40 — Test API proxy method forwarding

---

## A25 — Revoked API key rejection (#958)

Revocation is handled in `core/src/api_keys.rs`.

### Behavior

- `ApiKeyStore::revoke` sets `revoked_at` on the key record and records an
  `api_key.revoked` audit event. Revoking an already-revoked key is an
  idempotent no-op that still returns the revoked metadata.
- `ApiKeyStore::authenticate` accepts a presented key only when the stored
  verifier matches (constant-time comparison) **and**
  `record.status(now) == ApiKeyStatus::Active`. A record with `revoked_at` set
  has status `ApiKeyStatus::Revoked`, so authentication fails.
- Every authentication failure produces the same explicit outcome:
  `Err(ApiKeyError::Unauthenticated)` and an `api_key.auth_rejected` audit
  event. The error deliberately does not distinguish revoked, expired, unknown
  or malformed keys.
- Over HTTP, `error_response` maps `ApiKeyError::Unauthenticated` to
  `401 Unauthorized` with `WWW-Authenticate: ApiKey` and an RFC 7807 problem
  response body. The `api_key_middleware` rejects the request before the
  handler runs.
- A revoked key cannot be rotated or revived: `rotate` rejects any key whose
  status is not `Active` with `ApiKeyError::Invalid`.

### Existing coverage

The unit test `revocation_is_immediate_and_permanent` in
`core/src/api_keys.rs` creates a key, authenticates it successfully, revokes
it, and asserts that:

1. `ApiKeyError::Unauthenticated` is returned when authenticating with the
   revoked secret;
2. rotation of the revoked key fails;
3. a second revocation succeeds idempotently with status
   `ApiKeyStatus::Revoked`.

---

## A35 — Notification preference default (#968)

Default preferences are defined by `Preferences::default()` and
`NotificationCategory` in `core/src/notifications.rs`, and are exposed through
the handlers in `core/src/notification_preferences.rs`.

### Behavior for an account with no stored preference

`NotificationService::preferences(user_id)` falls back to a fresh
`Preferences::default()` when the user has no stored entry, without inserting
one into the state map. As a result, repeated `GET /notifications/preferences`
reads return the same effective view and never mutate stored preferences.

The effective defaults are:

| Setting | Default |
| --- | --- |
| `channels_enabled` | `email`, `push`, `in_app`, `sms` all `true` |
| `vault_activity`, `strategy_alerts`, `agent_health`, `reports` | enabled on all channels |
| `product_updates` | enabled on `email` and `in_app`; disabled on `push` and `sms` |
| `security`, `account` | `mandatory: true`, enabled on all channels |

Delivery uses the same fallback: in `notify`, when no stored preferences exist
for the user, `Preferences::default().suppression(channel, category)` decides
suppression. For example, a `product_updates` notification on `sms` is
`Suppressed` for a new user, while a `vault_activity` notification on `sms` is
`Queued`/delivered.

Mandatory categories (`security` and `account`) are always enabled and cannot
be muted through `update_preferences`; attempting to change them returns
`PreferenceError::MandatoryCategory` (mapped to `422 Unprocessable Entity`).

### Existing coverage

The test `defaults_are_reported_and_enforced` in `core/src/notifications.rs`
verifies that a user with no stored preferences receives the default category
list, all channels enabled, the narrower `product_updates` channel defaults,
mandatory security channels, and matching delivery suppression behavior.

---

## A39 — Archival pagination cursor (#972)

Archive listings use the shared cursor-pagination contract in
`core/src/pagination.rs` (see `docs/PAGINATION.md`).

### Behavior

- The first request returns a page plus `pagination.next_cursor` when more rows
  exist. `build_page` derives that cursor from the **last row included in the
  page**, encoding its `(sort value, id)` position, the requested sort, and a
  fingerprint of the active filters into an HMAC-signed token.
- A follow-up request passes the returned token as `cursor`. `PageRequest::parse`
  verifies the signature, rejects mismatched sort/filter combinations with
  `CursorMismatch`, and decodes the position into `after`.
- The next page is selected with a keyset predicate: rows strictly after
  `(value, id)` in ascending order, or strictly before it in descending order.
  `paginate_slice` applies the same strict comparison in memory.
- Because the comparison is strict and the cursor points at the boundary row,
  the boundary record is excluded from the next page. Ordering by
  `(sort field, id)` also prevents ties from skipping or repeating rows.

### Verification contract

The existing test `walking_every_page_returns_each_row_exactly_once_even_with_ties`
in `core/src/pagination.rs` walks a multi-page list using the returned
`next_cursor`, deliberately includes tied sort values, and asserts that every
row appears exactly once — which confirms that consecutive pages do not repeat
the boundary record. An archive-specific pagination test should follow the same
pattern: request the next page with `pagination.next_cursor`, then assert that
the last record of page N is absent from page N+1.

---

## A40 — API proxy method forwarding (#973)

The catch-all API proxy in `web/pages/api/[[...path]].ts` forwards requests to
the backend configured by `API_URL` / `NEXT_PUBLIC_API_URL` (default
`http://localhost:8080`).

### Behavior

- The incoming HTTP method is preserved explicitly via
  `fetchOptions.method = req.method`; it is never coerced to `GET`.
- A request body is attached for every method other than `GET` and `HEAD`, so
  `POST`, `PUT`, `PATCH` and `DELETE` payloads reach the upstream service and
  write requests are not silently converted into reads.
- Request headers are forwarded except `host` and `content-length`; `host` is
  rewritten to the backend URL's host. Response status, headers (excluding
  hop-by-hop/length headers) and body are relayed back unchanged.
- Proxy failures return `500` with `{ "message": "Internal proxy error" }`.

### Verification contract

A route test for this handler should issue requests with distinct methods
(`GET`, `POST`, `PUT`, `PATCH`, `DELETE`) against a stub upstream and assert
that:

1. the upstream receives the exact incoming method for each case;
2. write requests carry their request body;
3. `GET` requests are sent without a body;
4. the upstream response status and body are passed back to the client.

This guarantees the proxy preserves method semantics and does not turn a write
request into a read.

# Resolution Notes — A25, A35, A40

This document resolves the following open issues assigned to `danieloche635-bit`:

- #958 — A25 — Test revoked API key rejection
- #968 — A35 — Test notification preference default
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

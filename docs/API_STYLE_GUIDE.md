# API style guide

Conventions every public REST payload follows. Error bodies are covered in
[`OPENAPI.md`](./OPENAPI.md) (RFC 7807 problem details) and error codes in
[`ERROR_VARIANTS.md`](./ERROR_VARIANTS.md).

## Timestamps

All public timestamp fields are **UTC** and serialised as **RFC 3339** strings
with an explicit `Z` designator.

| Rule | Example |
| --- | --- |
| Whole seconds carry no fraction | `2026-11-19T08:30:15Z` |
| Stored sub-second precision is kept, in groups of 3 digits | `2026-11-19T08:30:15.250Z`, `2026-11-19T08:30:15.123456Z`, `2026-11-19T08:30:15.123456789Z` |
| Values are never rounded or truncated | `…15.999999999Z` stays in second `15` |
| Absent optional timestamps are `null` | `"revoked_at": null` |

Clients may send timestamps with any explicit offset; the server converts them
to UTC (`2026-11-19T10:30:15+02:00` is stored and returned as
`2026-11-19T08:30:15Z`). A timestamp **without** an offset
(`2026-11-19T08:30:15`) or a bare epoch number is rejected with `400`, because
the instant it names is ambiguous.

Numeric ledger fields such as `ledger_sequence` are **not** timestamps: they
stay JSON integers and are never rewritten as dates.

Field names end in `_at` (`created_at`, `last_used_at`, `checked_at`).

### Implementation

Use `core/src/timestamps.rs`:

```rust
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct ExampleResponse {
    #[serde(with = "crate::timestamps::rfc3339_utc")]
    created_at: DateTime<Utc>,
    #[serde(with = "crate::timestamps::rfc3339_utc_option", default)]
    revoked_at: Option<DateTime<Utc>>,
    ledger_sequence: u32,
}
```

* Type new timestamp fields as `chrono::DateTime<chrono::Utc>` and create
  values with `chrono::Utc::now()`.
* `timestamps::format_rfc3339_utc` / `timestamps::parse_rfc3339_utc` cover
  values that are built or read outside serde.
* `timestamps::from_unix_seconds` converts a legacy `u64` epoch field while it
  is being migrated to `DateTime<Utc>`.

## Rate-limit headers

Two limiters can throttle a request. Each one adds its own headers, so a
client can pace itself before it gets a `429`. Header names are
case-insensitive. The server sends them in lowercase.

### Public API limiter

The public routes go through a token-bucket limiter
(`core/src/rate_limiter.rs`). There is one bucket per client and per route
pattern, so `/managers/:id` shares one bucket whatever the `:id`. The client is
identified by the first of these that is present: `X-API-Key`, the token in
`Authorization: Bearer …` or `Authorization: ApiKey …`, the first address in
`X-Forwarded-For`, `X-Real-IP`. A request with none of these uses one shared
`anonymous` bucket.

| Header | When | Meaning |
| --- | --- | --- |
| `X-RateLimit-Limit` | Every limited response | Bucket capacity: the number of requests allowed per window for this route. |
| `X-RateLimit-Remaining` | Every limited response | Whole requests left in the bucket after this one. `0` on a `429`. |
| `Retry-After` | `429` only | Seconds to wait before retrying, at least `1`. |

The bucket refills continuously at `limit / window` requests per second. It
does not reset all at once at the end of a window. For that reason this
limiter sends **no** `X-RateLimit-Reset` header: use `Retry-After` after a
`429`, and `X-RateLimit-Remaining` to slow down before one.

A throttled request gets `429 Too Many Requests` with this body:

```json
{
  "code": "RATE_LIMIT_EXCEEDED",
  "error": "TOO_MANY_REQUESTS",
  "message": "Rate limit exceeded for this client and endpoint"
}
```

Defaults are 60 requests per 60 seconds per route. Operators change them with
`PUBLIC_API_RATE_LIMIT_REQUESTS`, `PUBLIC_API_RATE_LIMIT_WINDOW_SECS` and
`PUBLIC_API_RATE_LIMIT_ENDPOINTS`. When the limiter is switched off
(`PUBLIC_API_RATE_LIMIT_ENABLED=false`), responses carry none of these headers.

Two cases deny a request before the bucket is empty. Both answer `429`
with `Retry-After` set to the full window:

* `RATE_LIMIT_FAIL_CLOSED=true` and `REDIS_URL` are set, and the shared Redis
  store is unreachable.
* The server is already tracking its maximum number of buckets.

### Manager quotas

Authenticated, non-admin requests also count against a per-manager quota. That
quota uses its own headers: `X-Quota-Limit`, `X-Quota-Remaining`,
`X-Quota-Reset` (Unix epoch seconds), `X-Quota-Class` and `X-Quota-Id`. Its
`429` sends `Retry-After` and an `application/problem+json` body. See
[`MANAGER_QUOTAS.md`](./MANAGER_QUOTAS.md#response-headers).

### Client guidance

* After a `429`, wait the number of seconds in `Retry-After` before retrying.
  Do not retry straight away.
* If one response carries both `X-RateLimit-*` and `X-Quota-*` headers, both
  limits apply. Pace to whichever has fewer requests remaining.
* Treat a missing header as "no information", not as "unlimited".
* Some `429` responses carry no rate-limit headers. One example is the
  per-manager limit on simulation requests in `core/src/auth.rs`. For those,
  back off with an increasing delay before retrying.

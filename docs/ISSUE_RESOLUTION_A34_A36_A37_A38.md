# Resolution Notes — A34, A36, A37, A38

This document resolves the following open issues assigned to `sandrawillow001-afk`:

- #967 — A34 — Document API error response examples
- #969 — A36 — Cover notification channel filtering
- #970 — A37 — Test GraphQL unknown operation response
- #971 — A38 — Document GraphQL query limits

---

## A34 — API error response examples (#967)

Structured application errors are serialized with the shape `{ code, error, message, details? }`,
where `code` is the stable public error code, `error` is the legacy broad category, and `message`
is a safe, caller-facing string. `details` is optional and omitted when absent.

Example matching the current serialized response shape for `INVALID_BASE64`:

```json
{
  "code": "INVALID_BASE64",
  "error": "BAD_REQUEST",
  "message": "Invalid base64 WASM data",
  "details": {
    "field": "wasm_bytes"
  }
}
```

Here:

- **Public error code:** `INVALID_BASE64`
- **Safe client-facing message:** `Invalid base64 WASM data`
- **HTTP status:** `400`
- **Legacy category:** `BAD_REQUEST`

Clients should branch on `code` rather than `message`, and should treat `message` and `details`
as untrusted input. See `docs/ERROR_VARIANTS.md` for the full named-code table and conversion
guide.

---

## A36 — Notification channel filtering (#969)

`Preferences::suppression` in `core/src/notifications.rs` checks channel filtering in this order:

1. If the channel is present in `disabled_channels`, delivery is suppressed with the reason
   `"channel disabled by user"`.
2. Otherwise, if the user is unsubscribed from `ALL_CATEGORIES` or the specific category on that
   channel, delivery is suppressed with `"unsubscribed"`.
3. Otherwise, if the category is known and muted by per-category/per-channel preference,
   delivery is suppressed with `"category muted by user preference"`.
4. Otherwise the channel is not suppressed.

Therefore, when a notification is filtered to a disabled channel:

- The disabled channel receives **no delivery**, and its delivery record carries
  `detail = Some("channel disabled by user")`.
- Enabled channels are **unaffected**, because the suppression check is evaluated
  independently per channel and only `disabled_channels` membership for that specific channel
  triggers the channel-level block.
- Mandatory categories (`Security`, `Account`) ignore category preferences, but a channel that
  is explicitly disabled is still filtered at the channel level first.

This matches the existing behavior covered around the channel-disabled test in
`core/src/notifications.rs` (see the `disabled_channels` handling and the assertion on
`"channel disabled by user"`).

---

## A37 — GraphQL unknown operation response (#970)

In `core/src/graphql_gateway.rs`, `Document::operation` resolves the requested operation name as
follows:

- If a name is supplied and no operation with that name exists, it returns
  `GatewayError::UnknownOperation(name)`.
- If no name is supplied and the document contains multiple operations, it returns
  `GatewayError::AmbiguousOperation`.
- If no name is supplied and the document has exactly one operation, that operation is used.

`GatewayError::code()` maps both `UnknownOperation` and `AmbiguousOperation` (and `MissingQuery`)
to the stable code `BAD_REQUEST`, i.e. the gateway returns a **structured client error** rather
than an internal failure:

```json
{
  "errors": [
    {
      "message": "operation `C` was not found in the document",
      "extensions": {
        "code": "BAD_REQUEST"
      }
    }
  ]
}
```

This is asserted by the existing analyzer test that expects
`GatewayError::UnknownOperation("C".into())` when measuring a document that does not define
operation `C`. The error is surfaced through `GatewayError::to_json()` using the standard
GraphQL `errors[]` envelope with `extensions.code`.

---

## A38 — GraphQL query limits (#971)

The GraphQL gateway enforces complexity limits after authentication, persisted-query checks,
and parsing, via `analyze()` in `core/src/graphql_gateway.rs`.

### Configured defaults (`Limits::default()`)

| Limit | Constant | Default |
| --- | --- | ---: |
| Maximum query depth | `DEFAULT_MAX_DEPTH` | `10` |
| Maximum query cost | `DEFAULT_MAX_COST` | `1000` |
| Default list multiplier | `Limits::default_list_multiplier` | `1` |
| Maximum batch size | `DEFAULT_MAX_BATCH` | `10` |

Both limits are configurable through `Limits { max_depth, max_cost, field_costs,
default_list_multiplier }`.

### How cost is calculated

- Every field costs `1` by default; a field can override this via `Limits::field_costs`.
- `__typename` is free (`0`).
- A field's children are multiplied by its `first` / `last` / `limit` / `take` argument (literal
  or variable), clamped to `1..=10_000`; if none is present, `default_list_multiplier` applies.
- Aliases are counted per use, and fragments are expanded (cycles are rejected with
  `FragmentCycle`, unknown fragments with `UnknownFragment`).
- Depth is the maximum nesting level of the selection set (a single root field has depth `1`).

### Error inspection for clients

When a limit is exceeded, the gateway returns a GraphQL error response through
`GatewayError::to_json()`:

- Depth exceeded → `GatewayError::DepthLimitExceeded` → `extensions.code = "QUERY_TOO_DEEP"`
  with message `query depth {depth} exceeds the maximum of {max}`.
- Cost exceeded → `GatewayError::CostLimitExceeded` → `extensions.code = "QUERY_TOO_COMPLEX"`
  with message `query cost {cost} exceeds the maximum of {max}`.

Example:

```json
{
  "errors": [
    {
      "message": "query depth 12 exceeds the maximum of 10",
      "extensions": {
        "code": "QUERY_TOO_DEEP"
      }
    }
  ]
}
```

Clients should inspect `errors[].extensions.code` (and the `message` for the reported depth or
cost versus the maximum) and reduce query nesting or pagination arguments accordingly. The same
behavior is summarized in `docs/GRAPHQL_GATEWAY.md`.

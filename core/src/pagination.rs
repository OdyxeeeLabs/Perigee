//! # Pagination standard
//!
//! One pagination contract for every list endpoint (see `docs/PAGINATION.md`).
//!
//! * **Cursor based.** Clients pass an opaque `cursor`; the server never exposes
//!   offsets. Cursors are HMAC-signed, so a client cannot forge or edit one, and
//!   they are bound to the sort and filters they were issued for.
//! * **Response shape.** `{ "data": [...], "pagination": { "next_cursor",
//!   "has_more", "total_count"? } }`. `total_count` is only computed when the
//!   client asks for it with `include_total=true`, because counting is expensive.
//! * **Sorting** is an explicit `sort` parameter checked against a per-endpoint
//!   allowlist (`sort=created_at` ascending, `sort=-created_at` descending).
//! * **Filtering** uses structured `filter[name]=value` parameters, also against
//!   an allowlist.
//! * **Page size** defaults to 25 and is at most 100; larger values are rejected
//!   rather than silently clamped.
//!
//! Rows are ordered by `(sort field, id)` so ties never skip or repeat a row.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use std::collections::BTreeMap;
use thiserror::Error;

pub const DEFAULT_PAGE_SIZE: usize = 25;
pub const MAX_PAGE_SIZE: usize = 100;

/// Codec used by the list handlers. The secret comes from
/// `PAGINATION_CURSOR_SECRET`; when unset a random per-process secret is used, so
/// cursors are never forgeable but do not survive a restart.
pub fn cursor_codec() -> &'static CursorCodec {
    static CODEC: std::sync::OnceLock<CursorCodec> = std::sync::OnceLock::new();
    CODEC.get_or_init(|| match std::env::var("PAGINATION_CURSOR_SECRET") {
        Ok(secret) if !secret.is_empty() => CursorCodec::new(secret.as_bytes()),
        _ => {
            let mut secret = [0u8; 32];
            rand::RngCore::fill_bytes(&mut rand::thread_rng(), &mut secret);
            CursorCodec::new(&secret)
        }
    })
}

impl From<PaginationError> for crate::errors::AppError {
    fn from(err: PaginationError) -> Self {
        crate::errors::AppError::BadRequest(format!("{}: {err}", err.code()))
    }
}

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Direction {
    Asc,
    Desc,
}

/// What a list endpoint allows. Declare one per endpoint.
#[derive(Debug, Clone, Copy)]
pub struct EndpointSpec {
    pub name: &'static str,
    pub sortable: &'static [&'static str],
    pub default_sort: &'static str,
    pub default_direction: Direction,
    pub filterable: &'static [&'static str],
}

/// Pagination behaviour of the existing list endpoints, for the docs and for
/// handlers migrating to cursors.
pub const VAULTS_LIST: EndpointSpec = EndpointSpec {
    name: "GET /vaults",
    sortable: &["created_at", "name"],
    default_sort: "created_at",
    default_direction: Direction::Desc,
    filterable: &["status"],
};

pub const MANAGERS_LIST: EndpointSpec = EndpointSpec {
    name: "GET /managers",
    sortable: &["created_at"],
    default_sort: "created_at",
    default_direction: Direction::Desc,
    filterable: &["status"],
};

pub const FEE_HISTORY: EndpointSpec = EndpointSpec {
    name: "GET /fees/history",
    sortable: &["ledger"],
    default_sort: "ledger",
    default_direction: Direction::Desc,
    filterable: &[],
};

#[derive(Debug, Error, PartialEq, Eq)]
pub enum PaginationError {
    #[error("limit must be a whole number between 1 and {MAX_PAGE_SIZE}")]
    InvalidLimit,
    #[error("limit may not exceed {MAX_PAGE_SIZE}")]
    LimitTooLarge,
    #[error("cannot sort by `{field}`; allowed: {allowed}")]
    InvalidSort { field: String, allowed: String },
    #[error("cannot filter by `{0}`")]
    InvalidFilter(String),
    #[error("malformed or tampered cursor")]
    InvalidCursor,
    #[error("cursor was issued for a different sort or filter")]
    CursorMismatch,
}

impl PaginationError {
    /// Stable machine-readable code for the error body.
    pub fn code(&self) -> &'static str {
        match self {
            PaginationError::InvalidLimit => "invalid_limit",
            PaginationError::LimitTooLarge => "limit_too_large",
            PaginationError::InvalidSort { .. } => "invalid_sort",
            PaginationError::InvalidFilter(_) => "invalid_filter",
            PaginationError::InvalidCursor => "invalid_cursor",
            PaginationError::CursorMismatch => "cursor_mismatch",
        }
    }
}

/// Where the previous page ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Position {
    pub value: String,
    pub id: String,
}

#[derive(Serialize, Deserialize)]
struct CursorPayload {
    sort: String,
    dir: Direction,
    filters: String,
    position: Position,
}

/// Signs and verifies cursors.
#[derive(Clone)]
pub struct CursorCodec {
    secret: Vec<u8>,
}

impl CursorCodec {
    pub fn new(secret: &[u8]) -> Self {
        CursorCodec {
            secret: secret.to_vec(),
        }
    }

    fn mac(&self, data: &[u8]) -> Result<HmacSha256, PaginationError> {
        let mut mac =
            HmacSha256::new_from_slice(&self.secret).map_err(|_| PaginationError::InvalidCursor)?;
        mac.update(data);
        Ok(mac)
    }

    fn encode(&self, payload: &CursorPayload) -> Result<String, PaginationError> {
        let json = serde_json::to_vec(payload).map_err(|_| PaginationError::InvalidCursor)?;
        let body = URL_SAFE_NO_PAD.encode(&json);
        let tag = self.mac(body.as_bytes())?.finalize().into_bytes();
        Ok(format!("{body}.{}", URL_SAFE_NO_PAD.encode(tag)))
    }

    fn decode(&self, token: &str) -> Result<CursorPayload, PaginationError> {
        let (body, tag) = token.split_once('.').ok_or(PaginationError::InvalidCursor)?;
        let tag = URL_SAFE_NO_PAD
            .decode(tag)
            .map_err(|_| PaginationError::InvalidCursor)?;
        // `verify_slice` compares in constant time.
        self.mac(body.as_bytes())?
            .verify_slice(&tag)
            .map_err(|_| PaginationError::InvalidCursor)?;
        let json = URL_SAFE_NO_PAD
            .decode(body)
            .map_err(|_| PaginationError::InvalidCursor)?;
        serde_json::from_slice(&json).map_err(|_| PaginationError::InvalidCursor)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sort {
    pub field: String,
    pub direction: Direction,
}

/// A validated list request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageRequest {
    pub limit: usize,
    pub sort: Sort,
    pub filters: BTreeMap<String, String>,
    pub after: Option<Position>,
    pub include_total: bool,
}

fn filter_fingerprint(filters: &BTreeMap<String, String>) -> String {
    filters
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("&")
}

impl PageRequest {
    /// Validate raw query parameters against `spec`.
    pub fn parse(
        spec: &EndpointSpec,
        codec: &CursorCodec,
        params: &[(String, String)],
    ) -> Result<PageRequest, PaginationError> {
        let mut limit = DEFAULT_PAGE_SIZE;
        let mut sort = Sort {
            field: spec.default_sort.to_string(),
            direction: spec.default_direction,
        };
        let mut filters = BTreeMap::new();
        let mut cursor = None;
        let mut include_total = false;

        for (name, value) in params {
            match name.as_str() {
                "limit" => {
                    let parsed: usize = value.parse().map_err(|_| PaginationError::InvalidLimit)?;
                    if parsed == 0 {
                        return Err(PaginationError::InvalidLimit);
                    }
                    if parsed > MAX_PAGE_SIZE {
                        return Err(PaginationError::LimitTooLarge);
                    }
                    limit = parsed;
                }
                "cursor" => cursor = Some(value.as_str()),
                "include_total" => include_total = value == "true",
                "sort" => {
                    let (field, direction) = match value.strip_prefix('-') {
                        Some(rest) => (rest, Direction::Desc),
                        None => (value.as_str(), Direction::Asc),
                    };
                    if !spec.sortable.contains(&field) {
                        return Err(PaginationError::InvalidSort {
                            field: field.to_string(),
                            allowed: spec.sortable.join(", "),
                        });
                    }
                    sort = Sort {
                        field: field.to_string(),
                        direction,
                    };
                }
                other => {
                    if let Some(key) = other
                        .strip_prefix("filter[")
                        .and_then(|rest| rest.strip_suffix(']'))
                    {
                        if !spec.filterable.contains(&key) {
                            return Err(PaginationError::InvalidFilter(key.to_string()));
                        }
                        filters.insert(key.to_string(), value.clone());
                    }
                }
            }
        }

        let after = match cursor {
            None => None,
            Some(token) => {
                let payload = codec.decode(token)?;
                if payload.sort != sort.field
                    || payload.dir != sort.direction
                    || payload.filters != filter_fingerprint(&filters)
                {
                    return Err(PaginationError::CursorMismatch);
                }
                Some(payload.position)
            }
        };

        Ok(PageRequest {
            limit,
            sort,
            filters,
            after,
            include_total,
        })
    }

    /// How many rows to fetch: one extra tells us whether another page exists.
    pub fn fetch_limit(&self) -> usize {
        self.limit + 1
    }

    /// `ORDER BY` fragment. The column comes from the endpoint allowlist, and is
    /// re-checked here so it can never carry SQL.
    pub fn order_by(&self) -> Option<String> {
        if !is_identifier(&self.sort.field) {
            return None;
        }
        let dir = match self.sort.direction {
            Direction::Asc => "ASC",
            Direction::Desc => "DESC",
        };
        Some(format!("ORDER BY {col} {dir}, id {dir}", col = self.sort.field))
    }

    /// Keyset predicate with two bind values (`value`, `id`), or `None` for the
    /// first page.
    pub fn keyset_predicate(&self) -> Option<(String, [String; 2])> {
        let after = self.after.as_ref()?;
        if !is_identifier(&self.sort.field) {
            return None;
        }
        let op = match self.sort.direction {
            Direction::Asc => ">",
            Direction::Desc => "<",
        };
        Some((
            format!("({}, id) {op} (?, ?)", self.sort.field),
            [after.value.clone(), after.id.clone()],
        ))
    }
}

fn is_identifier(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Pagination {
    pub next_cursor: Option<String>,
    pub has_more: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_count: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Page<T> {
    pub data: Vec<T>,
    pub pagination: Pagination,
}

/// Turn the rows fetched with [`PageRequest::fetch_limit`] into a response.
/// `position` returns the `(sort value, id)` of a row, which becomes the cursor.
pub fn build_page<T>(
    mut rows: Vec<T>,
    request: &PageRequest,
    codec: &CursorCodec,
    position: impl Fn(&T) -> (String, String),
    total_count: Option<u64>,
) -> Result<Page<T>, PaginationError> {
    let has_more = rows.len() > request.limit;
    rows.truncate(request.limit);

    let next_cursor = match (has_more, rows.last()) {
        (true, Some(last)) => {
            let (value, id) = position(last);
            Some(codec.encode(&CursorPayload {
                sort: request.sort.field.clone(),
                dir: request.sort.direction,
                filters: filter_fingerprint(&request.filters),
                position: Position { value, id },
            })?)
        }
        _ => None,
    };

    Ok(Page {
        data: rows,
        pagination: Pagination {
            next_cursor,
            has_more,
            total_count: if request.include_total { total_count } else { None },
        },
    })
}

/// Paginate an in-memory list. Values compare as strings, so numeric sort keys
/// must be zero-padded and timestamps ISO-8601.
pub fn paginate_slice<T: Clone>(
    items: &[T],
    request: &PageRequest,
    codec: &CursorCodec,
    position: impl Fn(&T) -> (String, String),
) -> Result<Page<T>, PaginationError> {
    let mut sorted: Vec<&T> = items.iter().collect();
    sorted.sort_by_cached_key(|item| position(item));
    if request.sort.direction == Direction::Desc {
        sorted.reverse();
    }

    let rows: Vec<T> = sorted
        .into_iter()
        .filter(|item| match &request.after {
            None => true,
            Some(after) => {
                let current = position(item);
                let boundary = (after.value.clone(), after.id.clone());
                match request.sort.direction {
                    Direction::Asc => current > boundary,
                    Direction::Desc => current < boundary,
                }
            }
        })
        .take(request.fetch_limit())
        .cloned()
        .collect();

    build_page(rows, request, codec, &position, Some(items.len() as u64))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPEC: EndpointSpec = EndpointSpec {
        name: "GET /things",
        sortable: &["created_at", "name"],
        default_sort: "created_at",
        default_direction: Direction::Desc,
        filterable: &["status"],
    };

    fn codec() -> CursorCodec {
        CursorCodec::new(b"test-secret")
    }

    fn params(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[derive(Clone, Debug, PartialEq, Eq, Serialize)]
    struct Row {
        id: String,
        created_at: String,
    }

    fn position(row: &Row) -> (String, String) {
        (row.created_at.clone(), row.id.clone())
    }

    fn rows(n: usize) -> Vec<Row> {
        (0..n)
            .map(|i| Row {
                id: format!("id{i:03}"),
                created_at: format!("2026-01-{:02}", (i / 2) + 1), // ties: two rows per day
            })
            .collect()
    }

    #[test]
    fn defaults_apply_when_nothing_is_given() {
        let req = PageRequest::parse(&SPEC, &codec(), &[]).unwrap();
        assert_eq!(req.limit, DEFAULT_PAGE_SIZE);
        assert_eq!(req.sort, Sort { field: "created_at".into(), direction: Direction::Desc });
        assert!(req.after.is_none());
        assert!(!req.include_total);
    }

    #[test]
    fn limit_is_validated() {
        for (value, expected) in [
            ("0", PaginationError::InvalidLimit),
            ("-1", PaginationError::InvalidLimit),
            ("abc", PaginationError::InvalidLimit),
            ("101", PaginationError::LimitTooLarge),
        ] {
            let err = PageRequest::parse(&SPEC, &codec(), &params(&[("limit", value)])).unwrap_err();
            assert_eq!(err, expected, "{value}");
        }
        assert_eq!(
            PageRequest::parse(&SPEC, &codec(), &params(&[("limit", "100")])).unwrap().limit,
            100
        );
    }

    #[test]
    fn zero_limit_returns_stable_error_code() {
        let err = PageRequest::parse(&SPEC, &codec(), &params(&[("limit", "0")])).unwrap_err();
        assert_eq!(err.code(), "invalid_limit");
    }

    #[test]
    fn sort_is_checked_against_the_allowlist() {
        let ok = PageRequest::parse(&SPEC, &codec(), &params(&[("sort", "-name")])).unwrap();
        assert_eq!(ok.sort, Sort { field: "name".into(), direction: Direction::Desc });

        let err = PageRequest::parse(&SPEC, &codec(), &params(&[("sort", "password_hash")])).unwrap_err();
        assert_eq!(err.code(), "invalid_sort");
        let injection = PageRequest::parse(&SPEC, &codec(), &params(&[("sort", "name; DROP TABLE x")])).unwrap_err();
        assert_eq!(injection.code(), "invalid_sort");
    }

    #[test]
    fn filters_use_the_structured_form_and_an_allowlist() {
        let ok = PageRequest::parse(&SPEC, &codec(), &params(&[("filter[status]", "active")])).unwrap();
        assert_eq!(ok.filters.get("status").map(String::as_str), Some("active"));

        let err = PageRequest::parse(&SPEC, &codec(), &params(&[("filter[secret]", "x")])).unwrap_err();
        assert_eq!(err, PaginationError::InvalidFilter("secret".into()));
    }

    #[test]
    fn walking_every_page_returns_each_row_exactly_once_even_with_ties() {
        let items = rows(23);
        let codec = codec();
        let mut seen = Vec::new();
        let mut cursor: Option<String> = None;

        loop {
            let mut query = vec![("limit", "5")];
            if let Some(token) = &cursor {
                query.push(("cursor", token.as_str()));
            }
            let req = PageRequest::parse(&SPEC, &codec, &params(&query)).unwrap();
            let page = paginate_slice(&items, &req, &codec, position).unwrap();
            seen.extend(page.data.iter().map(|r| r.id.clone()));
            match page.pagination.next_cursor {
                Some(next) => {
                    assert!(page.pagination.has_more);
                    cursor = Some(next);
                }
                None => {
                    assert!(!page.pagination.has_more);
                    break;
                }
            }
        }

        assert_eq!(seen.len(), 23);
        let mut unique = seen.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), 23, "no row repeated");
        // Default order is newest first, ties broken by id descending.
        assert_eq!(seen.first().map(String::as_str), Some("id022"));
        assert_eq!(seen.last().map(String::as_str), Some("id000"));
    }

    #[test]
    fn the_last_page_has_no_cursor() {
        let items = rows(3);
        let req = PageRequest::parse(&SPEC, &codec(), &params(&[("limit", "5")])).unwrap();
        let page = paginate_slice(&items, &req, &codec(), position).unwrap();
        assert_eq!(page.data.len(), 3);
        assert_eq!(page.pagination.next_cursor, None);
        assert!(!page.pagination.has_more);
    }

    #[test]
    fn total_count_is_only_present_when_requested() {
        let items = rows(10);
        let without = PageRequest::parse(&SPEC, &codec(), &params(&[("limit", "2")])).unwrap();
        let with = PageRequest::parse(&SPEC, &codec(), &params(&[("limit", "2"), ("include_total", "true")])).unwrap();

        let a = paginate_slice(&items, &without, &codec(), position).unwrap();
        let b = paginate_slice(&items, &with, &codec(), position).unwrap();

        assert_eq!(a.pagination.total_count, None);
        assert_eq!(b.pagination.total_count, Some(10));
        let json = serde_json::to_value(&a).unwrap();
        assert!(json["pagination"].get("total_count").is_none());
        assert!(json["pagination"]["next_cursor"].is_string());
    }

    #[test]
    fn tampered_or_foreign_cursors_are_rejected() {
        let items = rows(10);
        let req = PageRequest::parse(&SPEC, &codec(), &params(&[("limit", "2")])).unwrap();
        let token = paginate_slice(&items, &req, &codec(), position)
            .unwrap()
            .pagination
            .next_cursor
            .unwrap();

        let mut tampered = token.clone();
        tampered.insert(3, 'x');
        for bad in [tampered.as_str(), "garbage", "a.b", ""] {
            let err = PageRequest::parse(&SPEC, &codec(), &params(&[("cursor", bad)])).unwrap_err();
            assert_eq!(err, PaginationError::InvalidCursor, "{bad:?}");
        }

        let other = CursorCodec::new(b"another-secret");
        let err = PageRequest::parse(&SPEC, &other, &params(&[("cursor", &token)])).unwrap_err();
        assert_eq!(err, PaginationError::InvalidCursor);
    }

    #[test]
    fn a_cursor_cannot_be_replayed_with_a_different_sort_or_filter() {
        let items = rows(10);
        let req = PageRequest::parse(&SPEC, &codec(), &params(&[("limit", "2")])).unwrap();
        let token = paginate_slice(&items, &req, &codec(), position)
            .unwrap()
            .pagination
            .next_cursor
            .unwrap();

        let other_sort = PageRequest::parse(&SPEC, &codec(), &params(&[("cursor", &token), ("sort", "name")])).unwrap_err();
        let other_filter = PageRequest::parse(
            &SPEC,
            &codec(),
            &params(&[("cursor", &token), ("filter[status]", "active")]),
        )
        .unwrap_err();

        assert_eq!(other_sort, PaginationError::CursorMismatch);
        assert_eq!(other_filter, PaginationError::CursorMismatch);
    }

    #[test]
    fn sql_fragments_use_only_allowlisted_columns() {
        let items = rows(10);
        let req = PageRequest::parse(&SPEC, &codec(), &params(&[("limit", "2")])).unwrap();
        assert_eq!(req.order_by().as_deref(), Some("ORDER BY created_at DESC, id DESC"));
        assert!(req.keyset_predicate().is_none());

        let token = paginate_slice(&items, &req, &codec(), position).unwrap().pagination.next_cursor.unwrap();
        let next = PageRequest::parse(&SPEC, &codec(), &params(&[("cursor", &token)])).unwrap();
        let (sql, binds) = next.keyset_predicate().unwrap();
        assert_eq!(sql, "(created_at, id) < (?, ?)");
        assert_eq!(binds[1], "id008");

        let mut hostile = next.clone();
        hostile.sort.field = "created_at; DROP TABLE vaults".into();
        assert!(hostile.order_by().is_none());
        assert!(hostile.keyset_predicate().is_none());
    }

    #[test]
    fn existing_list_endpoints_declare_a_spec() {
        for spec in [VAULTS_LIST, MANAGERS_LIST, FEE_HISTORY] {
            assert!(spec.sortable.contains(&spec.default_sort), "{}", spec.name);
        }
    }
}

/// API-39: bounded property-based tests for the REST query-boundary surface.
///
/// The example-based `tests` module above pins known cases. These sweep the
/// space around them — arbitrary `limit` strings, unknown sort fields and
/// filter names, invalid identifiers and malformed cursor encodings — and
/// assert only two things: the parser never panics, and nothing outside an
/// allowlist is ever accepted or turned into SQL.
///
/// The case count is bounded and can be raised with `PROPTEST_CASES` (or by
/// building with `--features fuzz`), so a plain `cargo test` stays fast:
///
/// ```text
/// cargo test -p Perigee-core --lib boundary_
/// PROPTEST_CASES=2000 cargo test -p Perigee-core --lib boundary_
/// ```
///
/// A failure is reproducible: proptest writes the failing input to
/// `core/proptest-regressions/<module>.txt` and replays it before generating
/// new cases on the next run. Keep that file until the fix lands.
#[cfg(test)]
mod boundary_tests {
    use super::*;
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use base64::Engine;
    use proptest::prelude::*;

    const SPEC: EndpointSpec = EndpointSpec {
        name: "GET /boundary",
        sortable: &["created_at", "name"],
        default_sort: "created_at",
        default_direction: Direction::Desc,
        filterable: &["status"],
    };

    fn codec() -> CursorCodec {
        CursorCodec::new(b"boundary-secret")
    }

    /// `PROPTEST_CASES` wins (reproducible re-runs), then the `fuzz` feature,
    /// then a default small enough for an ordinary `cargo test`.
    fn boundary_cases() -> u32 {
        std::env::var("PROPTEST_CASES")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(if cfg!(feature = "fuzz") { 2_000 } else { 256 })
    }

    fn arb_text() -> impl Strategy<Value = String> {
        proptest::collection::vec(any::<char>(), 0..=24)
            .prop_map(|chars| chars.into_iter().collect())
    }

    fn one(name: &str, value: &str) -> Vec<(String, String)> {
        vec![(name.to_string(), value.to_string())]
    }

    /// A cursor produced by the real encoder, so the tampering tests start
    /// from a signature that genuinely verifies.
    fn sample_cursor() -> String {
        let items: Vec<(String, String)> = (0..6)
            .map(|i| (format!("2026-01-0{}", i / 2 + 1), format!("id{i:03}")))
            .collect();
        let request = PageRequest::parse(&SPEC, &codec(), &one("limit", "2")).unwrap();
        paginate_slice(&items, &request, &codec(), |row| row.clone())
            .unwrap()
            .pagination
            .next_cursor
            .unwrap()
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(boundary_cases()))]

        /// Any `limit` either fails with a limit error or lands in 1..=100.
        #[test]
        fn boundary_limit_never_passes_an_out_of_range_page(value in arb_text()) {
            match PageRequest::parse(&SPEC, &codec(), &one("limit", &value)) {
                Ok(request) => prop_assert!((1..=MAX_PAGE_SIZE).contains(&request.limit)),
                Err(error) => prop_assert!(matches!(
                    error,
                    PaginationError::InvalidLimit | PaginationError::LimitTooLarge
                )),
            }
        }

        /// `sort` accepts only allowlisted fields, and the leading `-` is the
        /// only thing that selects descending order.
        #[test]
        fn boundary_sort_accepts_only_allowlisted_identifiers(value in arb_text()) {
            match PageRequest::parse(&SPEC, &codec(), &one("sort", &value)) {
                Ok(request) => {
                    prop_assert!(SPEC.sortable.contains(&request.sort.field.as_str()));
                    let expected = if value.starts_with('-') {
                        Direction::Desc
                    } else {
                        Direction::Asc
                    };
                    prop_assert_eq!(request.sort.direction, expected);
                }
                Err(error) => prop_assert_eq!(error.code(), "invalid_sort"),
            }
        }

        /// Unknown filter names are rejected; allowlisted ones carry their
        /// value through untouched.
        #[test]
        fn boundary_filter_names_are_allowlisted(key in arb_text(), value in arb_text()) {
            let query = one(&format!("filter[{key}]"), &value);

            match PageRequest::parse(&SPEC, &codec(), &query) {
                Ok(request) => {
                    prop_assert!(SPEC.filterable.contains(&key.as_str()));
                    prop_assert_eq!(request.filters.get(&key), Some(&value));
                }
                Err(error) => {
                    prop_assert_eq!(error.code(), "invalid_filter");
                    prop_assert!(!SPEC.filterable.contains(&key.as_str()));
                }
            }
        }

        /// A cursor is opaque and signed: base64 that never came from the
        /// encoder must fail closed with `InvalidCursor`, never panic.
        #[test]
        fn boundary_malformed_cursor_encodings_fail_closed(
            body in proptest::collection::vec(any::<u8>(), 0..=96),
            tag in proptest::collection::vec(any::<u8>(), 0..=48),
        ) {
            let token = format!(
                "{}.{}",
                URL_SAFE_NO_PAD.encode(&body),
                URL_SAFE_NO_PAD.encode(&tag)
            );

            let error = PageRequest::parse(&SPEC, &codec(), &one("cursor", &token)).unwrap_err();
            prop_assert_eq!(error, PaginationError::InvalidCursor);
        }

        /// Arbitrary strings take the same path: no panic, no accidental
        /// acceptance.
        #[test]
        fn boundary_arbitrary_cursor_strings_fail_closed(token in arb_text()) {
            let error = PageRequest::parse(&SPEC, &codec(), &one("cursor", &token)).unwrap_err();
            prop_assert!(matches!(
                error,
                PaginationError::InvalidCursor | PaginationError::CursorMismatch
            ));
        }

        /// Changing a character of the signed body invalidates the signature.
        #[test]
        fn boundary_editing_a_signed_cursor_body_is_always_rejected(
            offset in any::<usize>(),
            replacement in proptest::sample::select(vec!['A', 'B', 'z', '0', '_', '-']),
        ) {
            let token = sample_cursor();
            let separator = token.find('.').unwrap();
            // The last body character may alias another encoding of the same
            // bytes, so only the interior of the body is swept.
            prop_assume!(separator > 1);

            let mut chars: Vec<char> = token.chars().collect();
            let index = offset % (separator - 1);
            prop_assume!(chars[index] != replacement);
            chars[index] = replacement;
            let mutated: String = chars.into_iter().collect();

            let error = PageRequest::parse(&SPEC, &codec(), &one("cursor", &mutated)).unwrap_err();
            prop_assert_eq!(error, PaginationError::InvalidCursor);
        }

        /// Whatever field a `PageRequest` carries, a SQL fragment is produced
        /// only for a plain identifier — and then it holds nothing else.
        #[test]
        fn boundary_identifiers_never_reach_sql_unescaped(field in arb_text()) {
            let mut request = PageRequest::parse(&SPEC, &codec(), &[]).unwrap();
            request.sort.field = field.clone();
            request.after = Some(Position {
                value: "v".to_string(),
                id: "i".to_string(),
            });

            match request.order_by() {
                Some(sql) => {
                    prop_assert!(is_identifier(&field));
                    prop_assert!(sql.starts_with("ORDER BY "));
                    prop_assert!(sql
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || " _,()<>?=".contains(c)));
                }
                None => prop_assert!(!is_identifier(&field)),
            }
            prop_assert_eq!(request.keyset_predicate().is_some(), is_identifier(&field));
        }
    }

    /// Exact outcomes at the numeric edges, independent of the RNG.
    #[test]
    fn boundary_limit_table_pins_exact_outcomes() {
        let max = usize::MAX.to_string();
        let cases: Vec<(&str, Option<usize>)> = vec![
            ("", None),
            ("0", None),
            ("00", None),
            ("-1", None),
            ("-100", None),
            ("+1", Some(1)),
            ("1", Some(1)),
            ("99", Some(99)),
            ("100", Some(100)),
            ("101", None),
            ("1000", None),
            ("1e2", None),
            ("0x64", None),
            (" 5", None),
            ("5 ", None),
            ("5\n", None),
            ("1.0", None),
            ("18446744073709551616", None),
            (max.as_str(), None),
        ];

        for (value, expected) in cases {
            let result = PageRequest::parse(&SPEC, &codec(), &one("limit", value));
            match expected {
                Some(limit) => assert_eq!(result.unwrap().limit, limit, "{value:?}"),
                None => assert!(result.is_err(), "{value:?} must be rejected"),
            }
        }

        assert_eq!(
            PageRequest::parse(&SPEC, &codec(), &one("limit", "101")).unwrap_err(),
            PaginationError::LimitTooLarge
        );
        assert_eq!(
            PageRequest::parse(&SPEC, &codec(), &one("limit", "1 ")).unwrap_err(),
            PaginationError::InvalidLimit
        );
    }

    /// The identifier allowlist is what stands between a sort field and SQL.
    #[test]
    fn boundary_identifier_table_separates_sql_names_from_everything_else() {
        for name in ["id", "created_at", "name1", "_", "a_b_c", "1"] {
            assert!(is_identifier(name), "{name:?} is a plain identifier");
        }

        for name in [
            "",
            " ",
            "name ",
            " name",
            "name;",
            "name; DROP TABLE vaults",
            "name--",
            "na me",
            "'name'",
            "\"name\"",
            "naïve",
            "(select 1)",
            "name\t",
            "name\n",
            "name\0",
        ] {
            assert!(!is_identifier(name), "{name:?} must not be an identifier");
        }
    }

    /// Encodings that are not canonical URL-safe base64, not two segments, or
    /// signed with anything else must all read as `InvalidCursor`.
    #[test]
    fn boundary_malformed_cursor_encodings_are_invalid_not_fatal() {
        let token = sample_cursor();
        let (body, tag) = token.split_once('.').unwrap();

        let malformed = [
            String::new(),
            "garbage".to_string(),
            "a.b".to_string(),
            "..".to_string(),
            "=".to_string(),
            format!("{body}.{tag}."),
            format!("{body}..{tag}"),
            body.to_string(),
            format!(".{tag}"),
            format!("{body}."),
            format!("{body}={tag}"),
            format!("{body}+{tag}"),
            format!("{body}/{tag}"),
            format!("{body} é {tag}"),
            format!("{body}.{}", "A".repeat(43)),
            format!("{}.{tag}", "A".repeat(16)),
        ];

        for bad in malformed {
            let error = PageRequest::parse(&SPEC, &codec(), &one("cursor", &bad)).unwrap_err();
            assert_eq!(error, PaginationError::InvalidCursor, "{bad:?}");
        }
    }

    /// Parameters outside the contract are ignored, not errors — including
    /// near-misses of the `filter[...]` and `limit` spellings.
    #[test]
    fn boundary_unknown_query_parameters_are_ignored_not_errors() {
        let ignored = [
            ("unknown", "x"),
            ("filter", "status=active"),
            ("filters[status]", "active"),
            ("Filter[status]", "active"),
            ("limit[]", "10"),
            ("LIMIT", "10"),
            ("sort_by", "name"),
        ];
        let query: Vec<(String, String)> = ignored
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect();

        let request = PageRequest::parse(&SPEC, &codec(), &query).unwrap();
        assert_eq!(request.limit, DEFAULT_PAGE_SIZE);
        assert_eq!(request.sort.field, SPEC.default_sort);
        assert!(request.filters.is_empty());
        assert!(request.after.is_none());
        assert!(!request.include_total);
    }

    #[test]
    fn boundary_include_total_is_only_the_literal_true() {
        assert!(
            PageRequest::parse(&SPEC, &codec(), &one("include_total", "true"))
                .unwrap()
                .include_total
        );

        for value in ["", "false", "True", "TRUE", "1", "yes", " true"] {
            assert!(
                !PageRequest::parse(&SPEC, &codec(), &one("include_total", value))
                    .unwrap()
                    .include_total,
                "{value:?}"
            );
        }
    }
}

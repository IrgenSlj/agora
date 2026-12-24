//! Sums over one agent session, for `agora sessions`.

use agora_source::sessions::Session;

/// Requests, tokens sent in and tokens that came out, over all of a session's models.
pub fn totals(s: &Session) -> (u64, u64, u64) {
    s.groups.iter().fold((0, 0, 0), |(r, i, o), g| {
        (
            r + g.requests,
            i + g.input + g.cache_read + g.cache_write,
            o + g.output,
        )
    })
}

/// The bytes of tool text by kind, the largest first, each with its share of the whole; and the
/// whole. Kinds that are equal go by name.
pub fn tool_shares(s: &Session) -> (u64, Vec<(&str, f64)>) {
    let total: u64 = s.tool_output_bytes.values().sum();
    let mut kinds: Vec<_> = s.tool_output_bytes.iter().collect();
    kinds.sort_by_key(|(_, bytes)| std::cmp::Reverse(**bytes));
    let share = |bytes: u64| bytes as f64 * 100.0 / total.max(1) as f64;
    let shares = kinds.into_iter().map(|(k, b)| (&**k, share(*b))).collect();
    (total, shares)
}

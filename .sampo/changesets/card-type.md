---
cargo/spotlab-range: minor
---

Add a `Card` type with `Rank` and `Suit` enums. A card token is exactly two case-sensitive characters (`Ah`, `Td`), read by `FromStr` and written by `Display`, and `Card::index()` gives a dense `0..52` index. `parse_cards` reads a bounded run of card tokens such as a board, allowing whitespace between tokens. Card, hand and board parses share one `CardParseError` (`Length`, `Rank`, `Suit`, `Duplicate`).

**Breaking:** `Hand` now holds two `Card`s instead of a string and is `Copy`.

- `Hand::cards()` returns the two cards, and `Hand::try_from([Card; 2])` builds a hand from them in either order.
- `Hand::parse` returns `CardParseError` and rejects a hand that names one card twice (`AsAs`). `Range::parse` rejects such a hand too.
- `Hand::canonicalize` is removed. `Hand::parse` already accepts either card order.
- `Hand::as_str`, `Hand::into_inner` and the `str` conversions and comparisons are removed. Use `Display` (`to_string()`) instead.
- `Range::hand_frequency` takes `&Hand` instead of `&str`.

The serialized form of `Hand` and the output of `Range::canonical_weights` are unchanged.

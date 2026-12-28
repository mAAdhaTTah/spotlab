# spotlab-range

## 0.4.0 — 2026-12-28

### Minor changes

- [508bd64](https://github.com/mAAdhaTTah/spotlab/commit/508bd64a696a1dfea6f47fe359972408b4fd69b5) Add a `Card` type with `Rank` and `Suit` enums. A card token is exactly two case-sensitive characters (`Ah`, `Td`), read by `FromStr` and written by `Display`, and `Card::index()` gives a dense `0..52` index. `parse_cards` reads a bounded run of card tokens such as a board, allowing whitespace between tokens. Card, hand and board parses share one `CardParseError` (`Length`, `Rank`, `Suit`, `Duplicate`).
  
  **Breaking:** `Hand` now holds two `Card`s instead of a string and is `Copy`.
  
  - `Hand::cards()` returns the two cards, and `Hand::try_from([Card; 2])` builds a hand from them in either order.
  - `Hand::parse` returns `CardParseError` and rejects a hand that names one card twice (`AsAs`). `Range::parse` rejects such a hand too.
  - `Hand::canonicalize` is removed. `Hand::parse` already accepts either card order.
  - `Hand::as_str`, `Hand::into_inner` and the `str` conversions and comparisons are removed. Use `Display` (`to_string()`) instead.
  - `Range::hand_frequency` takes `&Hand` instead of `&str`.
  
  The serialized form of `Hand` and the output of `Range::canonical_weights` are unchanged.

## 0.3.1 — 2026-12-01

### Patch changes

- [ffb0689](https://github.com/mAAdhaTTah/spotlab/commit/ffb0689502aba48de214d8441381eddac3f0dfce) Update Rust crate `specta` from `=2.0.0-rc.25` to `=2.0.0-rc.27` and Rust crate `specta-typescript` from `=0.0.12` to `=0.0.14`.
- [b984571](https://github.com/mAAdhaTTah/spotlab/commit/b98457177a509d1bc57a2a881ed1e241d7177a12) Declare a minimum supported Rust version (MSRV) of 1.93 via `rust-version`, covering every feature. Cargo now reports a clear error on older toolchains instead of failing partway through the build.
- [280d566](https://github.com/mAAdhaTTah/spotlab/commit/280d566a0468e9a9cc478072c8447174b3c6ac89) Update Rust crate `specta` from `=2.0.0-rc.27` to `=2.0.0-rc.28` and Rust crate `specta-typescript` from `=0.0.14` to `=0.0.15`.

## 0.3.0 — 2026-10-17

### Minor changes

- [e5c307c](https://github.com/mAAdhaTTah/spotlab/commit/e5c307c806aae67c338a25a92c353f9571c822f9) Add `Range::from_combo_weights`, which expands per-combo weights to every hand of each combo. It is the inverse of `to_combo_weights` and rejects unknown combos and out-of-range weights.

## 0.2.0 — 2026-10-16

### Minor changes

- [7b012a8](https://github.com/mAAdhaTTah/spotlab/commit/7b012a8b9c4831c4f89e274dd9716c40613f2c35) Parse range shorthand and render back to it. `22+` (pairs up to `AA`), `A2s+` / `KTo+` / `QJ+` (kicker up to just below the high card) and `TT-77` / `A5s-A2s` (inclusive runs, either order) now parse, with a trailing `:weight` applying to every covered combo. `Display` now compacts contiguous same-weight runs within a family to `X+` / `HI-LO` (e.g. `AA,KK,QQ` renders `QQ+`; the full range renders as 25 tokens), so rendered strings change for ranges that contain such runs.

## 0.1.0 — 2026-10-16

Initial release. A poker range-string parser and serializer: `Range::parse` and `Display` for weighted combo and hand tokens (`QQ`, `AKs:0.5`, `AsKd`), the canonical `Hand` token type, per-combo weight collapse (`to_combo_weights`), and comparison helpers for weighted ranges.

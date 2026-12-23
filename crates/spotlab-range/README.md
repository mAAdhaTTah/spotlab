# spotlab-range

A poker range-string parser and serializer: the combo/hand grammar (`AKs`,
`AKo:0.5`, `AsKd`, suitless `AK`, shorthand `22+` / `TT-77`), canonical hand tokens, and weighted-range
arithmetic (reach/oversubscription checks, combo collapse).

Parsing and canonical rendering round-trip, so a range read from a file, a
database column, or a text field comes back out in a stable, comparable form.

Target-agnostic: builds for native targets and `wasm32-unknown-unknown` with
no `wasm-bindgen` dependency (see the sibling `spotlab-range-wasm` crate for
the wasm-bindgen shim consumed by the `@spotlab/range` npm package).

## Grammar

A range is a comma- or whitespace-separated list of tokens, each with an
optional `:weight` in `[0, 1]` (default `1`):

| Token                       | Covers                                     |
| --------------------------- | ------------------------------------------ |
| `AsKd`                      | that one hand                              |
| `QQ`, `AKs`, `AKo`          | every hand of the combo                    |
| `AK`                        | `AKs` and `AKo`                            |
| `22+`                       | `22` up to `AA`                            |
| `A2s+`, `KTo+`, `QJ+`       | the kicker up to just below the high card  |
| `TT-77`, `A5s-A2s`, `J9-J7` | the inclusive run, written in either order |

A `:weight` on a shorthand token applies to every combo it covers. A `-` run
must stay within one family: two pairs, or one high card at one suitedness.

Rendering is canonical. A combo with every hand at one weight renders as its
combo token, and a contiguous run of such combos at one weight renders as
shorthand: `X+` when it reaches the top (`QQ+`, `AJs+`), `HI-LO` otherwise
(`TT-77`). Suited and offsuit runs render separately (`AQs+,AQo+`, never
`AQ+`). Anything else falls back to per-hand tokens.

## Cards and hands

`Card` pairs a `Rank` (`2`–`9`, `T`, `J`, `Q`, `K`, `A`) with a `Suit`
(`c`, `d`, `h`, `s`). Its token is exactly two case-sensitive characters (`Ah`,
`Td`; never `10`), read by `FromStr` and written by `Display`. `parse_cards`
reads a run of card tokens, such as a board, with a bounded count, whitespace
allowed between tokens, and duplicates rejected.

`Hand` is two distinct cards in canonical order (higher rank first; for a pair,
lower suit first), so `AsAh` and `AhAs` are the same hand. Convert between the
two with `Hand::cards()` and `Hand::try_from([Card; 2])`. Card, hand and board
parses share one `CardParseError`.

## Features

- `serde` (default) — `Serialize`/`Deserialize` on the wire types
  (`HandFrequency`, `Hand`, `Card`, `RangeParseError`). This is the crate's validation
  boundary for foreign data: frequencies are checked against `[0, 1]` on the
  way in, so a deserialized range is valid by construction.
- `specta` — `specta::Type` impls for TypeScript binding generation. Off by
  default, because it pins a pre-release `specta` version; only consumers
  generating TypeScript bindings should pay that cost.

## License

MIT — see `LICENSE`.

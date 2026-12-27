use pretty_assertions::assert_eq;
use rstest::rstest;

use std::collections::HashSet;

use super::{
    parse_cards, Card, CardParseError, Hand, HandFrequency, Range, RangeParseError, Rank, Suit,
    COMBOS, RANKS, SUITS, WEIGHT_TOLERANCE,
};

/// A hand from a known-good token, in either card order.
fn h(token: &str) -> Hand {
    Hand::parse(token).unwrap_or_else(|err| panic!("{token} should parse: {err}"))
}

fn hf(hand: &str, frequency: f64) -> HandFrequency {
    HandFrequency {
        hand: h(hand),
        frequency,
    }
}

// #558: a suitless combo (`AK`) in an otherwise full range expands to both its suited and
// offsuit hands rather than being dropped.
#[rstest]
fn suitless_combo_in_full_range_is_not_dropped() {
    let range = "AA,KK,QQ,JJ,TT,99,88:0.5,AK,AQ,AJs,ATs,A9s,A5s,A4s,KQs,KQo:0.5,KJs,KTs,QJs,QTs:0.5,76s:0.25,65s:0.25,54s:0.25";
    let parsed = Range::parse(range).unwrap();
    assert_eq!(
        parsed.hand_frequency(&h("AhKh")),
        1.0,
        "AK suited should be in range"
    );
    assert_eq!(
        parsed.hand_frequency(&h("AhKd")),
        1.0,
        "AK offsuit should be in range"
    );
    assert_eq!(
        parsed.hand_frequency(&h("AhQh")),
        1.0,
        "AQ suited should be in range"
    );
    assert_eq!(
        parsed.hand_frequency(&h("AhQd")),
        1.0,
        "AQ offsuit should be in range"
    );
}

#[rstest]
// A combo token expands to its concrete hands; each expanded hand carries the combo weight.
#[case::suited("AKs:0.5", "AhKh", 0.5)]
#[case::offsuit("AKo", "AhKd", 1.0)]
#[case::pair("QQ:0.25", "QdQh", 0.25)]
// A suit-specific hand token maps to exactly that one hand.
#[case::hand_token("AsKh:0.75", "AsKh", 0.75)]
// The other hands of the combo are NOT pulled in by a bare hand token.
#[case::hand_token_sibling_absent("AsKh:0.75", "AhKh", 0.0)]
// A hand of a combo not in the range is absent.
#[case::absent("AKs", "AhKd", 0.0)]
#[case::absent_from_empty("", "AhKh", 0.0)]
// A suitless combo token expands to both its suited and offsuit hands.
#[case::suitless_suited("AK", "AhKh", 1.0)]
#[case::suitless_offsuit("AK", "AhKd", 1.0)]
// An explicit `:0` entry is dropped at parse time, so it reads back as absent.
#[case::zero_frequency_dropped("AKs:0", "AhKh", 0.0)]
fn parse_resolves_hand_frequency(#[case] range: &str, #[case] hand: &str, #[case] expected: f64) {
    assert_eq!(
        Range::parse(range).unwrap().hand_frequency(&h(hand)),
        expected
    );
}

#[rstest]
#[case::trailing_comma("AA,")]
#[case::leading_comma(",AA")]
#[case::surrounding_whitespace("  AA  ")]
fn parse_tolerates_surrounding_separators(#[case] range: &str) {
    // `AA` expands to its 6 canonical pair hands; `AdAh` is one of them.
    assert_eq!(Range::parse(range).unwrap().hand_frequency(&h("AdAh")), 1.0);
}

#[rstest]
// A combo with no recognizable structure leaves unconsumed input.
#[case::not_a_combo("not-a-combo")]
// A `:` with no frequency digits: `frequency_text` requires `digit1`, so the `:` is
// left unconsumed and the whole parse fails rather than defaulting the combo to 1.0.
#[case::trailing_colon("AKs:")]
// Non-numeric frequency text after `:` likewise fails and is left unconsumed.
#[case::non_numeric_frequency("AKs:abc")]
fn parse_errors_on_malformed_input(#[case] range: &str) {
    assert!(Range::parse(range).is_err());
}

// Every construction path enforces `frequency ∈ [0, 1]`; `Range::parse` is no exception, even
// though the grammar itself happily accepts `AKs:5` (unsigned `frequency_text` has no upper
// bound). Before this contract was unified, this silently produced an out-of-contract
// `HandFrequency { frequency: 5.0 }` on the wire.
#[rstest]
fn parse_rejects_out_of_range_frequency() {
    let err = Range::parse("AKs:5").expect_err("5.0 is outside [0, 1]");
    assert!(matches!(
        err,
        RangeParseError::FrequencyOutOfRange { combo, frequency }
            if combo == "AKs" && frequency == 5.0
    ));
}

// (a) Shared-weight round-trip: a combo whose hands are all present at one weight re-emits
// the combo token string identically.
#[rstest]
#[case::weighted_and_bare("AKs:0.5,QQ", "AKs:0.5,QQ")]
#[case::bare_combo("QQ", "QQ")]
#[case::suitless_expands_to_two_combos("AK", "AKs,AKo")]
// A full 12-hand offsuit combo round-trips as a single collapsed token, mirroring the
// suited (4-hand) and pair (6-hand) cases above.
#[case::offsuit_full("AKo:0.5", "AKo:0.5")]
// Intentional normalization: an explicit `:1` is canonicalized away to a bare combo.
#[case::explicit_weight_one_normalizes_to_bare("QQ:1", "QQ")]
#[case::multiple_combos("AKs:0.75,QQ:1,JJ:0.5", "AKs:0.75,QQ,JJ:0.5")]
// A 0% entry is not in the range: an explicit `:0` is dropped, not rendered.
#[case::zero_frequency_dropped("AKs:0", "")]
#[case::zero_frequency_among_others("AA:0,KK:1", "KK")]
#[case::empty("", "")]
#[case::whitespace_only("   ", "")]
fn shared_weight_round_trips_to_combo_tokens(#[case] input: &str, #[case] expected: &str) {
    assert_eq!(Range::parse(input).unwrap().to_string(), expected);
}

// (b) Divergent round-trip: two hands of one combo at different weights render as per-hand
// tokens, and re-parsing that string yields the identical `Range`.
#[rstest]
fn divergent_weights_emit_per_hand_tokens_and_round_trip() {
    let range = Range::from_hand_frequencies(vec![hf("AhKh", 0.5), hf("AsKs", 0.25)]);
    let rendered = range.to_string();
    assert_eq!(rendered, "AhKh:0.5,AsKs:0.25");
    assert_eq!(Range::parse(&rendered).unwrap(), range);
}

// (c) Partial-combo presence: only some hands of a combo are present, so the combo cannot be
// collapsed and each present hand is emitted as its own token.
#[rstest]
fn partial_combo_emits_per_hand_tokens() {
    // `hf` canonicalizes each token (`QhQd` → the lowest-suit-first `QdQh`).
    let range = Range::from_hand_frequencies(vec![hf("QhQd", 1.0), hf("QhQs", 1.0)]);
    let rendered = range.to_string();
    assert_eq!(rendered, "QdQh,QhQs");
    assert_eq!(Range::parse(&rendered).unwrap(), range);
}

// A range string mixing a fully-collapsible combo (`QQ`) with a combo whose hands carry
// divergent per-hand weights (`AhKh:0.5,AsKs:0.25`) round-trips: the collapsed combo stays a
// single token, and the divergent combo's hands stay per-hand tokens, both in one string.
#[rstest]
fn mixed_collapsed_combo_and_per_hand_fallback_round_trips() {
    let range = Range::parse("QQ,AhKh:0.5,AsKs:0.25").unwrap();
    let rendered = range.to_string();
    assert_eq!(rendered, "QQ,AhKh:0.5,AsKs:0.25");
    assert_eq!(Range::parse(&rendered).unwrap(), range);
}

// A range string mixing a collapsible combo token (`QQ`) with an unrelated suit-specific hand
// token (`AsKh:0.75`, the sole present hand of the otherwise-absent `AKo` combo) parses and
// re-serializes identically: `QQ` stays collapsed, `AsKh` stays a per-hand token since the rest
// of its combo is absent.
#[rstest]
fn combo_token_mixed_with_suit_specific_hand_token_round_trips() {
    let range = Range::parse("QQ,AsKh:0.75").unwrap();
    let rendered = range.to_string();
    assert_eq!(rendered, "QQ,AsKh:0.75");
    assert_eq!(Range::parse(&rendered).unwrap(), range);
    assert_eq!(range.hand_frequency(&h("QhQs")), 1.0);
    assert_eq!(range.hand_frequency(&h("AsKh")), 0.75);
    assert_eq!(range.hand_frequency(&h("AhKh")), 0.0);
}

#[rstest]
#[case::weighted_combos("AKs:0.75,QQ:1,JJ:0.5")]
#[case::space_separated("AKs:0.75 QQ:1 JJ:0.5")]
#[case::bare_combos("AA,KK,QQ")]
#[case::zero_frequency_dropped("AKs:0")]
#[case::empty("")]
#[case::whitespace_only("   ")]
fn parse_and_render_round_trip_idempotently(#[case] input: &str) {
    let once = Range::parse(input).unwrap().to_string();
    let twice = Range::parse(&once).unwrap().to_string();
    assert_eq!(once, twice);
}

// `Range`'s `Display` impl renders the canonical range string directly (weighted combo kept
// weighted, bare combo collapsed) — the single rendering path now that no inherent stringify
// method exists.
#[rstest]
fn display_renders_canonical_range_string() {
    let range = Range::parse("AKs:0.5,QQ").unwrap();
    assert_eq!(range.to_string(), "AKs:0.5,QQ");
}

#[rstest]
#[case::empty("")]
#[case::whitespace_only("   ")]
fn parse_empty_input_round_trips_to_empty(#[case] input: &str) {
    let parsed = Range::parse(input).expect("empty input parses to an empty range");
    assert_eq!(parsed.to_hand_frequencies().len(), 0);
    assert_eq!(parsed.to_string(), "");
}

#[rstest]
fn empty_constructor_serializes_to_empty_string() {
    assert_eq!(Range::default().to_string(), "");
    assert!(Range::default().is_empty());
}

// `Hand::parse` canonicalizes either card order: the higher rank first, and for a pair the lower
// suit first. The solver's `show_hand_order` lists a pair highest-suit-first (`2d2c`), so its
// labels parse to the same key `Range::parse` produces.
#[rstest]
#[case::pair_reversed("2d2c", "2c2d")]
#[case::pair_reversed_high("AsAh", "AhAs")]
#[case::pair_reversed_mid("AhAd", "AdAh")]
#[case::suited_unchanged("3c2c", "3c2c")]
#[case::suited_reversed("2c3c", "3c2c")]
#[case::offsuit_unchanged("AsKh", "AsKh")]
#[case::offsuit_reversed("KhAs", "AsKh")]
fn hand_parse_canonicalizes(#[case] input: &str, #[case] expected: &str) {
    assert_eq!(h(input).to_string(), expected);
}

#[rstest]
#[case::not_a_hand("ZZZZ", CardParseError::Rank("Z".into()))]
#[case::bad_suit("AxKd", CardParseError::Suit("x".into()))]
#[case::too_short("AK", CardParseError::Suit("K".into()))]
#[case::one_card("As", CardParseError::Length("As".into()))]
#[case::over_long("AsKhQd", CardParseError::Length("AsKhQd".into()))]
#[case::spaced("As Kh", CardParseError::Rank(" ".into()))]
#[case::empty("", CardParseError::Length("".into()))]
#[case::duplicate("AsAs", CardParseError::Duplicate("As".into()))]
fn hand_parse_rejects_malformed(#[case] input: &str, #[case] expected: CardParseError) {
    assert_eq!(Hand::parse(input), Err(expected));
}

#[rstest]
#[case("AhKd", ["Ah", "Kd"])]
#[case("KdAh", ["Ah", "Kd"])]
#[case("AsAh", ["Ah", "As"])]
#[case("2c3d", ["3d", "2c"])]
fn hand_cards_are_in_canonical_order(#[case] token: &str, #[case] expected: [&str; 2]) {
    assert_eq!(h(token).cards().map(|card| card.to_string()), expected);
}

#[rstest]
fn hand_round_trips_through_its_cards() {
    for combo in COMBOS {
        for hand in Hand::from_combo(combo) {
            let cards: [Card; 2] = hand.into();
            assert_eq!(Hand::try_from(cards), Ok(hand));
            assert_eq!(Hand::try_from([cards[1], cards[0]]), Ok(hand));
            assert_eq!(h(&hand.to_string()), hand);
            assert_eq!(hand.to_combo(), combo);
        }
    }
}

#[rstest]
fn hand_from_cards_rejects_a_duplicate() {
    let ace = Card::new(Rank::Ace, Suit::Spades);
    assert_eq!(
        Hand::try_from([ace, ace]),
        Err(CardParseError::Duplicate("As".into()))
    );
}

#[rstest]
fn range_parse_rejects_a_duplicate_card_hand() {
    assert!(matches!(
        Range::parse("AsAs"),
        Err(RangeParseError::Invalid(_))
    ));
}

#[rstest]
#[case("2c")]
#[case("Td")]
#[case("Ah")]
#[case("Ks")]
#[case("9s")]
fn card_round_trips(#[case] source: &str) {
    let card: Card = source.parse().expect("card should parse");
    assert_eq!(card.to_string(), source);
}

#[rstest]
fn card_exposes_rank_suit_and_index() {
    let card: Card = "Th".parse().unwrap();
    assert_eq!(card.rank(), Rank::Ten);
    assert_eq!(card.suit(), Suit::Hearts);
    assert_eq!(card.rank().index(), 8);
    assert_eq!(card.index(), 8 * 4 + 2);
}

#[rstest]
fn card_index_is_dense_and_unique() {
    let mut indices: Vec<u8> = Rank::ALL
        .iter()
        .flat_map(|&rank| {
            Suit::ALL
                .iter()
                .map(move |&suit| Card::new(rank, suit).index())
        })
        .collect();
    indices.sort_unstable();
    assert_eq!(indices, (0..52).collect::<Vec<u8>>());
}

#[rstest]
fn rank_and_suit_agree_with_the_char_constants() {
    for (index, rank) in Rank::ALL.iter().enumerate() {
        assert_eq!(rank.index(), index);
        assert_eq!(rank.as_char(), RANKS[index]);
        assert_eq!(Rank::try_from(RANKS[index]), Ok(*rank));
        assert_eq!(rank.to_string(), RANKS[index].to_string());
    }
    for (index, suit) in Suit::ALL.iter().enumerate() {
        assert_eq!(suit.index(), index);
        assert_eq!(suit.as_char(), SUITS[index]);
        assert_eq!(Suit::try_from(SUITS[index]), Ok(*suit));
        assert_eq!(suit.to_string(), SUITS[index].to_string());
    }
    assert_eq!(Rank::try_from('t'), Err(CardParseError::Rank("t".into())));
    assert_eq!(Suit::try_from('H'), Err(CardParseError::Suit("H".into())));
}

#[rstest]
fn card_orders_by_rank_then_suit() {
    let card = |token: &str| token.parse::<Card>().unwrap();
    assert!(card("As") > card("Kc"));
    assert!(card("Ah") > card("Ad"));
    assert!(card("2s") < card("3c"));
}

#[rstest]
#[case("ac", CardParseError::Rank("a".to_string()))]
#[case("tc", CardParseError::Rank("t".to_string()))]
#[case("1c", CardParseError::Rank("1".to_string()))]
#[case("AH", CardParseError::Suit("H".to_string()))]
#[case("Ax", CardParseError::Suit("x".to_string()))]
#[case("10c", CardParseError::Rank("1".to_string()))]
#[case("", CardParseError::Length(String::new()))]
#[case("A", CardParseError::Length("A".to_string()))]
#[case("Ahh", CardParseError::Length("Ahh".to_string()))]
#[case(" Ah", CardParseError::Rank(" ".to_string()))]
#[case("Ah ", CardParseError::Length("Ah ".to_string()))]
#[case("A\u{e9}", CardParseError::Suit("\u{e9}".to_string()))]
fn card_rejects_malformed(#[case] source: &str, #[case] expected: CardParseError) {
    assert_eq!(source.parse::<Card>(), Err(expected));
}

#[rstest]
fn parse_cards_reads_three_to_five_cards() {
    let cards = parse_cards("2c3d4h9s", 3..=5).unwrap();
    assert_eq!(
        cards.iter().map(Card::to_string).collect::<Vec<_>>(),
        ["2c", "3d", "4h", "9s"]
    );
    assert_eq!(
        parse_cards("2c3d", 3..=5),
        Err(CardParseError::Length("2c3d".into()))
    );
    assert_eq!(
        parse_cards("2c3d4h9sKdAh", 3..=5),
        Err(CardParseError::Length("2c3d4h9sKdAh".into()))
    );
}

#[rstest]
#[case::spaced("As 5s 5d", Ok(3))]
#[case::padded(" As5s5d ", Ok(3))]
#[case::split_token("A s5s5d", Err(CardParseError::Suit(" ".into())))]
#[case::bad_suit_mid_board("2z3d4h", Err(CardParseError::Suit("z".into())))]
#[case::duplicate("2c3d2c", Err(CardParseError::Duplicate("2c".into())))]
fn parse_cards_whitespace_and_errors(
    #[case] input: &str,
    #[case] expected: Result<usize, CardParseError>,
) {
    assert_eq!(parse_cards(input, 3..=3).map(|cards| cards.len()), expected);
}

#[cfg(feature = "serde")]
#[rstest]
fn card_and_hand_serialize_as_tokens() {
    let card: Card = "Td".parse().unwrap();
    assert_eq!(serde_json::to_string(&card).unwrap(), "\"Td\"");
    assert_eq!(serde_json::from_str::<Card>("\"Td\"").unwrap(), card);
    assert!(serde_json::from_str::<Card>("\"10d\"").is_err());

    assert_eq!(serde_json::to_string(&h("AsAh")).unwrap(), "\"AhAs\"");
    assert_eq!(serde_json::from_str::<Hand>("\"AsAh\"").unwrap(), h("AhAs"));
    assert!(serde_json::from_str::<Hand>("\"AsAs\"").is_err());
}

// `canonical_weights` sorts by token text, keeping its output unchanged from the string-backed
// `Hand`. Card order would put `TdTh` before `AhKh` (a ten is lower than an ace); text order
// puts digits and `A` before `T`.
#[rstest]
fn canonical_weights_sorts_by_token_text() {
    let range = Range::parse("2c2d, AsKs:0.5, AhKh, TdTh").unwrap();
    assert_eq!(
        range.canonical_weights(),
        "2c2d:1.000000,AhKh:1.000000,AsKs:0.500000,TdTh:1.000000"
    );
}

#[rstest]
fn from_hand_frequencies_drops_non_positive() {
    let range = Range::from_hand_frequencies(vec![
        hf("AhKh", 0.4),
        hf("AsKs", 0.0),
        hf("QdQh", -0.1),
        hf("JdJh", 0.6),
    ]);
    assert_eq!(range.hand_frequency(&h("AhKh")), 0.4);
    assert_eq!(range.hand_frequency(&h("AsKs")), 0.0);
    assert_eq!(range.hand_frequency(&h("QdQh")), 0.0);
    assert_eq!(range.hand_frequency(&h("JdJh")), 0.6);
    assert!(!range.is_empty());
    assert!(Range::from_hand_frequencies(Vec::<HandFrequency>::new()).is_empty());
}

#[rstest]
fn to_hand_frequencies_preserves_insertion_order() {
    let range = Range::from_hand_frequencies(vec![hf("AhKh", 0.5), hf("QdQh", 1.0)]);
    let pairs: Vec<(String, f64)> = range
        .to_hand_frequencies()
        .into_iter()
        .map(|hf| (hf.hand.to_string(), hf.frequency))
        .collect();
    assert_eq!(
        pairs,
        vec![("AhKh".to_string(), 0.5), ("QdQh".to_string(), 1.0)]
    );
}

#[rstest]
fn from_hand_frequencies_drops_zero_frequency_hands() {
    let range = Range::from_hand_frequencies(vec![hf("AhKh", 0.5), hf("AsKs", 0.0)]);
    assert_eq!(range.hand_frequency(&h("AhKh")), 0.5);
    // A 0% hand is dropped, not stored.
    assert_eq!(range.hand_frequency(&h("AsKs")), 0.0);
    assert_eq!(range.to_hand_frequencies().len(), 1);
}

// Frequency validation lives on `HandFrequency`, the valid-by-construction currency `Range` is
// built from — not on the (now infallible) `Range::from_hand_frequencies`.
#[rstest]
fn hand_frequency_try_from_rejects_out_of_range_frequency() {
    let err = HandFrequency::try_from((h("AhKh"), 1.5))
        .expect_err("out-of-range frequency must be rejected");
    assert!(matches!(err, RangeParseError::FrequencyOutOfRange { .. }));
}

#[rstest]
fn from_hand_frequencies_accepts_full_combo_expansion() {
    // Supplying the canonical full-hand expansion of `AKs:0.5,QQ` (4 suited + 6 pair hands)
    // through the hand-level write boundary reconstructs the equivalent range, which collapses
    // back to the combo tokens.
    let hands = Range::parse("AKs:0.5,QQ").unwrap().to_hand_frequencies();
    let range = Range::from_hand_frequencies(hands);
    assert_eq!(range.to_hand_frequencies().len(), 10);
    assert_eq!(range.hand_frequency(&h("AhKh")), 0.5);
    assert_eq!(range.hand_frequency(&h("QhQs")), 1.0);
    assert_eq!(range.to_string(), "AKs:0.5,QQ");
}

#[rstest]
fn from_hand_frequencies_drops_zero_expansion() {
    // The full expansion of a combo supplied at 0.0 drops entirely, leaving only KK.
    let mut hands = Range::parse("AKs").unwrap().to_hand_frequencies();
    for hand in &mut hands {
        hand.frequency = 0.0;
    }
    hands.extend(Range::parse("KK").unwrap().to_hand_frequencies());
    let dropped = Range::from_hand_frequencies(hands);
    assert_eq!(dropped.to_string(), "KK");
}

#[rstest]
fn full_has_every_hand_at_weight_one() {
    let deck = Range::full();
    let hands = deck.to_hand_frequencies();

    assert_eq!(hands.len(), 1326);
    assert!(hands.iter().all(|hf| hf.frequency == 1.0));
    assert_eq!(deck.hand_frequency(&h("AhKh")), 1.0);
    assert_eq!(deck.hand_frequency(&h("AhKd")), 1.0);
    assert_eq!(deck.hand_frequency(&h("2c2d")), 1.0);
}

#[rstest]
fn full_round_trips_through_display_and_parse() {
    let deck = Range::full();
    let reparsed = Range::parse(&deck.to_string()).expect("full deck re-parses");

    assert_eq!(reparsed, deck);
}

#[rstest]
fn full_renders_every_family_as_one_bare_shorthand_token() {
    let rendered = Range::full().to_string();
    let tokens: Vec<&str> = rendered.split(',').collect();

    // `22+`, then a suited and an offsuit token for each of the 12 non-deuce high cards.
    assert_eq!(tokens.len(), 1 + 12 * 2);
    assert!(
        tokens.iter().all(|token| !token.contains(':')),
        "a weight-1 entry renders bare"
    );
    assert!(tokens.contains(&"22+"));
    assert!(tokens.contains(&"A2s+"));
    // A one-combo family stays a plain combo token.
    assert!(tokens.contains(&"32o"));
}

// `RANKS`' ascending order is part of the crate's public contract — index equals rank
// strength — rather than an implementation detail.
#[rstest]
fn ranks_is_ascending_two_to_ace() {
    assert_eq!(RANKS[0], '2');
    assert_eq!(RANKS[12], 'A');
}

#[rstest]
fn first_divergence_is_none_when_parts_sum_to_the_receiver() {
    let reach = Range::parse("AKs:0.5").expect("parse");
    let a = Range::parse("AKs:0.3").expect("parse");
    let b = Range::parse("AKs:0.2").expect("parse");

    assert!(reach.first_divergence([&a, &b], 1e-6).is_none());
}

#[rstest]
fn first_divergence_reports_an_over_assigned_hand() {
    let reach = Range::parse("AKs:0.5").expect("parse");
    let part = Range::parse("AKs:0.9").expect("parse");

    let divergence = reach.first_divergence([&part], 1e-6).expect("divergence");
    assert_eq!(divergence.hand, h("AcKc"));
    assert_eq!(divergence.available, 0.5);
    assert_eq!(divergence.assigned, 0.9);
}

#[rstest]
fn first_divergence_reports_an_under_assigned_hand() {
    let reach = Range::parse("AKs:0.5").expect("parse");
    let part = Range::parse("AKs:0.2").expect("parse");

    let divergence = reach.first_divergence([&part], 1e-6).expect("divergence");
    assert_eq!(divergence.available, 0.5);
    assert_eq!(divergence.assigned, 0.2);
}

#[rstest]
fn first_divergence_reports_a_hand_absent_from_the_receiver() {
    let reach = Range::parse("AKs:0.5").expect("parse");
    let part = Range::parse("AKs:0.5,QQ:0.3").expect("parse");

    let divergence = reach.first_divergence([&part], 1e-6).expect("divergence");
    assert_eq!(divergence.available, 0.0);
    assert_eq!(divergence.assigned, 0.3);
    assert_eq!(divergence.hand.to_combo(), "QQ");
}

#[rstest]
fn first_divergence_respects_tolerance() {
    let reach = Range::parse("AKs:0.3").expect("parse");
    let a = Range::parse("AKs:0.1").expect("parse");
    let b = Range::parse("AKs:0.2").expect("parse");

    assert!(
        reach.first_divergence([&a, &b], 1e-6).is_none(),
        "0.1 + 0.2 must not trip a 1e-6 tolerance"
    );
    assert!(
        reach.first_divergence([&a, &b], 0.0).is_some(),
        "and it does at zero tolerance, proving the sum is genuinely inexact"
    );
}

#[rstest]
fn first_divergence_returns_the_first_hand_in_receiver_order() {
    let reach = Range::parse("AKs:0.5,QQ:0.5").expect("parse");
    let part = Range::parse("AKs:0.9,QQ:0.9").expect("parse");

    let divergence = reach.first_divergence([&part], 1e-6).expect("divergence");
    assert_eq!(divergence.hand.to_combo(), "AKs");
}

#[rstest]
fn first_divergence_with_no_parts_reports_the_whole_receiver() {
    let reach = Range::parse("AKs:0.5").expect("parse");
    let parts: [&Range; 0] = [];

    let divergence = reach.first_divergence(parts, 1e-6).expect("divergence");
    assert_eq!(divergence.available, 0.5);
    assert_eq!(divergence.assigned, 0.0);
}

#[rstest]
fn first_oversubscription_reports_a_hand_absent_from_the_receiver() {
    let reach = Range::parse("AKs:0.5").expect("parse");
    let part = Range::parse("AKs:0.5,QQ:0.3").expect("parse");

    let divergence = reach
        .first_oversubscription([&part], 1e-6)
        .expect("oversubscription");
    assert_eq!(divergence.available, 0.0);
    assert_eq!(divergence.assigned, 0.3);
    assert_eq!(divergence.hand.to_combo(), "QQ");
}

#[rstest]
fn first_oversubscription_respects_tolerance() {
    let reach = Range::parse("AKs:0.3").expect("parse");
    let a = Range::parse("AKs:0.1").expect("parse");
    let b = Range::parse("AKs:0.2").expect("parse");

    assert!(
        reach.first_oversubscription([&a, &b], 1e-6).is_none(),
        "0.1 + 0.2 must not trip a 1e-6 tolerance"
    );
    assert!(
        reach.first_oversubscription([&a, &b], 0.0).is_some(),
        "and it does at zero tolerance, proving the sum is genuinely inexact"
    );
}

#[rstest]
fn first_oversubscription_returns_the_first_hand_in_receiver_order() {
    let reach = Range::parse("AKs:0.5,QQ:0.5").expect("parse");
    let part = Range::parse("AKs:0.9,QQ:0.9").expect("parse");

    let divergence = reach
        .first_oversubscription([&part], 1e-6)
        .expect("oversubscription");
    assert_eq!(divergence.hand.to_combo(), "AKs");
}

#[rstest]
fn first_oversubscription_with_no_parts_is_none() {
    let reach = Range::parse("AKs:0.5").expect("parse");
    let parts: [&Range; 0] = [];

    assert!(reach.first_oversubscription(parts, 1e-6).is_none());
}

#[rstest]
fn first_oversubscription_ignores_under_assignment() {
    let reach = Range::parse("AKs:0.5").expect("parse");
    let part = Range::parse("AKs:0.2").expect("parse");

    assert!(reach.first_oversubscription([&part], 1e-6).is_none());
}

// An earlier under-assigned hand must not mask a later over-assigned one.
#[rstest]
fn first_oversubscription_skips_past_an_under_assigned_hand() {
    let reach = Range::parse("AKs:0.5,QQ:0.5").expect("parse");
    let part = Range::parse("AKs:0.2,QQ:0.9").expect("parse");

    assert_eq!(
        reach
            .first_divergence([&part], 1e-6)
            .expect("divergence")
            .hand
            .to_combo(),
        "AKs",
        "first_divergence stops at the legal under-assignment"
    );

    let divergence = reach
        .first_oversubscription([&part], 1e-6)
        .expect("oversubscription");
    assert_eq!(divergence.hand.to_combo(), "QQ");
    assert_eq!(divergence.assigned, 0.9);
    assert_eq!(divergence.available, 0.5);
}

#[rstest]
fn combos_has_169_entries_round_tripping_to_1326_hands() {
    assert_eq!(COMBOS.len(), 169);

    let mut total_hands = 0;
    for &combo in COMBOS.iter() {
        let hands = Hand::from_combo(combo);
        for hand in &hands {
            assert_eq!(
                hand.to_combo(),
                combo,
                "{hand} (from {combo}) must round-trip back to {combo}"
            );
        }
        total_hands += hands.len();
    }
    assert_eq!(total_hands, 1326);
}

// `COMBOS`' matrix ordering and `Range::full`'s own (differently-ordered) enumeration must
// never diverge in *content* — only in order, which each has its own reason to keep (see the
// doc comments on both).
#[rstest]
fn combos_agrees_with_full_as_a_set() {
    let combos: HashSet<&str> = COMBOS.iter().copied().collect();
    let full_combos: HashSet<String> = Range::full()
        .to_combo_weights()
        .into_iter()
        .filter(|(_, weight)| *weight > 0.0)
        .map(|(combo, _)| combo)
        .collect();

    assert_eq!(combos.len(), 169);
    assert_eq!(full_combos.len(), 169);
    assert!(combos.iter().all(|c| full_combos.contains(*c)));
}

// The mean-weight semantics: a combo with only some of its hands present (e.g. a board-blocked
// suited combo missing one suit-combination) reads as the *average* over all of its
// suit-combinations, not the max of the present ones.
#[rstest]
fn to_combo_weights_is_the_mean_over_all_suit_combinations() {
    // `AKs` has 4 suit-combinations; only 2 are present here, each at weight 1.
    let range = Range::from_hand_frequencies(vec![hf("AhKh", 1.0), hf("AsKs", 1.0)]);
    let weights = range.to_combo_weights();
    assert_eq!(weights.get("AKs").copied(), Some(2.0 / 4.0));
}

#[rstest]
fn to_combo_weights_is_zero_for_a_fully_absent_combo() {
    let range = Range::parse("QQ").unwrap();
    let weights = range.to_combo_weights();
    assert_eq!(weights.get("AKs").copied(), Some(0.0));
    assert_eq!(weights.get("QQ").copied(), Some(1.0));
}

#[rstest]
fn to_combo_weights_equals_the_shared_weight_for_a_suit_symmetric_range() {
    let range = Range::parse("AKs:0.5,QQ").unwrap();
    let weights = range.to_combo_weights();
    assert_eq!(weights.get("AKs").copied(), Some(0.5));
    assert_eq!(weights.get("QQ").copied(), Some(1.0));
}

#[rstest]
fn from_combo_weights_gives_every_hand_of_a_combo_its_weight() {
    let range = Range::from_combo_weights([("AKs", 0.5), ("QQ", 1.0)]).unwrap();
    for hand in Hand::from_combo("AKs") {
        assert_eq!(range.hand_frequency(&hand), 0.5);
    }
    for hand in Hand::from_combo("QQ") {
        assert_eq!(range.hand_frequency(&hand), 1.0);
    }
    assert_eq!(range.to_hand_frequencies().len(), 4 + 6);
}

#[rstest]
fn from_combo_weights_drops_zero_weight_combos() {
    let range = Range::from_combo_weights([("AKo", 0.0), ("QQ", 1.0)]).unwrap();
    assert_eq!(range.hand_frequency(&h("AsKd")), 0.0);
    assert_eq!(range.to_hand_frequencies().len(), 6);
}

#[rstest]
fn from_combo_weights_round_trips_through_to_combo_weights() {
    let weights = Range::parse("QQ+,AKs:0.25,AKo:0.5,72o:0.333")
        .unwrap()
        .to_combo_weights();
    let round_tripped = Range::from_combo_weights(weights.clone())
        .unwrap()
        .to_combo_weights();
    assert_eq!(round_tripped.len(), weights.len());
    for (combo, weight) in &weights {
        assert!(
            (round_tripped[combo] - weight).abs() < WEIGHT_TOLERANCE,
            "{combo}: {} != {weight}",
            round_tripped[combo]
        );
    }
}

#[rstest]
#[case::unknown("AKx")]
#[case::empty("")]
#[case::a_hand_not_a_combo("AsKs")]
fn from_combo_weights_rejects_a_key_that_is_not_a_combo(#[case] combo: &str) {
    assert!(matches!(
        Range::from_combo_weights([(combo, 1.0)]),
        Err(RangeParseError::Invalid(_))
    ));
}

#[rstest]
#[case::above_one(1.5)]
#[case::negative(-0.1)]
#[case::nan(f64::NAN)]
fn from_combo_weights_rejects_a_weight_outside_zero_to_one(#[case] weight: f64) {
    let err = Range::from_combo_weights([("AKs", weight)]).unwrap_err();
    assert!(matches!(
        err,
        RangeParseError::FrequencyOutOfRange { ref combo, .. } if combo == "AKs"
    ));
}

// Shorthand grammar: `+` extends a pair up to `AA` or a kicker up to just below the high card;
// `-` spans an inclusive run within one family (pairs, or one high card at one suitedness),
// written in either order. A trailing `:weight` applies to every combo the token covers.
fn combos_of(range: &Range) -> Vec<String> {
    let mut combos: Vec<String> = range
        .to_combo_weights()
        .into_iter()
        .filter(|(_, weight)| *weight > 0.0)
        .map(|(combo, _)| combo)
        .collect();
    combos.sort();
    combos
}

fn sorted(combos: &[&str]) -> Vec<String> {
    let mut combos: Vec<String> = combos.iter().map(|c| c.to_string()).collect();
    combos.sort();
    combos
}

#[rstest]
#[case::pair_plus("TT+", &["AA", "KK", "QQ", "JJ", "TT"])]
#[case::top_pair_plus("AA+", &["AA"])]
#[case::suited_plus("A9s+", &["AKs", "AQs", "AJs", "ATs", "A9s"])]
#[case::offsuit_plus("KTo+", &["KQo", "KJo", "KTo"])]
#[case::top_kicker_plus("AKs+", &["AKs"])]
#[case::suitless_plus("QJ+", &["QJs", "QJo"])]
#[case::pair_dash("TT-77", &["TT", "99", "88", "77"])]
#[case::pair_dash_reversed("77-TT", &["TT", "99", "88", "77"])]
#[case::suited_dash("A5s-A2s", &["A5s", "A4s", "A3s", "A2s"])]
#[case::offsuit_dash_reversed("K7o-K9o", &["K9o", "K8o", "K7o"])]
#[case::suitless_dash("J9-J8", &["J9s", "J9o", "J8s", "J8o"])]
#[case::single_step_dash("55-55", &["55"])]
fn parse_expands_shorthand(#[case] input: &str, #[case] expected: &[&str]) {
    assert_eq!(combos_of(&Range::parse(input).unwrap()), sorted(expected));
}

#[rstest]
fn shorthand_weight_applies_to_every_combo() {
    let range = Range::parse("22+:0.5").unwrap();
    assert_eq!(range.hand_frequency(&h("2c2d")), 0.5);
    assert_eq!(range.hand_frequency(&h("AhAs")), 0.5);
}

#[rstest]
#[case::dash_across_families("TT-A2s")]
#[case::dash_across_high_cards("A5s-K5s")]
#[case::dash_across_suitedness("A5s-A2o")]
#[case::dangling_dash("TT-")]
#[case::dangling_plus_weight("TT+:")]
fn parse_rejects_malformed_shorthand(#[case] input: &str) {
    assert!(Range::parse(input).is_err());
}

#[rstest]
#[case::pairs_to_top("AA,KK,QQ", "QQ+")]
#[case::pairs_mid_run("TT,99,88,77", "TT-77")]
#[case::suited_to_top("AKs,AQs,AJs", "AJs+")]
#[case::offsuit_mid_run("K9o,K8o,K7o", "K9o-K7o")]
#[case::two_step_run("A3s,A2s", "A3s-A2s")]
#[case::single_top_combo_stays_bare("AA", "AA")]
#[case::top_kicker_stays_bare("AKs", "AKs")]
// Runs split on a weight change.
#[case::split_on_weight("AA,KK,QQ:0.5,JJ:0.5", "KK+,QQ-JJ:0.5")]
// A gap splits a run; the parts are emitted where their first member was.
#[case::split_on_gap("AA,KK,TT,99", "KK+,TT-99")]
// Suited and offsuit never merge into the suitless form.
#[case::suited_and_offsuit_stay_separate("AKs,AQs,AKo,AQo", "AQs+,AQo+")]
// A run is emitted at its first member's position.
#[case::run_at_first_position("QQ,AKs,KK,AA", "QQ+,AKs")]
#[case::shorthand_round_trips("22+,A2s+,KTo+:0.5", "22+,A2s+,KTo+:0.5")]
fn render_compacts_runs_to_shorthand(#[case] input: &str, #[case] expected: &str) {
    assert_eq!(Range::parse(input).unwrap().to_string(), expected);
}

// A hand token in a range string is canonicalized like `Hand::parse`, so a reversed non-pair
// (`KdAs`) keys and renders as `AsKd`.
#[rstest]
fn range_parse_canonicalizes_a_reversed_hand_token() {
    let range = Range::parse("KdAs:0.5").unwrap();
    assert_eq!(range.hand_frequency(&h("AsKd")), 0.5);
    assert_eq!(range.to_string(), "AsKd:0.5");
}

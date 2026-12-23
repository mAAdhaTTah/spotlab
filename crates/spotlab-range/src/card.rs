//! The [`Card`] type and its [`Rank`] / [`Suit`] halves: the single card grammar every hand,
//! range and board parse in this crate builds on.
//!
//! A card token is exactly two case-sensitive characters, a rank in `[2-9TJQKA]` followed by a
//! suit in `[cdhs]` (`Ah`, `Td`); there is no `10`. Parsing goes through `winnow` rather than
//! slicing, so multi-byte input is a parse failure instead of a panic on a non-char-boundary
//! byte index.

use std::fmt;
use std::ops::RangeInclusive;
use std::str::FromStr;

#[cfg(feature = "serde")]
use serde::de::{self, Deserializer};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize, Serializer};
use winnow::ascii::multispace0;
use winnow::combinator::{cut_err, eof, preceded, repeat, terminated};
use winnow::error::{ContextError, ParseError, StrContext};
use winnow::prelude::*;
use winnow::token::one_of;

use super::{RANKS, SUITS};

/// A card rank, ascending from [`Rank::Two`] to [`Rank::Ace`], so the derived `Ord` is rank
/// strength and [`Rank::index`] matches the position in [`RANKS`].
///
/// # Examples
///
/// ```
/// use spotlab_range::Rank;
///
/// assert!(Rank::Ace > Rank::King);
/// assert_eq!(Rank::Ten.as_char(), 'T');
/// assert_eq!(Rank::try_from('T'), Ok(Rank::Ten));
/// assert_eq!(Rank::Ten.index(), 8);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Rank {
    Two,
    Three,
    Four,
    Five,
    Six,
    Seven,
    Eight,
    Nine,
    Ten,
    Jack,
    Queen,
    King,
    Ace,
}

impl Rank {
    /// Every rank, in ascending order.
    pub const ALL: [Rank; 13] = [
        Rank::Two,
        Rank::Three,
        Rank::Four,
        Rank::Five,
        Rank::Six,
        Rank::Seven,
        Rank::Eight,
        Rank::Nine,
        Rank::Ten,
        Rank::Jack,
        Rank::Queen,
        Rank::King,
        Rank::Ace,
    ];

    /// The rank's position in [`Rank::ALL`] and [`RANKS`], from `0` (`2`) to `12` (`A`).
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The rank's token character (`'2'`..`'9'`, `'T'`, `'J'`, `'Q'`, `'K'`, `'A'`).
    pub const fn as_char(self) -> char {
        RANKS[self.index()]
    }
}

impl TryFrom<char> for Rank {
    type Error = CardParseError;

    /// Rejects anything but a rank character with [`CardParseError::Rank`].
    fn try_from(c: char) -> Result<Self, Self::Error> {
        RANKS
            .iter()
            .position(|&rank| rank == c)
            .map(|index| Rank::ALL[index])
            .ok_or_else(|| CardParseError::Rank(c.to_string()))
    }
}

impl fmt::Display for Rank {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_char())
    }
}

/// A card suit, in the order [`SUITS`] lists them.
///
/// # Examples
///
/// ```
/// use spotlab_range::Suit;
///
/// assert_eq!(Suit::Hearts.as_char(), 'h');
/// assert_eq!(Suit::try_from('s'), Ok(Suit::Spades));
/// assert_eq!(Suit::Clubs.index(), 0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Suit {
    Clubs,
    Diamonds,
    Hearts,
    Spades,
}

impl Suit {
    /// Every suit, in [`SUITS`] order.
    pub const ALL: [Suit; 4] = [Suit::Clubs, Suit::Diamonds, Suit::Hearts, Suit::Spades];

    /// The suit's position in [`Suit::ALL`] and [`SUITS`], from `0` (`c`) to `3` (`s`).
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The suit's token character (`'c'`, `'d'`, `'h'`, `'s'`).
    pub const fn as_char(self) -> char {
        SUITS[self.index()]
    }
}

impl TryFrom<char> for Suit {
    type Error = CardParseError;

    /// Rejects anything but a suit character with [`CardParseError::Suit`].
    fn try_from(c: char) -> Result<Self, Self::Error> {
        SUITS
            .iter()
            .position(|&suit| suit == c)
            .map(|index| Suit::ALL[index])
            .ok_or_else(|| CardParseError::Suit(c.to_string()))
    }
}

impl fmt::Display for Suit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_char())
    }
}

/// One playing card. Every `Card` is valid by construction, and its two-character token (`Ah`,
/// `Td`) is what [`FromStr`] reads and [`Display`](fmt::Display) writes. Ordered by rank, then
/// suit.
///
/// # Examples
///
/// ```
/// use spotlab_range::{Card, Rank, Suit};
///
/// let card: Card = "Th".parse().unwrap();
/// assert_eq!(card, Card::new(Rank::Ten, Suit::Hearts));
/// assert_eq!(card.rank(), Rank::Ten);
/// assert_eq!(card.suit(), Suit::Hearts);
/// assert_eq!(card.to_string(), "Th");
/// assert!("10h".parse::<Card>().is_err());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Card {
    rank: Rank,
    suit: Suit,
}

impl Card {
    pub const fn new(rank: Rank, suit: Suit) -> Self {
        Self { rank, suit }
    }

    pub const fn rank(self) -> Rank {
        self.rank
    }

    pub const fn suit(self) -> Suit {
        self.suit
    }

    /// A dense index from `0` to `51`, unique per card (`rank * 4 + suit`), for use as a bit
    /// position or an array slot.
    ///
    /// # Examples
    ///
    /// ```
    /// use spotlab_range::Card;
    ///
    /// assert_eq!("2c".parse::<Card>().unwrap().index(), 0);
    /// assert_eq!("As".parse::<Card>().unwrap().index(), 51);
    /// ```
    pub const fn index(self) -> u8 {
        (self.rank.index() * Suit::ALL.len() + self.suit.index()) as u8
    }
}

impl FromStr for Card {
    type Err = CardParseError;

    /// Parse exactly one card token: no whitespace, no trailing input.
    fn from_str(source: &str) -> Result<Self, Self::Err> {
        run(terminated(card_token, eof), source)
    }
}

impl fmt::Display for Card {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.rank, self.suit)
    }
}

#[cfg(feature = "serde")]
impl Serialize for Card {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

#[cfg(feature = "serde")]
impl<'de> Deserialize<'de> for Card {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let token = String::deserialize(deserializer)?;
        token.parse().map_err(de::Error::custom)
    }
}

/// What a card string can be wrong about, shared by every parse of one or more cards.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CardParseError {
    /// The wrong number of cards, or trailing input the grammar had no use for. Carries the
    /// whole input.
    #[error("Invalid card length: {0}")]
    Length(String),
    /// A character in a rank position that names no rank. Carries that character.
    #[error("Invalid rank: {0}")]
    Rank(String),
    /// A character in a suit position that names no suit. Carries that character.
    #[error("Invalid suit: {0}")]
    Suit(String),
    /// The same card appears more than once. Carries that card's token.
    #[error("Duplicate card: {0}")]
    Duplicate(String),
}

/// Parse between `count.start()` and `count.end()` card tokens and nothing else, rejecting a
/// card that appears twice.
///
/// Whitespace may separate tokens (`"As 5s 5d"`) but not split one (`"A s5s5d"` fails), and
/// the count, characters and duplicates are all checked here, so callers need no
/// pre-validation.
///
/// # Examples
///
/// ```
/// use spotlab_range::{parse_cards, CardParseError};
///
/// let board = parse_cards("2c3d4h 9s", 3..=5).unwrap();
/// assert_eq!(board.len(), 4);
/// assert_eq!(board[3].to_string(), "9s");
///
/// assert_eq!(
///     parse_cards("2c3d", 3..=5),
///     Err(CardParseError::Length("2c3d".to_string()))
/// );
/// assert_eq!(
///     parse_cards("2c3d2c", 3..=3),
///     Err(CardParseError::Duplicate("2c".to_string()))
/// );
/// ```
pub fn parse_cards(input: &str, count: RangeInclusive<usize>) -> Result<Vec<Card>, CardParseError> {
    let cards: Vec<Card> = run(
        terminated(
            repeat(count, preceded(multispace0, card_token)),
            (multispace0, eof),
        ),
        input,
    )?;
    reject_duplicates(&cards)?;
    Ok(cards)
}

/// Parse exactly `N` card tokens written back to back, with no whitespace anywhere, rejecting
/// a card that appears twice: the strict form a hand token (`AsKd`) takes.
pub(crate) fn parse_adjacent<const N: usize>(input: &str) -> Result<[Card; N], CardParseError> {
    let cards: Vec<Card> = run(terminated(repeat(N, card_token), eof), input)?;
    reject_duplicates(&cards)?;
    Ok(cards
        .try_into()
        .expect("repeat(N, ..) yields exactly N cards"))
}

/// Reject the first card that appears more than once in `cards`.
pub(crate) fn reject_duplicates(cards: &[Card]) -> Result<(), CardParseError> {
    let mut seen = 0u64;
    for card in cards {
        let bit = 1u64 << card.index();
        if seen & bit != 0 {
            return Err(CardParseError::Duplicate(card.to_string()));
        }
        seen |= bit;
    }
    Ok(())
}

fn rank(input: &mut &str) -> ModalResult<Rank> {
    one_of(RANKS)
        .map(|c| Rank::try_from(c).expect("one_of(RANKS) yields a rank character"))
        .context(StrContext::Label("Rank"))
        .parse_next(input)
}

fn suit(input: &mut &str) -> ModalResult<Suit> {
    one_of(SUITS)
        .map(|c| Suit::try_from(c).expect("one_of(SUITS) yields a suit character"))
        .context(StrContext::Label("Suit"))
        .parse_next(input)
}

/// One `rank suit` card token with no surrounding whitespace.
///
/// The suit is `cut_err`: once a rank has matched, the token is committed, so a bad suit is a
/// hard failure rather than a signal for [`repeat`] to stop. Without the cut, `"2z3d4h"` would
/// look to `repeat` like zero complete cards followed by trailing input, and the bad *suit*
/// would be reported as a length problem.
fn card_token(input: &mut &str) -> ModalResult<Card> {
    (rank, cut_err(suit))
        .map(|(rank, suit)| Card::new(rank, suit))
        .parse_next(input)
}

/// One card token, for the range grammar: the same rank and suit alphabets as [`card_token`],
/// without the `cut_err`, so a failed card lets the grammar backtrack to its other
/// alternatives (a combo token like `AKs` starts with a rank, too).
pub(crate) fn card(input: &mut &str) -> winnow::Result<Card> {
    (
        one_of(RANKS).map(|c| Rank::try_from(c).expect("one_of(RANKS) yields a rank")),
        one_of(SUITS).map(|c| Suit::try_from(c).expect("one_of(SUITS) yields a suit")),
    )
        .map(|(rank, suit)| Card::new(rank, suit))
        .parse_next(input)
}

/// Run `parser` over the whole of `input`, mapping a failure onto [`CardParseError`].
pub(crate) fn run<'i, O>(
    mut parser: impl ModalParser<&'i str, O, ContextError>,
    input: &'i str,
) -> Result<O, CardParseError> {
    parser
        .parse(input)
        .map_err(|err: ParseError<&str, ContextError>| {
            let labelled = |name: &str| {
                err.inner()
                    .context()
                    .any(|ctx| matches!(ctx, StrContext::Label(label) if *label == name))
            };

            // A byte offset, but always on a char boundary: every parser here consumes whole
            // `char`s, so a failure lands at the start of the offending one.
            let offending = input[err.offset()..].chars().next();

            match offending {
                // Nothing left to point at: the input ran out mid-token rather than containing
                // a bad character, which is a shape problem however far through a token it
                // stopped.
                None => CardParseError::Length(input.to_string()),
                Some(found) if labelled("Suit") => CardParseError::Suit(found.to_string()),
                Some(found) if labelled("Rank") => CardParseError::Rank(found.to_string()),
                // A character the grammar had no use for at all: trailing input past the last
                // card.
                Some(_) => CardParseError::Length(input.to_string()),
            }
        })
}

//! The [`Hand`] newtype: the single owner of hand logic in this crate.
//!
//! A `Hand` holds two distinct [`Card`]s in canonical order: the higher rank first, and for a
//! pair the lower suit first (`AsKd`, `AhAs`). Every construction path canonicalizes, so
//! semantically-equal tokens (`AsAh` / `AhAs`) collapse to one key, letting `Hand` back the
//! range's [`indexmap::IndexMap`] keys and the `HandFrequency` wire type. It reads and writes
//! as its canonical 4-character token.

use std::fmt;
use std::str::FromStr;

#[cfg(feature = "serde")]
use serde::de::{self, Deserializer};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize, Serializer};

use super::card::{self, reject_duplicates, CardParseError};
use super::{Card, Rank, Suit};

/// A two-card hand.
///
/// # Examples
///
/// ```
/// use spotlab_range::{Card, Hand};
///
/// let hand = Hand::parse("AsAh").unwrap();
/// assert_eq!(hand.to_string(), "AhAs");
///
/// let [first, second] = hand.cards();
/// assert_eq!((first.to_string(), second.to_string()), ("Ah".into(), "As".into()));
///
/// let ace: Card = "As".parse().unwrap();
/// assert!(Hand::try_from([ace, ace]).is_err());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Hand([Card; 2]);

// Hand-expanded from `specta_typescript::branded!`, which declares the struct and implements
// the trait in one invocation and so cannot sit behind a cfg without making `Hand` itself
// conditional. Keep this in step with that macro's no-generics arm: the brand string and
// `DataType` shape determine the generated TypeScript, which consumers may assert is unchanged.
#[cfg(feature = "specta")]
impl specta::Type for Hand {
    fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
        let ty = <String as specta::Type>::definition(types);
        specta::datatype::DataType::Reference(specta::datatype::Reference::opaque(
            specta_typescript::Branded::new(std::borrow::Cow::Borrowed("Hand"), ty),
        ))
    }
}

impl Hand {
    /// Parse a 4-character `rank suit rank suit` token in either card order, canonicalizing
    /// it. Rejects a malformed token, or one naming the same card twice, with
    /// [`CardParseError`].
    ///
    /// # Examples
    ///
    /// ```
    /// use spotlab_range::{CardParseError, Hand};
    ///
    /// assert_eq!(Hand::parse("AsKd").unwrap().to_string(), "AsKd");
    /// assert_eq!(Hand::parse("KdAs").unwrap().to_string(), "AsKd");
    /// assert_eq!(Hand::parse("AsAh").unwrap().to_string(), "AhAs");
    /// assert!(Hand::parse("AKs").is_err());
    /// assert_eq!(
    ///     Hand::parse("AsAs"),
    ///     Err(CardParseError::Duplicate("As".to_string()))
    /// );
    /// ```
    pub fn parse(token: &str) -> Result<Self, CardParseError> {
        Self::try_from(card::parse_adjacent::<2>(token)?)
    }

    /// The two cards, in canonical order.
    ///
    /// # Examples
    ///
    /// ```
    /// use spotlab_range::Hand;
    ///
    /// let [high, low] = Hand::parse("KdAs").unwrap().cards();
    /// assert_eq!(high.to_string(), "As");
    /// assert_eq!(low.to_string(), "Kd");
    /// ```
    pub const fn cards(self) -> [Card; 2] {
        self.0
    }

    /// The combo this hand belongs to (e.g. `AsKd` → `AKo`, `QhQs` → `QQ`).
    ///
    /// # Examples
    ///
    /// ```
    /// use spotlab_range::Hand;
    ///
    /// assert_eq!(Hand::parse("AsKd").unwrap().to_combo(), "AKo");
    /// assert_eq!(Hand::parse("QhQs").unwrap().to_combo(), "QQ");
    /// assert_eq!(Hand::parse("9h8h").unwrap().to_combo(), "98s");
    /// ```
    pub fn to_combo(self) -> String {
        let [high, low] = self.0;
        let suited = if high.rank() == low.rank() {
            ""
        } else if high.suit() == low.suit() {
            "s"
        } else {
            "o"
        };
        format!("{}{}{suited}", high.rank(), low.rank())
    }

    /// Every concrete hand of a canonical combo (`QQ` → its 6 distinct-suit pairs, `AKs` → 4,
    /// `AKo` → 12), each already canonical. The inverse of [`Hand::to_combo`] over a whole
    /// combo. A string that is not a canonical combo yields no hands.
    ///
    /// # Examples
    ///
    /// ```
    /// use spotlab_range::Hand;
    ///
    /// assert_eq!(Hand::from_combo("QQ").len(), 6);
    /// assert_eq!(Hand::from_combo("AKs").len(), 4);
    /// assert_eq!(Hand::from_combo("AKo").len(), 12);
    /// assert!(Hand::from_combo("KAs").is_empty());
    /// ```
    pub fn from_combo(combo: &str) -> Vec<Hand> {
        let mut chars = combo.chars();
        let (Some(high), Some(low)) = (
            chars.next().and_then(|c| Rank::try_from(c).ok()),
            chars.next().and_then(|c| Rank::try_from(c).ok()),
        ) else {
            return Vec::new();
        };
        let suitedness = chars.next();
        if chars.next().is_some() {
            return Vec::new();
        }

        let hand =
            |high_suit, low_suit| Hand([Card::new(high, high_suit), Card::new(low, low_suit)]);
        match (high.cmp(&low), suitedness) {
            (std::cmp::Ordering::Equal, None) => Suit::ALL
                .iter()
                .enumerate()
                .flat_map(|(idx, &first)| {
                    Suit::ALL[idx + 1..]
                        .iter()
                        .map(move |&second| hand(first, second))
                })
                .collect(),
            (std::cmp::Ordering::Greater, Some('s')) => {
                Suit::ALL.iter().map(|&suit| hand(suit, suit)).collect()
            }
            (std::cmp::Ordering::Greater, Some('o')) => Suit::ALL
                .iter()
                .flat_map(|&first| {
                    Suit::ALL
                        .iter()
                        .filter(move |&&second| second != first)
                        .map(move |&second| hand(first, second))
                })
                .collect(),
            _ => Vec::new(),
        }
    }
}

impl TryFrom<[Card; 2]> for Hand {
    type Error = CardParseError;

    /// Build a hand from two cards in either order, canonicalizing it. Rejects the same card
    /// twice with [`CardParseError::Duplicate`].
    fn try_from(cards: [Card; 2]) -> Result<Self, Self::Error> {
        reject_duplicates(&cards)?;
        let [a, b] = cards;
        let in_order = if a.rank() == b.rank() {
            a.suit() < b.suit()
        } else {
            a.rank() > b.rank()
        };
        Ok(Hand(if in_order { [a, b] } else { [b, a] }))
    }
}

impl From<Hand> for [Card; 2] {
    fn from(hand: Hand) -> Self {
        hand.0
    }
}

impl FromStr for Hand {
    type Err = CardParseError;

    fn from_str(token: &str) -> Result<Self, Self::Err> {
        Hand::parse(token)
    }
}

impl fmt::Display for Hand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.0[0], self.0[1])
    }
}

#[cfg(feature = "serde")]
impl Serialize for Hand {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

#[cfg(feature = "serde")]
impl<'de> Deserialize<'de> for Hand {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let token = String::deserialize(deserializer)?;
        Hand::parse(&token).map_err(de::Error::custom)
    }
}

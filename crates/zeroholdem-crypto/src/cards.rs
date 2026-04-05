use crate::math::{hash_to_point, point_to_bytes, Point};

#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(u8)]
pub enum Suit {
    Clubs = 0,
    Diamonds = 1,
    Hearts = 2,
    Spades = 3,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(u8)]
pub enum Rank {
    Two = 2,
    Three = 3,
    Four = 4,
    Five = 5,
    Six = 6,
    Seven = 7,
    Eight = 8,
    Nine = 9,
    Ten = 10,
    Jack = 11,
    Queen = 12,
    King = 13,
    Ace = 14,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Card {
    pub rank: Rank,
    pub suit: Suit,
}

impl Card {
    pub fn canonical_index(&self) -> usize {
        let suit_idx = self.suit as usize;
        let rank_idx = (self.rank as u8 - Rank::Two as u8) as usize;
        suit_idx * 13 + rank_idx
    }

    pub fn to_group_element(&self) -> Point {
        hash_to_point(b"zeroholdem.card", &self.canonical_index().to_le_bytes())
    }
}

pub fn canonical_deck() -> Vec<Card> {
    let suits = [Suit::Clubs, Suit::Diamonds, Suit::Hearts, Suit::Spades];
    let ranks = [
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

    let mut deck = Vec::with_capacity(52);
    for suit in suits {
        for rank in ranks {
            deck.push(Card { rank, suit });
        }
    }
    deck
}

pub fn decode_card_from_group_element(element: &Point) -> Option<Card> {
    let element_bytes = point_to_bytes(element);
    canonical_deck()
        .into_iter()
        .find(|card| point_to_bytes(&card.to_group_element()) == element_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn canonical_deck_has_52_unique_cards() {
        let deck = canonical_deck();
        assert_eq!(deck.len(), 52);
        let unique: HashSet<Card> = deck.iter().copied().collect();
        assert_eq!(unique.len(), 52);
    }

    #[test]
    fn group_encoding_round_trips() {
        for card in canonical_deck() {
            let encoded = card.to_group_element();
            let decoded = decode_card_from_group_element(&encoded).expect("card should decode");
            assert_eq!(decoded, card);
        }
    }
}

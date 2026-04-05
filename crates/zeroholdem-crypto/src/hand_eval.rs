use crate::cards::Card;

#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd)]
pub struct HandScore {
    pub category: u8,
    pub kickers: [u8; 5],
}

pub fn evaluate_best_hand(cards: &[Card]) -> Option<HandScore> {
    if cards.len() < 5 {
        return None;
    }

    let mut best: Option<HandScore> = None;
    let n = cards.len();

    for i in 0..n - 4 {
        for j in i + 1..n - 3 {
            for k in j + 1..n - 2 {
                for l in k + 1..n - 1 {
                    for m in l + 1..n {
                        let hand = [cards[i], cards[j], cards[k], cards[l], cards[m]];
                        let score = evaluate_five(hand);
                        if best.map(|b| score > b).unwrap_or(true) {
                            best = Some(score);
                        }
                    }
                }
            }
        }
    }

    best
}

fn evaluate_five(hand: [Card; 5]) -> HandScore {
    let mut ranks = [0u8; 5];
    let mut suits = [0u8; 5];
    for (idx, c) in hand.iter().enumerate() {
        ranks[idx] = c.rank as u8;
        suits[idx] = c.suit as u8;
    }

    ranks.sort_by(|a, b| b.cmp(a));

    let is_flush = suits.iter().all(|s| *s == suits[0]);
    let straight_high = straight_high_card(&ranks);

    let mut counts = [0u8; 15];
    for r in ranks {
        counts[r as usize] += 1;
    }

    let mut groups: Vec<(u8, u8)> = Vec::new(); // (count, rank)
    for rank in (2u8..=14u8).rev() {
        let c = counts[rank as usize];
        if c > 0 {
            groups.push((c, rank));
        }
    }
    groups.sort_by(|a, b| b.cmp(a));

    if let Some(high) = straight_high {
        if is_flush {
            return HandScore {
                category: 8,
                kickers: [high, 0, 0, 0, 0],
            };
        }
    }

    if groups[0].0 == 4 {
        return HandScore {
            category: 7,
            kickers: [groups[0].1, groups[1].1, 0, 0, 0],
        };
    }

    if groups[0].0 == 3 && groups.get(1).map(|g| g.0 == 2).unwrap_or(false) {
        return HandScore {
            category: 6,
            kickers: [groups[0].1, groups[1].1, 0, 0, 0],
        };
    }

    if is_flush {
        return HandScore {
            category: 5,
            kickers: [ranks[0], ranks[1], ranks[2], ranks[3], ranks[4]],
        };
    }

    if let Some(high) = straight_high {
        return HandScore {
            category: 4,
            kickers: [high, 0, 0, 0, 0],
        };
    }

    if groups[0].0 == 3 {
        let mut kickers = [0u8; 5];
        kickers[0] = groups[0].1;
        let mut idx = 1;
        for g in groups.iter().skip(1) {
            for _ in 0..g.0 {
                kickers[idx] = g.1;
                idx += 1;
            }
        }
        return HandScore {
            category: 3,
            kickers,
        };
    }

    if groups[0].0 == 2 && groups.get(1).map(|g| g.0 == 2).unwrap_or(false) {
        let high_pair = groups[0].1.max(groups[1].1);
        let low_pair = groups[0].1.min(groups[1].1);
        let kicker = groups.iter().find(|g| g.0 == 1).map(|g| g.1).unwrap_or(0);
        return HandScore {
            category: 2,
            kickers: [high_pair, low_pair, kicker, 0, 0],
        };
    }

    if groups[0].0 == 2 {
        let pair_rank = groups[0].1;
        let mut singles: Vec<u8> = groups.iter().filter(|g| g.0 == 1).map(|g| g.1).collect();
        singles.sort_by(|a, b| b.cmp(a));
        return HandScore {
            category: 1,
            kickers: [pair_rank, singles[0], singles[1], singles[2], 0],
        };
    }

    HandScore {
        category: 0,
        kickers: [ranks[0], ranks[1], ranks[2], ranks[3], ranks[4]],
    }
}

fn straight_high_card(ranks_desc: &[u8; 5]) -> Option<u8> {
    let mut unique = *ranks_desc;
    unique.sort();
    unique.dedup();

    if unique.len() != 5 {
        return None;
    }

    // Wheel straight: A-2-3-4-5
    if unique == [2, 3, 4, 5, 14] {
        return Some(5);
    }

    if unique[4] - unique[0] == 4 {
        Some(unique[4])
    } else {
        None
    }
}

trait DedupArray {
    fn dedup(&mut self);
    fn len(&self) -> usize;
}

impl DedupArray for [u8; 5] {
    fn dedup(&mut self) {
        let mut out = [0u8; 5];
        let mut idx = 0usize;
        let mut last = None;

        for v in self.iter() {
            if last.map(|l| l == *v).unwrap_or(false) {
                continue;
            }
            out[idx] = *v;
            idx += 1;
            last = Some(*v);
        }
        *self = out;
    }

    fn len(&self) -> usize {
        self.iter().filter(|v| **v != 0).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{Card, Rank::*, Suit::*};

    #[test]
    fn straight_flush_beats_pair() {
        let sf = [
            Card {
                rank: Ten,
                suit: Hearts,
            },
            Card {
                rank: Jack,
                suit: Hearts,
            },
            Card {
                rank: Queen,
                suit: Hearts,
            },
            Card {
                rank: King,
                suit: Hearts,
            },
            Card {
                rank: Ace,
                suit: Hearts,
            },
            Card {
                rank: Two,
                suit: Clubs,
            },
            Card {
                rank: Three,
                suit: Diamonds,
            },
        ];

        let pair = [
            Card {
                rank: Ace,
                suit: Spades,
            },
            Card {
                rank: Ace,
                suit: Clubs,
            },
            Card {
                rank: Ten,
                suit: Clubs,
            },
            Card {
                rank: Nine,
                suit: Hearts,
            },
            Card {
                rank: Eight,
                suit: Diamonds,
            },
            Card {
                rank: Seven,
                suit: Clubs,
            },
            Card {
                rank: Six,
                suit: Diamonds,
            },
        ];

        let sf_score = evaluate_best_hand(&sf).expect("score exists");
        let pair_score = evaluate_best_hand(&pair).expect("score exists");

        assert!(sf_score > pair_score);
    }

    #[test]
    fn detects_wheel_straight() {
        let cards = [
            Card {
                rank: Ace,
                suit: Spades,
            },
            Card {
                rank: Two,
                suit: Clubs,
            },
            Card {
                rank: Three,
                suit: Hearts,
            },
            Card {
                rank: Four,
                suit: Diamonds,
            },
            Card {
                rank: Five,
                suit: Spades,
            },
            Card {
                rank: Nine,
                suit: Clubs,
            },
            Card {
                rank: King,
                suit: Hearts,
            },
        ];
        let score = evaluate_best_hand(&cards).expect("score exists");
        assert_eq!(score.category, 4);
        assert_eq!(score.kickers[0], 5);
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Phase {
    Lobby,
    KeysRegistered,
    Shuffled,
    Dealt,
    Flop,
    Turn,
    River,
    Showdown,
    Settled,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Action {
    CheckCall,
    Raise(u128),
    Fold,
}

#[derive(Debug, Clone)]
pub struct GameFlow {
    pub phase: Phase,
    pub pot: u128,
    pub p1_stack: i128,
    pub p2_stack: i128,
    pub timeout_secs: u64,
    pub last_action_ts: u64,
    pub winner: Option<u8>,
}

impl GameFlow {
    pub fn new(starting_stack: u128, timeout_secs: u64, now: u64) -> Self {
        Self {
            phase: Phase::Lobby,
            pot: 0,
            p1_stack: starting_stack as i128,
            p2_stack: starting_stack as i128,
            timeout_secs,
            last_action_ts: now,
            winner: None,
        }
    }

    pub fn advance_to_dealt(&mut self, now: u64) {
        self.phase = Phase::Dealt;
        self.last_action_ts = now;
    }

    pub fn reveal_flop(&mut self, now: u64) {
        self.phase = Phase::Flop;
        self.last_action_ts = now;
    }

    pub fn reveal_turn(&mut self, now: u64) {
        self.phase = Phase::Turn;
        self.last_action_ts = now;
    }

    pub fn reveal_river(&mut self, now: u64) {
        self.phase = Phase::River;
        self.last_action_ts = now;
    }

    pub fn apply_action(&mut self, player: u8, action: Action, now: u64) {
        match action {
            Action::CheckCall => {}
            Action::Raise(amount) => {
                self.pot += amount;
                if player == 1 {
                    self.p1_stack -= amount as i128;
                } else {
                    self.p2_stack -= amount as i128;
                }
            }
            Action::Fold => {
                self.phase = Phase::Showdown;
                self.winner = Some(if player == 1 { 2 } else { 1 });
            }
        }
        self.last_action_ts = now;
    }

    pub fn claim_timeout(&mut self, claimer: u8, expected_phase: Phase, now: u64) -> bool {
        if self.phase != expected_phase {
            return false;
        }
        if now <= self.last_action_ts + self.timeout_secs {
            return false;
        }
        self.phase = Phase::Showdown;
        self.winner = Some(claimer);
        self.last_action_ts = now;
        true
    }

    pub fn settle_showdown(&mut self, winner: u8) {
        self.phase = Phase::Settled;
        self.winner = Some(winner);
        if winner == 1 {
            self.p1_stack += self.pot as i128;
        } else {
            self.p2_stack += self.pot as i128;
        }
        self.pot = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_happy_path_settlement() {
        let mut game = GameFlow::new(1_000, 60, 1_000);
        game.advance_to_dealt(1_010);
        game.apply_action(1, Action::Raise(50), 1_020);
        game.apply_action(2, Action::Raise(50), 1_030);
        game.reveal_flop(1_040);
        game.apply_action(1, Action::CheckCall, 1_050);
        game.apply_action(2, Action::CheckCall, 1_060);
        game.reveal_turn(1_070);
        game.reveal_river(1_080);
        game.phase = Phase::Showdown;
        game.settle_showdown(1);

        assert_eq!(game.phase, Phase::Settled);
        assert_eq!(game.winner, Some(1));
        assert_eq!(game.pot, 0);
        assert!(game.p1_stack > game.p2_stack);
    }

    #[test]
    fn fold_path_payout_correctness() {
        let mut game = GameFlow::new(1_000, 60, 1_000);
        game.advance_to_dealt(1_010);
        game.apply_action(1, Action::Raise(40), 1_020);
        game.apply_action(2, Action::Fold, 1_030);
        assert_eq!(game.winner, Some(1));
        game.settle_showdown(1);
        assert_eq!(game.phase, Phase::Settled);
        assert_eq!(game.pot, 0);
        assert_eq!(game.p1_stack, 1_000);
    }

    #[test]
    fn stall_timeout_forced_resolution() {
        let mut game = GameFlow::new(1_000, 30, 1_000);
        game.advance_to_dealt(1_010);
        let success = game.claim_timeout(1, Phase::Dealt, 1_050);
        assert!(success);
        assert_eq!(game.winner, Some(1));
    }

    #[test]
    fn timeout_rejected_if_phase_mismatch() {
        let mut game = GameFlow::new(1_000, 30, 1_000);
        game.advance_to_dealt(1_010);
        let success = game.claim_timeout(1, Phase::Flop, 1_050);
        assert!(!success);
    }
}

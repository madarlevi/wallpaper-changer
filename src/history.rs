//! Browser-like back/forward history of shown wallpapers.
//!
//! A *round* is what was shown at once: one image, or one per monitor.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const HISTORY_CAP: usize = 50;

pub type Round = Vec<PathBuf>;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct History {
    pub rounds: Vec<Round>,
    /// Index of the round currently on screen.
    pub cursor: usize,
}

impl History {
    pub fn current(&self) -> Option<&Round> {
        self.rounds.get(self.cursor)
    }

    /// Adds a new round after the current one, dropping any "forward" rounds.
    pub fn push(&mut self, round: Round) {
        if !self.rounds.is_empty() {
            self.rounds.truncate(self.cursor + 1);
        }
        self.rounds.push(round);
        if self.rounds.len() > HISTORY_CAP {
            let extra = self.rounds.len() - HISTORY_CAP;
            self.rounds.drain(..extra);
        }
        self.cursor = self.rounds.len() - 1;
    }

    pub fn back(&mut self) -> Option<&Round> {
        if self.cursor > 0 && self.cursor < self.rounds.len() {
            self.cursor -= 1;
            self.current()
        } else {
            None
        }
    }

    pub fn forward(&mut self) -> Option<&Round> {
        if self.cursor + 1 < self.rounds.len() {
            self.cursor += 1;
            self.current()
        } else {
            None
        }
    }

    pub fn can_go_back(&self) -> bool {
        self.cursor > 0 && self.cursor < self.rounds.len()
    }
}

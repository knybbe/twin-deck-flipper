#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HighScoreEntry {
    pub initials: [char; 3],
    pub score: u64,
}

#[derive(Clone, Debug)]
pub struct HighScoreTable {
    pub entries: Vec<HighScoreEntry>,
}

impl Default for HighScoreTable {
    fn default() -> Self {
        Self::seeded()
    }
}

impl HighScoreTable {
    pub fn seeded() -> Self {
        Self {
            entries: vec![
                HighScoreEntry { initials: ['K', 'N', 'Y'], score: 750_000 },
                HighScoreEntry { initials: ['N', 'B', 'L'], score: 500_000 },
                HighScoreEntry { initials: ['T', 'D', 'F'], score: 300_000 },
                HighScoreEntry { initials: ['A', 'C', 'E'], score: 180_000 },
                HighScoreEntry { initials: ['P', 'I', 'N'], score: 100_000 },
            ],
        }
    }

    pub fn qualifies(&self, score: u64) -> bool {
        self.entries.len() < 5 || self.entries.last().is_some_and(|e| score > e.score)
    }

    pub fn insert(&mut self, initials: [char; 3], score: u64) -> Option<usize> {
        let pos = self
            .entries
            .iter()
            .position(|e| score > e.score)
            .unwrap_or(self.entries.len());
        if pos >= 5 {
            return None;
        }
        self.entries.insert(pos, HighScoreEntry { initials, score });
        self.entries.truncate(5);
        Some(pos)
    }
}

//! The node's journal: every fact gets a sequence number, so an app that was away (VM reboot,
//! network partition — S-49, S-50) catches up exactly, without gaps or duplicates.

use std::collections::VecDeque;

use crate::protocol::{JournalEntry, NodeEvent};

#[derive(Debug)]
pub struct Journal {
    entries: VecDeque<JournalEntry>,
    capacity: usize,
    next_seq: u64,
}

/// The requested position is older than what the journal still holds.
#[derive(Debug, PartialEq, Eq)]
pub struct Gap {
    pub oldest: u64,
}

impl Journal {
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        Self {
            entries: VecDeque::with_capacity(capacity.min(4096)),
            capacity,
            next_seq: 1,
        }
    }

    pub fn append(&mut self, printer: &str, event: NodeEvent) -> JournalEntry {
        let entry = JournalEntry {
            seq: self.next_seq,
            printer: printer.to_string(),
            event,
        };
        self.next_seq += 1;
        self.entries.push_back(entry.clone());
        if self.entries.len() > self.capacity {
            self.entries.pop_front();
        }
        entry
    }

    /// Sequence number of the newest entry (0 when empty).
    #[must_use]
    pub fn head(&self) -> u64 {
        self.next_seq - 1
    }

    /// Entries after `since`.
    pub fn since(&self, since: u64) -> Result<Vec<JournalEntry>, Gap> {
        match self.entries.front() {
            Some(first) if since + 1 < first.seq => Err(Gap { oldest: first.seq }),
            _ => Ok(self
                .entries
                .iter()
                .filter(|e| e.seq > since)
                .cloned()
                .collect()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replays_exactly_what_was_missed() {
        let mut j = Journal::new(100);
        for _ in 0..5 {
            j.append("p", NodeEvent::PrinterReset);
        }
        let seqs: Vec<u64> = j.since(3).unwrap().iter().map(|e| e.seq).collect();
        assert_eq!(seqs, [4, 5]);
        assert_eq!(j.head(), 5);
    }

    #[test]
    fn reports_a_gap_when_entries_were_dropped() {
        let mut j = Journal::new(3);
        for _ in 0..10 {
            j.append("p", NodeEvent::PrinterReset);
        }
        assert_eq!(j.since(2), Err(Gap { oldest: 8 }));
        assert_eq!(j.since(7).unwrap().len(), 3);
    }
}

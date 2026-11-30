//! The safety envelope: the last check before anything reaches a printer (ADR-004, STRIDE H-08 E).
//!
//! Two tiers (MB-9): hard limits from deviced's root-owned configuration, and owner limits that can
//! only be *tighter*. Commands that exceed the effective limits or are blocked are refused.

#[derive(Debug, Clone, PartialEq)]
pub struct Limits {
    pub max_nozzle: f64,
    pub max_bed: f64,
    /// Commands that are never sent from lay3r (e.g. EEPROM writes, factory reset, firmware update).
    pub blocked: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Envelope {
    hard: Limits,
    effective: Limits,
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum Refused {
    #[error("{command}: {value} °C is above the limit of {limit} °C")]
    TooHot {
        command: String,
        value: f64,
        limit: f64,
    },
    #[error("{0} is blocked on this printer")]
    Blocked(String),
    #[error("owner limits may only be tighter than the hard limits")]
    LooserThanHard,
}

impl Envelope {
    #[must_use]
    pub fn new(hard: Limits) -> Self {
        Self {
            effective: hard.clone(),
            hard,
        }
    }

    /// Replace the owner limits. Only tightening is allowed; the blocked list can only grow.
    pub fn set_owner_limits(&mut self, owner: Limits) -> Result<(), Refused> {
        let tighter = owner.max_nozzle <= self.hard.max_nozzle
            && owner.max_bed <= self.hard.max_bed
            && self.hard.blocked.iter().all(|b| owner.blocked.contains(b));
        if !tighter {
            return Err(Refused::LooserThanHard);
        }
        self.effective = owner;
        Ok(())
    }

    #[must_use]
    pub fn effective(&self) -> &Limits {
        &self.effective
    }

    /// Check one command (comments allowed).
    pub fn check(&self, line: &str) -> Result<(), Refused> {
        let Some(code) = crate::marlin::clean(line) else {
            return Ok(());
        };
        let mut words = code.split_whitespace();
        let cmd = words.next().unwrap_or("").to_ascii_uppercase();
        if self
            .effective
            .blocked
            .iter()
            .any(|b| b.eq_ignore_ascii_case(&cmd))
        {
            return Err(Refused::Blocked(cmd));
        }
        let s = code.split_whitespace().find_map(|w| {
            w.strip_prefix(['S', 's'])
                .and_then(|v| v.parse::<f64>().ok())
        });
        let limit = match cmd.as_str() {
            "M104" | "M109" => Some(self.effective.max_nozzle),
            "M140" | "M190" => Some(self.effective.max_bed),
            _ => None,
        };
        if let (Some(limit), Some(value)) = (limit, s)
            && value > limit
        {
            return Err(Refused::TooHot {
                command: cmd,
                value,
                limit,
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk3s() -> Envelope {
        Envelope::new(Limits {
            max_nozzle: 300.0,
            max_bed: 120.0,
            blocked: ["M500", "M502", "M997"].map(String::from).to_vec(),
        })
    }

    #[test]
    fn allows_normal_temperatures_and_blocks_eeprom_writes() {
        let e = mk3s();
        assert_eq!(e.check("M104 S215 ; PLA"), Ok(()));
        assert!(matches!(e.check("M104 S320"), Err(Refused::TooHot { .. })));
        assert_eq!(e.check("m500"), Err(Refused::Blocked("M500".into())));
    }

    #[test]
    fn owner_can_tighten_but_not_loosen() {
        let mut e = mk3s();
        let mut tight = e.effective().clone();
        tight.max_nozzle = 260.0;
        assert_eq!(e.set_owner_limits(tight), Ok(()));
        assert!(e.check("M104 S270").is_err());
        let mut loose = e.effective().clone();
        loose.max_nozzle = 350.0;
        assert_eq!(e.set_owner_limits(loose), Err(Refused::LooserThanHard));
        let mut unblock = e.effective().clone();
        unblock.blocked.clear();
        assert_eq!(e.set_owner_limits(unblock), Err(Refused::LooserThanHard));
    }
}

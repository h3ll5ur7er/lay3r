//! Bambu LAN protocol core (sans-IO): request builders, the report merge and a typed snapshot.
//! Facts: docs/Architecture/Printer-protocols/Bambu-LAN.md (from open-bamboo-networking research).

use serde_json::{Value, json};

/// `sequence_id` generator: decimal strings within 20000–29999, starting at a random offset so a
/// restart does not reuse ids (a reused id is rejected with 84033544).
#[derive(Debug, Clone)]
pub struct Sequence(u32);

impl Sequence {
    #[must_use]
    pub fn new(seed: u32) -> Self {
        Self(seed % 10_000)
    }

    pub fn next_id(&mut self) -> String {
        self.0 = (self.0 + 1) % 10_000;
        (20_000 + self.0).to_string()
    }
}

#[must_use]
pub fn report_topic(serial: &str) -> String {
    format!("device/{serial}/report")
}

#[must_use]
pub fn request_topic(serial: &str) -> String {
    format!("device/{serial}/request")
}

/// Ask for the full state (works unsigned, also on secured firmware).
#[must_use]
pub fn pushall(seq: &mut Sequence) -> String {
    json!({"pushing": {"sequence_id": seq.next_id(), "command": "pushall", "version": 1, "push_target": 1}}).to_string()
}

/// Firmware versions of all modules (unsigned).
#[must_use]
pub fn get_version(seq: &mut Sequence) -> String {
    json!({"info": {"sequence_id": seq.next_id(), "command": "get_version"}}).to_string()
}

/// `pause`, `resume`, `stop` — need Developer Mode.
#[must_use]
pub fn print_command(seq: &mut Sequence, command: &str) -> String {
    json!({"print": {"sequence_id": seq.next_id(), "command": command, "param": ""}}).to_string()
}

/// The printer's merged state. Reports with `msg: 1` are partial: objects merge key by key,
/// scalars overwrite, absent keys stay unchanged (never treated as zero).
#[derive(Debug, Clone, Default)]
pub struct Twin {
    state: Value,
}

impl Twin {
    /// Merge one report payload. Returns false for payloads that are not JSON objects.
    pub fn merge(&mut self, payload: &[u8]) -> bool {
        let Ok(v) = serde_json::from_slice::<Value>(payload) else {
            return false;
        };
        if !v.is_object() {
            return false;
        }
        if self.state.is_null() {
            self.state = json!({});
        }
        deep_merge(&mut self.state, v);
        true
    }

    #[must_use]
    pub fn snapshot(&self) -> Snapshot {
        let p = &self.state["print"];
        let num = |k: &str| {
            p[k].as_f64()
                .or_else(|| p[k].as_str().and_then(|s| s.parse().ok()))
        };
        let fun = p["fun"]
            .as_str()
            .and_then(|h| u64::from_str_radix(h, 16).ok());
        Snapshot {
            gcode_state: p["gcode_state"].as_str().map(str::to_string),
            percent: num("mc_percent"),
            remaining_minutes: num("mc_remaining_time"),
            layer: num("layer_num"),
            total_layers: num("total_layer_num"),
            nozzle: (num("nozzle_temper"), num("nozzle_target_temper")),
            bed: (num("bed_temper"), num("bed_target_temper")),
            nozzle_diameter: num("nozzle_diameter"),
            // bit 29 set = secured (Developer Mode off): control commands would need Bambu's key
            developer_mode: fun.map(|f| f & (1 << 29) == 0),
            job: p["subtask_name"].as_str().map(str::to_string),
        }
    }
}

fn deep_merge(into: &mut Value, from: Value) {
    match (into, from) {
        (Value::Object(a), Value::Object(b)) => {
            for (k, v) in b {
                deep_merge(a.entry(k).or_insert(Value::Null), v);
            }
        }
        (slot, v) => *slot = v,
    }
}

/// What lay3r needs from a Bambu printer's state.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Snapshot {
    pub gcode_state: Option<String>,
    pub percent: Option<f64>,
    pub remaining_minutes: Option<f64>,
    pub layer: Option<f64>,
    pub total_layers: Option<f64>,
    pub nozzle: (Option<f64>, Option<f64>),
    pub bed: (Option<f64>, Option<f64>),
    pub nozzle_diameter: Option<f64>,
    /// `Some(true)`: full control possible. `Some(false)`: monitor-only (ADR-013).
    pub developer_mode: Option<bool>,
    pub job: Option<String>,
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn sequence_ids_are_strings_in_range_and_wrap() {
        let mut s = Sequence::new(9_998);
        assert_eq!(s.next_id(), "29999");
        assert_eq!(s.next_id(), "20000");
    }

    #[test]
    fn pushall_has_the_studio_shape() {
        let v: Value = serde_json::from_str(&pushall(&mut Sequence::new(0))).unwrap();
        assert_eq!(v["pushing"]["command"], "pushall");
        assert_eq!(v["pushing"]["sequence_id"], "20001");
        assert_eq!(v["pushing"]["push_target"], 1);
    }

    #[test]
    fn partial_reports_merge_into_the_full_state() {
        let mut t = Twin::default();
        t.merge(br#"{"print":{"msg":0,"gcode_state":"RUNNING","mc_percent":10,"nozzle_temper":219.5,"nozzle_target_temper":220,"bed_temper":60,"nozzle_diameter":"0.4","fun":"3EC1AFFF9CFF"}}"#);
        t.merge(br#"{"print":{"msg":1,"mc_percent":11}}"#);
        let s = t.snapshot();
        assert_eq!(s.percent, Some(11.0));
        assert_eq!(
            s.gcode_state.as_deref(),
            Some("RUNNING"),
            "absent keys stay unchanged"
        );
        assert_eq!(s.nozzle, (Some(219.5), Some(220.0)));
        assert_eq!(s.nozzle_diameter, Some(0.4));
    }

    #[test]
    fn developer_mode_from_fun_bit_29() {
        let mut t = Twin::default();
        t.merge(br#"{"print":{"fun":"20000000"}}"#);
        assert_eq!(
            t.snapshot().developer_mode,
            Some(false),
            "bit 29 set = secured"
        );
        t.merge(br#"{"print":{"fun":"0"}}"#);
        assert_eq!(t.snapshot().developer_mode, Some(true));
    }

    #[test]
    fn junk_reports_are_ignored() {
        let mut t = Twin::default();
        assert!(!t.merge(b"not json"));
        assert!(!t.merge(b"[1,2]"));
        assert_eq!(t.snapshot(), Snapshot::default());
    }
}

//! Printer profiles and print settings understood by the native core.
//!
//! This is the *typed core* of a profile (Cynefin constraint for ProfileEngine): the values the
//! slicer needs. Vendor and user profiles are resolved into these structs by ProfileEngine.

/// What the printer is: bed, kinematics limits, firmware flavour and its start/end G-code.
#[derive(Debug, Clone, PartialEq)]
pub struct PrinterProfile {
    pub id: &'static str,
    pub name: &'static str,
    /// Printable area in mm, origin at the front-left corner.
    pub bed: [f64; 2],
    pub max_z: f64,
    pub nozzle_diameter: f64,
    pub filament_diameter: f64,
    pub retract_length: f64,
    pub retract_speed: f64,
    /// Start G-code template. Placeholders: `[first_layer_temperature]`, `[first_layer_bed_temperature]`.
    pub start_gcode: &'static str,
    /// End G-code template. Placeholders: `[park_z]`.
    pub end_gcode: &'static str,
}

impl PrinterProfile {
    /// Original Prusa i3 MK3S+ with stock firmware (D-1).
    #[must_use]
    pub fn prusa_mk3s() -> Self {
        Self {
            id: "prusa-mk3s",
            name: "Original Prusa i3 MK3S+",
            bed: [250.0, 210.0],
            max_z: 210.0,
            nozzle_diameter: 0.4,
            filament_diameter: 1.75,
            retract_length: 0.8,
            retract_speed: 35.0,
            start_gcode: "M862.3 P \"MK3S\" ; printer model check\n\
G90 ; absolute coordinates\n\
M83 ; relative extrusion\n\
M104 S[first_layer_temperature]\n\
M140 S[first_layer_bed_temperature]\n\
M190 S[first_layer_bed_temperature]\n\
M109 S[first_layer_temperature]\n\
G28 W ; home without mesh bed levelling\n\
G80 ; mesh bed levelling\n\
G1 Z0.2 F720\n\
G1 Y-3 F1000 ; outside the print area\n\
G92 E0\n\
G1 X60 E9 F1000 ; intro line\n\
G1 X100 E12.5 F1000\n\
G92 E0\n",
            end_gcode: "G1 Z[park_z] F720 ; lift\n\
G1 X0 Y200 F3600 ; park\n\
G4 ; wait\n\
M104 S0\n\
M140 S0\n\
M107\n\
M84\n",
        }
    }

    /// Creality Ender 5 Pro with stock firmware, Micro Swiss direct drive (D-1).
    #[must_use]
    pub fn ender5_pro() -> Self {
        Self {
            id: "creality-ender5-pro",
            name: "Creality Ender 5 Pro",
            bed: [220.0, 220.0],
            max_z: 300.0,
            nozzle_diameter: 0.4,
            filament_diameter: 1.75,
            retract_length: 0.8,
            retract_speed: 35.0,
            start_gcode: "G90 ; absolute coordinates\n\
M83 ; relative extrusion\n\
M140 S[first_layer_bed_temperature]\n\
M104 S[first_layer_temperature]\n\
M190 S[first_layer_bed_temperature]\n\
M109 S[first_layer_temperature]\n\
G28 ; home\n\
G1 Z2.0 F3000\n\
G1 X0.1 Y20 Z0.3 F5000\n\
G1 X0.1 Y200 Z0.3 E15 F1500 ; purge line\n\
G1 X0.4 Y200 Z0.3 F5000\n\
G1 X0.4 Y20 Z0.3 E15 F1500\n\
G1 Z2.0 F3000\n",
            end_gcode: "G1 Z[park_z] F600 ; lift\n\
G1 X0 Y220 F3000 ; present the bed\n\
M104 S0\n\
M140 S0\n\
M107\n\
M84\n",
        }
    }
}

/// Speeds in mm/s.
#[derive(Debug, Clone, PartialEq)]
pub struct Speeds {
    pub outer_wall: f64,
    pub inner_wall: f64,
    pub solid_infill: f64,
    pub sparse_infill: f64,
    pub first_layer: f64,
    pub skirt: f64,
    pub travel: f64,
}

/// What the user chose (after ProfileEngine resolved intent + filament + process).
#[derive(Debug, Clone, PartialEq)]
pub struct PrintSettings {
    pub layer_height: f64,
    pub first_layer_height: f64,
    /// Extrusion width in mm (typically 1.125 × nozzle).
    pub line_width: f64,
    pub perimeters: u32,
    pub top_layers: u32,
    pub bottom_layers: u32,
    /// Sparse infill density, 0.0..=1.0.
    pub infill_density: f64,
    pub infill_angle_deg: f64,
    pub skirt_loops: u32,
    pub skirt_distance: f64,
    pub nozzle_temperature: u32,
    pub first_layer_nozzle_temperature: u32,
    pub bed_temperature: u32,
    pub first_layer_bed_temperature: u32,
    /// Part cooling fan, 0.0..=1.0, switched on from `fan_from_layer`.
    pub fan: f64,
    pub fan_from_layer: usize,
    /// Travels shorter than this are not retracted.
    pub min_travel_for_retraction: f64,
    /// How far the infill reaches into the innermost perimeter, as a fraction of the line width.
    pub infill_overlap: f64,
    pub speeds: Speeds,
}

impl PrintSettings {
    /// "0.20 mm Standard" for PLA.
    #[must_use]
    pub fn standard_pla() -> Self {
        Self {
            layer_height: 0.2,
            first_layer_height: 0.2,
            line_width: 0.45,
            perimeters: 2,
            top_layers: 5,
            bottom_layers: 4,
            infill_density: 0.15,
            infill_angle_deg: 45.0,
            skirt_loops: 1,
            skirt_distance: 3.0,
            nozzle_temperature: 210,
            first_layer_nozzle_temperature: 215,
            bed_temperature: 60,
            first_layer_bed_temperature: 60,
            fan: 1.0,
            fan_from_layer: 1,
            min_travel_for_retraction: 1.5,
            infill_overlap: 0.15,
            speeds: Speeds {
                outer_wall: 35.0,
                inner_wall: 60.0,
                solid_infill: 60.0,
                sparse_infill: 90.0,
                first_layer: 20.0,
                skirt: 30.0,
                travel: 150.0,
            },
        }
    }

    /// Reject settings that cannot print (they would produce nonsense G-code).
    pub fn validate(&self, printer: &PrinterProfile) -> Result<(), String> {
        let n = printer.nozzle_diameter;
        let checks = [
            (
                self.layer_height > 0.0 && self.layer_height <= 0.8 * n,
                "layer height must be > 0 and ≤ 80 % of the nozzle",
            ),
            (
                self.first_layer_height > 0.0 && self.first_layer_height <= 0.8 * n,
                "first layer height must be > 0 and ≤ 80 % of the nozzle",
            ),
            (
                self.line_width >= n * 0.8 && self.line_width <= n * 2.0,
                "line width must be between 0.8 and 2 × the nozzle",
            ),
            (
                (0.0..=1.0).contains(&self.infill_density),
                "infill density must be between 0 and 100 %",
            ),
            (self.perimeters >= 1, "at least one perimeter is needed"),
            (
                (0.0..=1.0).contains(&self.fan),
                "fan must be between 0 and 100 %",
            ),
        ];
        match checks.iter().find(|(ok, _)| !ok) {
            Some((_, msg)) => Err((*msg).to_string()),
            None => Ok(()),
        }
    }
}

/// Extrusion geometry following the Slic3r flow model: a rectangle with semicircular ends.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flow {
    pub width: f64,
    pub height: f64,
}

impl Flow {
    /// Cross-section area of the extruded bead in mm².
    #[must_use]
    pub fn area(&self) -> f64 {
        (self.width - self.height) * self.height
            + std::f64::consts::PI * (self.height / 2.0).powi(2)
    }

    /// Centre-to-centre distance of adjacent lines so that they touch without gaps or overlap.
    #[must_use]
    pub fn spacing(&self) -> f64 {
        self.width - self.height * (1.0 - std::f64::consts::FRAC_PI_4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flow_spacing_times_height_equals_area() {
        let f = Flow {
            width: 0.45,
            height: 0.2,
        };
        assert!((f.spacing() * f.height - f.area()).abs() < 1e-12);
    }

    #[test]
    fn standard_settings_are_valid_for_both_serial_printers() {
        let s = PrintSettings::standard_pla();
        assert_eq!(s.validate(&PrinterProfile::prusa_mk3s()), Ok(()));
        assert_eq!(s.validate(&PrinterProfile::ender5_pro()), Ok(()));
    }

    #[test]
    fn too_thick_layers_are_rejected() {
        let s = PrintSettings {
            layer_height: 0.4,
            ..PrintSettings::standard_pla()
        };
        assert!(s.validate(&PrinterProfile::prusa_mk3s()).is_err());
    }
}

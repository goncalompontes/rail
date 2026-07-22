use std::io::Write;

use super::super::ir::*;
use super::escape::escape_c_string;

pub fn render_definition(def: &ExrailDefinition, w: &mut impl Write) -> std::io::Result<()> {
    match def {
        ExrailDefinition::Turnout {
            id, addr, subaddr, ..
        } => {
            writeln!(w, "TURNOUT({}, {}, {})", id, addr, subaddr)?;
        }
        ExrailDefinition::PinTurnout { id, vpin, .. } => {
            writeln!(w, "PIN_TURNOUT({}, {})", id, vpin)?;
        }
        ExrailDefinition::ServoTurnout {
            id,
            vpin,
            active,
            inactive,
            profile,
            ..
        } => {
            writeln!(
                w,
                "SERVO_TURNOUT({}, {}, {}, {}, {})",
                id,
                vpin,
                active,
                inactive,
                super::servo_profile_str(*profile)
            )?;
        }
        ExrailDefinition::VirtualTurnout { id, .. } => {
            writeln!(w, "TURNOUT({}, 0, 0)", id)?;
        }
        ExrailDefinition::Signal {
            red, amber, green, ..
        } => {
            writeln!(w, "SIGNAL({}, {}, {})", red, amber, green)?;
        }
        ExrailDefinition::DccSignal { id, addr, subaddr } => {
            writeln!(w, "DCC_SIGNAL({}, {}, {})", id, addr, subaddr)?;
        }
        ExrailDefinition::ServoSignal {
            vpin,
            red,
            amber,
            green,
            ..
        } => {
            writeln!(w, "SERVO_SIGNAL({}, {}, {}, {})", vpin, red, amber, green)?;
        }
        ExrailDefinition::Sensor { vpin, .. } => {
            // Not `SENSOR(id, vpin)` — that macro doesn't exist in real
            // EXRAIL (confirmed against CommandStation-EX's own
            // EXRAILMacros.h via this repo's IR-level fuzzer against real
            // firmware: it broke every build that included one, with
            // "expected constructor, destructor, or type conversion
            // before '(' token"). Sensors have no separate declaration
            // step at all in real EXRAIL — AT(vpin)/AFTER(vpin)/IF(vpin)
            // reference the raw VPIN directly — so `JMRI_SENSOR(vpin)` is
            // the closest real equivalent: it exposes the vpin as a
            // JMRI-visible sensor, the only sensor-related declaration
            // macro that actually exists. `id` (this compiler's own
            // internal SensorId bookkeeping) has no real-EXRAIL
            // counterpart to render here.
            writeln!(w, "JMRI_SENSOR({})", vpin)?;
        }
        ExrailDefinition::Roster {
            id,
            name,
            functions,
        } => {
            writeln!(
                w,
                "ROSTER({}, \"{}\", \"{}\")",
                id,
                escape_c_string(name),
                escape_c_string(functions)
            )?;
        }
        ExrailDefinition::DccTurntable { id, home_angle, .. } => {
            writeln!(w, "DCC_TURNTABLE({}, {})", id, home_angle)?;
        }
        ExrailDefinition::ExtTurntable {
            id,
            vpin,
            home_angle,
            ..
        } => {
            writeln!(w, "EXTT_TURNTABLE({}, {}, {})", id, vpin, home_angle)?;
        }
        ExrailDefinition::AddTurntablePosition {
            id,
            position_id,
            value,
            angle,
            ..
        } => {
            writeln!(
                w,
                "TT_ADDPOSITION({}, {}, {}, {})",
                id, position_id, value, angle
            )?;
        }
    }
    Ok(())
}

use std::io::Write;

use super::super::ir::*;

pub fn render_definition(def: &ExrailDefinition, w: &mut impl Write) -> std::io::Result<()> {
    match def {
        ExrailDefinition::Turnout { id, addr, subaddr, .. } => {
            writeln!(w, "TURNOUT({}, {}, {})", id, addr, subaddr)?;
        }
        ExrailDefinition::PinTurnout { id, vpin, .. } => {
            writeln!(w, "PIN_TURNOUT({}, {})", id, vpin)?;
        }
        ExrailDefinition::ServoTurnout { id, vpin, active, inactive, profile, .. } => {
            writeln!(w, "SERVO_TURNOUT({}, {}, {}, {}, {})",
                id, vpin, active, inactive, super::servo_profile_str(*profile))?;
        }
        ExrailDefinition::VirtualTurnout { id, .. } => {
            writeln!(w, "TURNOUT({}, 0, 0)", id)?;
        }
        ExrailDefinition::Signal { kind, vpin, .. } => {
            writeln!(w, "SIGNAL({:?}, {})", kind, vpin)?;
        }
        ExrailDefinition::DccSignal { id, addr, subaddr } => {
            writeln!(w, "DCC_SIGNAL({}, {}, {})", id, addr, subaddr)?;
        }
        ExrailDefinition::ServoSignal { vpin, red, amber, green, .. } => {
            writeln!(w, "SERVO_SIGNAL({}, {}, {}, {})", vpin, red, amber, green)?;
        }
        ExrailDefinition::Sensor { id, vpin, .. } => {
            writeln!(w, "SENSOR({}, {})", id, vpin)?;
        }
        ExrailDefinition::Roster { id, address, name } => {
            writeln!(w, "ROSTER({}, {}, \"{}\")", id, address, name.as_deref().unwrap_or(""))?;
        }
        ExrailDefinition::DccTurntable { id, home_angle, .. } => {
            writeln!(w, "DCC_TURNTABLE({}, {})", id, home_angle)?;
        }
        ExrailDefinition::ExtTurntable { id, vpin, home_angle, .. } => {
            writeln!(w, "EXTT_TURNTABLE({}, {}, {})", id, vpin, home_angle)?;
        }
        ExrailDefinition::AddTurntablePosition { id, position_id, value, angle, .. } => {
            writeln!(w, "TT_ADDPOSITION({}, {}, {}, {})", id, position_id, value, angle)?;
        }
    }
    Ok(())
}

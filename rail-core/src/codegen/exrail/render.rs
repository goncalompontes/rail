//! EXRAIL C++ header renderer.
//!
//! This module provides the renderer that produces a `myAutomation.h` C++
//! header file from an [`ExrailProgram`](super::ir::ExrailProgram).
//!
//! The output includes:
//! - `#ifndef` / `#define` / `#include "EXRAIL2.h"` preamble
//! - Definition declarations (TURNOUT, SIGNAL, etc.)
//! - `SEQUENCE` blocks with instructions
//! - Event handler `ON*` macros
//! - `IF` / `ELSE` / `ENDIF` nested blocks
//! - `#endif` closing guard

use super::ir::{
    Definition, EventHandler, EventTrigger, ExrailProgram, IfCondition, Inst, Sequence,
};
use super::SignalKind;
use std::fmt::Write;

impl ExrailProgram {
    /// Render this EXRAIL program to a myAutomation.h C++ header.
    #[must_use]
    pub fn render(&self) -> String {
        let mut out = String::new();
        out.push_str("#ifndef myAutomation_h\n");
        out.push_str("#define myAutomation_h\n");
        out.push_str("#include \"EXRAIL2.h\"\n\n");

        for def in &self.definitions {
            render_definition(def, &mut out);
        }

        for seq in &self.sequences {
            render_sequence(seq, &mut out);
        }

        for handler in &self.event_handlers {
            render_event_handler(handler, &mut out);
        }

        out.push_str("\n#endif\n");
        out
    }
}

/// Map a [`SignalKind`] to its uppercase EXRAIL string representation.
fn signal_kind_str(kind: SignalKind) -> &'static str {
    match kind {
        SignalKind::Standard => "STANDARD",
        SignalKind::SignalH => "SIGNAL_H",
        SignalKind::Dcc => "DCC",
        SignalKind::Servo => "SERVO",
        SignalKind::Virtual => "VIRTUAL",
    }
}

/// Render a single [`Definition`] line.
fn render_definition(def: &Definition, out: &mut String) {
    match def {
        Definition::Turnout { id, pin } => {
            writeln!(out, "TURNOUT({}, {})", id.0, pin.0).unwrap();
        }
        Definition::Signal { id, kind, pin } => {
            writeln!(
                out,
                "SIGNAL({}, {}, {})",
                id.0,
                signal_kind_str(*kind),
                pin.0
            )
            .unwrap();
        }
        Definition::ServoTurnout { id, pin } => {
            writeln!(out, "SERVO_TURNOUT({}, {})", id.0, pin.0).unwrap();
        }
        Definition::PinTurnout { id, pin } => {
            writeln!(out, "PIN_TURNOUT({}, {})", id.0, pin.0).unwrap();
        }
        Definition::SignalH { id, pin } => {
            writeln!(out, "SIGNAL_H({}, {})", id.0, pin.0).unwrap();
        }
        Definition::DccSignal {
            id,
            address,
            subaddr,
        } => {
            writeln!(out, "DCC_SIGNAL({}, {}, {})", id.0, address, subaddr).unwrap();
        }
        Definition::ServoSignal { id, pin } => {
            writeln!(out, "SERVO_SIGNAL({}, {})", id.0, pin.0).unwrap();
        }
        Definition::Route { id, pin } => {
            writeln!(out, "ROUTE({}, {})", id.0, pin.0).unwrap();
        }
        Definition::Roster { id, address } => {
            writeln!(out, "ROSTER({}, {})", id.0, address).unwrap();
        }
        Definition::Automation { id } => {
            writeln!(out, "AUTOMATION({})", id.0).unwrap();
        }
    }
}

/// Render a [`Sequence`] with its SEQUENCE/END wrapper and instructions.
fn render_sequence(seq: &Sequence, out: &mut String) {
    writeln!(out, "\nSEQUENCE({})", seq.id.0).unwrap();
    render_insts(&seq.body, 1, out);
    writeln!(out, "END").unwrap();
}

/// Render an [`EventHandler`] with its ON* / END wrapper.
fn render_event_handler(handler: &EventHandler, out: &mut String) {
    let trigger_line = match &handler.trigger {
        EventTrigger::OnChange(vpin) => format!("ONCHANGE({})", vpin.0),
        EventTrigger::OnButton(vpin) => format!("ONBUTTON({})", vpin.0),
        EventTrigger::OnClose(id) => format!("ONCLOSE({})", id.0),
        EventTrigger::OnThrow(id) => format!("ONTHROW({})", id.0),
        EventTrigger::OnActivate(vpin) => format!("ONACTIVATE({})", vpin.0),
        EventTrigger::OnDeactivate(vpin) => format!("ONDEACTIVATE({})", vpin.0),
        EventTrigger::OnRed(id) => format!("ONRED({})", id.0),
        EventTrigger::OnTime { hours, minutes } => format!("ONTIME({hours}, {minutes})"),
        EventTrigger::OnClockTime { minutes } => format!("ONCLOCKTIME({minutes})"),
        EventTrigger::OnSensor(id) => format!("ONSENSOR({})", id.0),
        EventTrigger::OnBitmap(val) => format!("ONBITMAP({val})"),
    };
    writeln!(out, "\n{trigger_line}").unwrap();
    writeln!(out, "  AT({})", handler.handler.0).unwrap();
    writeln!(out, "END").unwrap();
}

/// Render a slice of instructions at a given indentation depth.
fn render_insts(insts: &[Inst], depth: usize, out: &mut String) {
    for inst in insts {
        render_inst(inst, depth, out);
    }
}

/// Render a single [`Inst`] with 2-space indentation per depth level.
fn render_inst(inst: &Inst, depth: usize, out: &mut String) {
    let indent = "  ".repeat(depth);
    match inst {
        // --- Turnout ---
        Inst::Throw(id) => writeln!(out, "{indent}THROW({})", id.0).unwrap(),
        Inst::Close(id) => writeln!(out, "{indent}CLOSE({})", id.0).unwrap(),
        Inst::ToggleTurnout(id) => writeln!(out, "{indent}TOGGLE({})", id.0).unwrap(),

        // --- Loco ---
        Inst::Fwd(id) => writeln!(out, "{indent}FWD({})", id.0).unwrap(),
        Inst::Rev(id) => writeln!(out, "{indent}REV({})", id.0).unwrap(),
        Inst::Speed(id, val) => writeln!(out, "{indent}SPEED({}, {})", id.0, val.0).unwrap(),
        Inst::SpeedUp(id, step) => {
            writeln!(out, "{indent}SPEEDUP({}, {})", id.0, step).unwrap();
        }
        Inst::SlowDown(id, step) => {
            writeln!(out, "{indent}SLOWDOWN({}, {})", id.0, step).unwrap();
        }
        Inst::SpeedRel(id, delta) => {
            writeln!(out, "{indent}SPEEDREL({}, {})", id.0, delta).unwrap();
        }
        Inst::Momentum(id, val) => {
            writeln!(out, "{indent}MOMENTUM({}, {})", id.0, val).unwrap();
        }
        Inst::InvertDirection(id) => writeln!(out, "{indent}INVERT({})", id.0).unwrap(),
        Inst::EstopAll => writeln!(out, "{indent}ESTOPALL").unwrap(),
        Inst::Forget(id) => writeln!(out, "{indent}FORGET({})", id.0).unwrap(),
        Inst::Consist { lead, trail } => {
            writeln!(out, "{indent}CONSIST({}, {})", lead.0, trail.0).unwrap();
        }

        // --- Function ---
        Inst::Fon { loco, func } => {
            writeln!(out, "{indent}FON({}, {})", loco.0, func.0).unwrap();
        }
        Inst::Foff { loco, func } => {
            writeln!(out, "{indent}FOFF({}, {})", loco.0, func.0).unwrap();
        }
        Inst::Ftoggle { loco, func } => {
            writeln!(out, "{indent}FTOGGLE({}, {})", loco.0, func.0).unwrap();
        }

        // --- Signal ---
        Inst::Red(id) => writeln!(out, "{indent}RED({})", id.0).unwrap(),
        Inst::Green(id) => writeln!(out, "{indent}GREEN({})", id.0).unwrap(),
        Inst::Amber(id) => writeln!(out, "{indent}AMBER({})", id.0).unwrap(),
        Inst::Drive(id) => writeln!(out, "{indent}DRIVE({})", id.0).unwrap(),
        Inst::WaitWhileRed(id) => writeln!(out, "{indent}WAITRED({})", id.0).unwrap(),
        Inst::Aspect(id, val) => {
            writeln!(out, "{indent}ASPECT({}, {})", id.0, val).unwrap();
        }
        Inst::DccActivate(addr) => writeln!(out, "{indent}DCC({addr})").unwrap(),

        // --- Output ---
        Inst::Set(vpin) => writeln!(out, "{indent}SET({})", vpin.0).unwrap(),
        Inst::Reset(vpin) => writeln!(out, "{indent}RESET({})", vpin.0).unwrap(),
        Inst::Blink(vpin) => writeln!(out, "{indent}BLINK({})", vpin.0).unwrap(),
        Inst::Servo {
            pin,
            position,
            profile,
            duration,
        } => {
            writeln!(
                out,
                "{indent}SERVO({}, {}, {}, {})",
                pin.0, position, profile, duration
            )
            .unwrap();
        }

        // --- Sensor Wait ---
        Inst::At(vpin) => writeln!(out, "{indent}AT({})", vpin.0).unwrap(),
        Inst::AtGte { pin, threshold } => {
            writeln!(out, "{indent}ATGTE({}, {})", pin.0, threshold).unwrap();
        }
        Inst::AtLt { pin, threshold } => {
            writeln!(out, "{indent}ATLT({}, {})", pin.0, threshold).unwrap();
        }
        Inst::After(vpin, timeout_opt) => {
            if let Some(t) = timeout_opt {
                writeln!(out, "{indent}AFTER({}, {})", vpin.0, t).unwrap();
            } else {
                writeln!(out, "{indent}AFTER({})", vpin.0).unwrap();
            }
        }

        // --- Timing ---
        Inst::Delay(secs) => writeln!(out, "{indent}DELAY({secs})").unwrap(),
        Inst::DelayMins(mins) => writeln!(out, "{indent}DELAYMINS({mins})").unwrap(),
        Inst::DelayMs(ms) => writeln!(out, "{indent}DELAYMS({ms})").unwrap(),
        Inst::RandWait(min, max) => {
            writeln!(out, "{indent}RANDWAIT({min}, {max})").unwrap();
        }

        // --- Block-structured control flow ---
        Inst::If {
            cond,
            then_body,
            else_body,
        } => {
            render_if_condition(cond, &indent, out);
            render_insts(then_body, depth + 1, out);
            if !else_body.is_empty() {
                writeln!(out, "{indent}ELSE").unwrap();
                render_insts(else_body, depth + 1, out);
            }
            writeln!(out, "{indent}ENDIF").unwrap();
        }

        // --- Subroutine ---
        Inst::Call(id) => writeln!(out, "{indent}CALL({})", id.0).unwrap(),
        Inst::Return => writeln!(out, "{indent}RETURN").unwrap(),
        Inst::Follow(id) => writeln!(out, "{indent}FOLLOW({})", id.0).unwrap(),

        // --- Task ---
        Inst::Start(id) => writeln!(out, "{indent}START({})", id.0).unwrap(),
        Inst::EndTask => writeln!(out, "{indent}ENDTASK").unwrap(),
        Inst::KillAll => writeln!(out, "{indent}KILLALL").unwrap(),
        Inst::Pause => writeln!(out, "{indent}PAUSE").unwrap(),
        Inst::Resume => writeln!(out, "{indent}RESUME").unwrap(),

        // --- Power ---
        Inst::PowerOn => writeln!(out, "{indent}POWERON").unwrap(),
        Inst::PowerOff => writeln!(out, "{indent}POWEROFF").unwrap(),
    }
}

/// Render an [`IfCondition`] as a complete IF/IFNOT/IFALL/etc. line.
fn render_if_condition(cond: &IfCondition, indent: &str, out: &mut String) {
    match cond {
        IfCondition::Active(vpin) => writeln!(out, "{indent}IF({})", vpin.0).unwrap(),
        IfCondition::NotActive(vpin) => writeln!(out, "{indent}IFNOT({})", vpin.0).unwrap(),
        IfCondition::Closed(id) => writeln!(out, "{indent}IFCLOSED({})", id.0).unwrap(),
        IfCondition::Thrown(id) => writeln!(out, "{indent}IFTHROWN({})", id.0).unwrap(),
        IfCondition::Red(id) => writeln!(out, "{indent}IFRED({})", id.0).unwrap(),
        IfCondition::Green(id) => writeln!(out, "{indent}IFGREEN({})", id.0).unwrap(),
        IfCondition::Amber(id) => writeln!(out, "{indent}IFAMBER({})", id.0).unwrap(),
        IfCondition::Gte { pin, value } => {
            writeln!(out, "{indent}IFGTE({}, {})", pin.0, value).unwrap();
        }
        IfCondition::Lt { pin, value } => {
            writeln!(out, "{indent}IFLT({}, {})", pin.0, value).unwrap();
        }
        IfCondition::Random(pct) => writeln!(out, "{indent}IFRANDOM({pct})").unwrap(),
        IfCondition::Reserved(vpin) => {
            writeln!(out, "{indent}IFRESERVED({})", vpin.0).unwrap();
        }
        IfCondition::Loco(id) => writeln!(out, "{indent}IFLOCO({})", id.0).unwrap(),
        IfCondition::Timeout(secs) => writeln!(out, "{indent}IFTIMEOUT({secs})").unwrap(),
        IfCondition::All(conds) => {
            let sub: Vec<String> = conds.iter().map(if_condition_value_str).collect();
            writeln!(out, "{indent}IFALL({})", sub.join(", ")).unwrap();
        }
        IfCondition::Any(conds) => {
            let sub: Vec<String> = conds.iter().map(if_condition_value_str).collect();
            writeln!(out, "{indent}IFANY({})", sub.join(", ")).unwrap();
        }
    }
}

/// Render an [`IfCondition`] as an inline value string (for use inside
/// `IFALL(...)` or `IFANY(...)`).
fn if_condition_value_str(cond: &IfCondition) -> String {
    match cond {
        IfCondition::Active(vpin) => format!("ACTIVE({})", vpin.0),
        IfCondition::NotActive(vpin) => format!("NOTACTIVE({})", vpin.0),
        IfCondition::Closed(id) => format!("CLOSED({})", id.0),
        IfCondition::Thrown(id) => format!("THROWN({})", id.0),
        IfCondition::Red(id) => format!("RED({})", id.0),
        IfCondition::Green(id) => format!("GREEN({})", id.0),
        IfCondition::Amber(id) => format!("AMBER({})", id.0),
        IfCondition::Gte { pin, value } => format!("GTE({}, {})", pin.0, value),
        IfCondition::Lt { pin, value } => format!("LT({}, {})", pin.0, value),
        IfCondition::Random(pct) => format!("RANDOM({pct})"),
        IfCondition::Reserved(vpin) => format!("RESERVED({})", vpin.0),
        IfCondition::Loco(id) => format!("LOCO({})", id.0),
        IfCondition::Timeout(secs) => format!("TIMEOUT({secs})"),
        IfCondition::All(conds) => {
            let sub: Vec<String> = conds.iter().map(if_condition_value_str).collect();
            format!("ALL({})", sub.join(", "))
        }
        IfCondition::Any(conds) => {
            let sub: Vec<String> = conds.iter().map(if_condition_value_str).collect();
            format!("ANY({})", sub.join(", "))
        }
    }
}

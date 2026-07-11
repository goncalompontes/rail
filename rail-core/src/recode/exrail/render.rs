//! EXRAIL C++ header renderer.
//!
//! Renders an [`ExrailProgram`] directly to a `myAutomation.h` C++ header file
//! using `std::io::Write` — no intermediate `String` allocation.
//!
//! The output includes:
//! - `#ifndef` / `#define` / `#include "EXRAIL2.h"` preamble
//! - Definition declarations (`PIN_TURNOUT`, `SIGNAL`, etc.)
//! - `SEQUENCE`/`ROUTE`/`AUTOMATION` blocks with instructions
//! - Event handler `ON*` macros
//! - `IF` / `ELSE` / `ENDIF` nested blocks
//! - `#endif` closing guard

use std::io::Write;
use std::path::Path;

use super::ir::*;

impl ExrailProgram {
    /// Render this EXRAIL program to a C++ header file at `path`.
    ///
    /// Writes directly to the file — no intermediate `String` allocation.
    pub fn write_to_file(&self, path: impl AsRef<Path>) -> std::io::Result<()> {
        let mut file = std::fs::File::create(path.as_ref())?;
        self.write(&mut file)
    }

    /// Render this EXRAIL program into any `std::io::Write` sink.
    ///
    /// This is the core rendering method. Use it to write to files,
    /// buffers, stdout, or any other `Write` implementation.
    pub fn write(&self, w: &mut impl Write) -> std::io::Result<()> {
        writeln!(w, "#ifndef myAutomation_h")?;
        writeln!(w, "#define myAutomation_h")?;
        writeln!(w, "#include \"EXRAIL2.h\"")?;
        writeln!(w)?;

        for item in &self.items {
            match item {
                ExrailItem::HalIgnoreDefaults => {
                    writeln!(w, "HAL_IGNORE_DEFAULTS")?;
                }
                ExrailItem::Hal(hal) => {
                    writeln!(w, "HAL({}, 0x{:02X}, {}, {})",
                        hal.device_type, hal.address, hal.pin_count, hal.board_number)?;
                }
                ExrailItem::Definition(def) => render_definition(def, w)?,
                ExrailItem::Sequence(seq) => render_sequence(seq, w)?,
                ExrailItem::EventHandler(handler) => render_event_handler(handler, w)?,
            }
        }

        writeln!(w)?;
        writeln!(w, "#endif")?;
        Ok(())
    }
}

fn servo_profile_str(profile: ServoProfile) -> &'static str {
    match profile {
        ServoProfile::Instant => "INSTANT",
        ServoProfile::Fast => "FAST",
        ServoProfile::Medium => "MEDIUM",
        ServoProfile::Slow => "SLOW",
        ServoProfile::Bounce => "BOUNCE",
    }
}

fn render_definition(def: &ExrailDefinition, w: &mut impl Write) -> std::io::Result<()> {
    match def {
        ExrailDefinition::Turnout { id, addr, subaddr, .. } => {
            writeln!(w, "TURNOUT({}, {}, {})", id, addr, subaddr)?;
        }
        ExrailDefinition::PinTurnout { id, vpin, .. } => {
            writeln!(w, "PIN_TURNOUT({}, {})", id, vpin)?;
        }
        ExrailDefinition::ServoTurnout { id, vpin, active, inactive, profile, .. } => {
            writeln!(w, "SERVO_TURNOUT({}, {}, {}, {}, {})",
                id, vpin, active, inactive, servo_profile_str(*profile))?;
        }
        ExrailDefinition::VirtualTurnout { id, .. } => {
            writeln!(w, "TURNOUT({}, 0, 0)", id)?;
        }
        ExrailDefinition::Signal { red_pin, amber_pin, green_pin } => {
            writeln!(w, "SIGNAL({}, {}, {})", red_pin, amber_pin, green_pin)?;
        }
        ExrailDefinition::DccSignal { id, addr, subaddr } => {
            writeln!(w, "DCC_SIGNAL({}, {}, {})", id, addr, subaddr)?;
        }
        ExrailDefinition::ServoSignal { vpin, red, amber, green, .. } => {
            writeln!(w, "SERVO_SIGNAL({}, {}, {}, {})", vpin, red, amber, green)?;
        }
        ExrailDefinition::Roster { id, name, func_map } => {
            writeln!(w, "ROSTER({}, \"{}\", \"{}\")", id, name, func_map)?;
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

fn render_sequence(seq: &ExrailSequence, w: &mut impl Write) -> std::io::Result<()> {
    match seq {
        ExrailSequence::Sequence { id, block } => {
            writeln!(w)?;
            writeln!(w, "SEQUENCE({})", id)?;
            render_block(block, 1, w)?;
            writeln!(w, "DONE")?;
        }
        ExrailSequence::Route { id, description, block } => {
            writeln!(w)?;
            if let Some(desc) = description {
                writeln!(w, "ROUTE({}, \"{}\")", id, desc)?;
            } else {
                writeln!(w, "ROUTE({})", id)?;
            }
            render_block(block, 1, w)?;
            writeln!(w, "DONE")?;
        }
        ExrailSequence::Automation { id, description, block } => {
            writeln!(w)?;
            if let Some(desc) = description {
                writeln!(w, "AUTOMATION({}, \"{}\")", id, desc)?;
            } else {
                writeln!(w, "AUTOMATION({})", id)?;
            }
            render_block(block, 1, w)?;
            writeln!(w, "DONE")?;
        }
    }
    Ok(())
}

fn render_block(block: &ExrailBlock, depth: usize, w: &mut impl Write) -> std::io::Result<()> {
    for stmt in &block.stmts {
        render_stmt(stmt, depth, w)?;
    }
    Ok(())
}

fn render_stmt(stmt: &ExrailStmt, depth: usize, w: &mut impl Write) -> std::io::Result<()> {
    let indent = "  ".repeat(depth);
    match stmt {
        ExrailStmt::Turnout(cmd) => match cmd {
            TurnoutCommand::Throw { turnout_id } => writeln!(w, "{indent}THROW({})", turnout_id)?,
            TurnoutCommand::Close { turnout_id } => writeln!(w, "{indent}CLOSE({})", turnout_id)?,
            TurnoutCommand::Toggle { turnout_id } => writeln!(w, "{indent}TOGGLE_TURNOUT({})", turnout_id)?,
        },
        ExrailStmt::Signal(cmd) => match cmd {
            SignalCommand::Red { signal_id } => writeln!(w, "{indent}RED({})", signal_id)?,
            SignalCommand::Amber { signal_id } => writeln!(w, "{indent}AMBER({})", signal_id)?,
            SignalCommand::Green { signal_id } => writeln!(w, "{indent}GREEN({})", signal_id)?,
            SignalCommand::Drive { signal_id } => writeln!(w, "{indent}DRIVE({})", signal_id)?,
            SignalCommand::Aspect { signal_id, value } => writeln!(w, "{indent}ASPECT({}, {})", signal_id, value)?,
            SignalCommand::WaitRed { signal_id } => writeln!(w, "{indent}WAITRED({})", signal_id)?,
        },
        ExrailStmt::Loco(cmd) => match cmd {
            LocoCommand::Fwd { speed } => writeln!(w, "{indent}FWD({})", speed)?,
            LocoCommand::Rev { speed } => writeln!(w, "{indent}REV({})", speed)?,
            LocoCommand::SetSpeed { speed } => writeln!(w, "{indent}SPEED({})", speed)?,
            LocoCommand::Stop => writeln!(w, "{indent}STOP")?,
            LocoCommand::EStopAll => writeln!(w, "{indent}ESTOP")?,
            LocoCommand::SpeedUp { steps } => writeln!(w, "{indent}SPEEDUP({})", steps)?,
            LocoCommand::SlowDown { steps } => writeln!(w, "{indent}SLOWDOWN({})", steps)?,
            LocoCommand::SpeedRel { delta } => writeln!(w, "{indent}SPEEDREL({})", delta)?,
            LocoCommand::Momentum { value } => writeln!(w, "{indent}MOMENTUM({})", value)?,
            LocoCommand::Invert => writeln!(w, "{indent}INVERT_DIRECTION")?,
            LocoCommand::SaveSpeed => writeln!(w, "{indent}SAVE_SPEED")?,
            LocoCommand::RestoreSpeed => writeln!(w, "{indent}RESTORE_SPEED")?,
            LocoCommand::Forget => writeln!(w, "{indent}FORGET")?,
        },
        ExrailStmt::ExplicitLoco(cmd) => match cmd {
            ExplicitLocoCommand::Fwd { loco_id, speed } => writeln!(w, "{indent}LOCO({}).FWD({})", loco_id, speed)?,
            ExplicitLocoCommand::Rev { loco_id, speed } => writeln!(w, "{indent}LOCO({}).REV({})", loco_id, speed)?,
            ExplicitLocoCommand::SetSpeed { loco_id, speed } => writeln!(w, "{indent}LOCO({}).SPEED({})", loco_id, speed)?,
            ExplicitLocoCommand::Stop { loco_id } => writeln!(w, "{indent}LOCO({}).STOP()", loco_id)?,
            ExplicitLocoCommand::EStop { loco_id } => writeln!(w, "{indent}LOCO({}).ESTOP()", loco_id)?,
            ExplicitLocoCommand::SetLoco { loco_id } => writeln!(w, "{indent}SETLOCO({})", loco_id)?,
            ExplicitLocoCommand::SpeedUp { loco_id, steps } => writeln!(w, "{indent}LOCO({}).SPEEDUP({})", loco_id, steps)?,
            ExplicitLocoCommand::SlowDown { loco_id, steps } => writeln!(w, "{indent}LOCO({}).SLOWDOWN({})", loco_id, steps)?,
            ExplicitLocoCommand::SpeedRel { loco_id, delta } => writeln!(w, "{indent}LOCO({}).SPEEDREL({})", loco_id, delta)?,
            ExplicitLocoCommand::Momentum { loco_id, value } => writeln!(w, "{indent}LOCO({}).MOMENTUM({})", loco_id, value)?,
            ExplicitLocoCommand::Invert { loco_id } => writeln!(w, "{indent}LOCO({}).INVERT()", loco_id)?,
            ExplicitLocoCommand::SaveSpeed { loco_id } => writeln!(w, "{indent}LOCO({}).SAVESPEED()", loco_id)?,
            ExplicitLocoCommand::RestoreSpeed { loco_id } => writeln!(w, "{indent}LOCO({}).RESTORESPEED()", loco_id)?,
            ExplicitLocoCommand::Forget { loco_id } => writeln!(w, "{indent}LOCO({}).FORGET()", loco_id)?,
        },
        ExrailStmt::Function(cmd) => match cmd {
            FunctionCommand::On { loco_id, func } => writeln!(w, "{indent}FON({}, {})", loco_id, func)?,
            FunctionCommand::Off { loco_id, func } => writeln!(w, "{indent}FOFF({}, {})", loco_id, func)?,
            FunctionCommand::Toggle { loco_id, func } => writeln!(w, "{indent}FTOGGLE({}, {})", loco_id, func)?,
        },
        ExrailStmt::RemoteLoco(cmd) => match cmd {
            RemoteLocoCommand::Fwd { loco_id, speed } => writeln!(w, "{indent}REMOTELOCO({}).FWD({})", loco_id, speed)?,
            RemoteLocoCommand::Rev { loco_id, speed } => writeln!(w, "{indent}REMOTELOCO({}).REV({})", loco_id, speed)?,
            RemoteLocoCommand::Fon { loco_id, func } => writeln!(w, "{indent}REMOTELOCO({}).FON({})", loco_id, func)?,
            RemoteLocoCommand::Foff { loco_id, func } => writeln!(w, "{indent}REMOTELOCO({}).FOFF({})", loco_id, func)?,
            RemoteLocoCommand::Ftoggle { loco_id, func } => writeln!(w, "{indent}REMOTELOCO({}).FTOGGLE({})", loco_id, func)?,
            RemoteLocoCommand::SaveSpeed { loco_id } => writeln!(w, "{indent}REMOTELOCO({}).SAVESPEED()", loco_id)?,
            RemoteLocoCommand::RestoreSpeed { loco_id } => writeln!(w, "{indent}REMOTELOCO({}).RESTORESPEED()", loco_id)?,
        },
        ExrailStmt::Pin(cmd) => match cmd {
            PinCommand::Set { vpin } => writeln!(w, "{indent}SET({})", vpin)?,
            PinCommand::Reset { vpin } => writeln!(w, "{indent}RESET({})", vpin)?,
            PinCommand::Blink { vpin, on_ms, off_ms } => writeln!(w, "{indent}BLINK({}, {}, {})", vpin, on_ms, off_ms)?,
            PinCommand::Fade { vpin, value, ms } => writeln!(w, "{indent}FADE({}, {}, {})", vpin, value, ms)?,
            PinCommand::Servo { vpin, position, profile } => {
                writeln!(w, "{indent}SERVO({}, {}, {})", vpin, position, servo_profile_str(*profile))?;
            }
            PinCommand::Latch { vpin } => writeln!(w, "{indent}LATCH({})", vpin)?,
            PinCommand::Unlatch { vpin } => writeln!(w, "{indent}UNLATCH({})", vpin)?,
        },
        ExrailStmt::Timing(cmd) => match cmd {
            TimingCommand::Delay { ms } => writeln!(w, "{indent}DELAY({})", ms)?,
            TimingCommand::DelayMins { mins } => writeln!(w, "{indent}DELAYMINS({})", mins)?,
            TimingCommand::DelayMs { ms } => writeln!(w, "{indent}DELAYMS({})", ms)?,
            TimingCommand::RandWait { min_ms, max_ms } => writeln!(w, "{indent}RANDWAIT({}, {})", min_ms, max_ms)?,
        },
        ExrailStmt::Wait(cmd) => match cmd {
            WaitCommand::At { vpin } => writeln!(w, "{indent}AT({})", vpin)?,
            WaitCommand::After { vpin, debounce_ms: None } => writeln!(w, "{indent}AFTER({})", vpin)?,
            WaitCommand::After { vpin, debounce_ms: Some(ms) } => writeln!(w, "{indent}AFTER({}, {})", vpin, ms)?,
            WaitCommand::AtGte { vpin, value } => writeln!(w, "{indent}ATGTE({}, {})", vpin, value)?,
            WaitCommand::AtLt { vpin, value } => writeln!(w, "{indent}ATLT({}, {})", vpin, value)?,
            WaitCommand::AtTimeout { vpin, timeout_ms } => writeln!(w, "{indent}ATTIMEOUT({}, {})", vpin, timeout_ms)?,
            WaitCommand::WaitRed { signal_id } => writeln!(w, "{indent}WAITRED({})", signal_id)?,
            WaitCommand::WaitAmber { signal_id } => writeln!(w, "{indent}WAITAMBER({})", signal_id)?,
            WaitCommand::WaitGreen { signal_id } => writeln!(w, "{indent}WAITGREEN({})", signal_id)?,
            WaitCommand::WaitForTt { turntable_id } => writeln!(w, "{indent}WAITFORTT({})", turntable_id)?,
        },
        ExrailStmt::ControlFlow(cmd) => match cmd {
            ControlFlowCommand::Call { sequence_id } => writeln!(w, "{indent}CALL({})", sequence_id)?,
            ControlFlowCommand::Return => writeln!(w, "{indent}RETURN")?,
            ControlFlowCommand::Follow { sequence_id } => writeln!(w, "{indent}FOLLOW({})", sequence_id)?,
            ControlFlowCommand::Start { sequence_id } => writeln!(w, "{indent}START({})", sequence_id)?,
            ControlFlowCommand::EndTask => writeln!(w, "{indent}ENDTASK")?,
            ControlFlowCommand::Pause => writeln!(w, "{indent}PAUSE")?,
            ControlFlowCommand::Resume => writeln!(w, "{indent}RESUME")?,
            ControlFlowCommand::KillAll => writeln!(w, "{indent}KILLALL")?,
        },
        ExrailStmt::TrackPower(cmd) => match cmd {
            TrackPowerCommand::PowerOn => writeln!(w, "{indent}POWERON")?,
            TrackPowerCommand::PowerOff => writeln!(w, "{indent}POWEROFF")?,
        },
        ExrailStmt::BlockManagement(cmd) => match cmd {
            BlockManagementCommand::Reserve { block_id } => writeln!(w, "{indent}RESERVE({})", block_id)?,
            BlockManagementCommand::Free { block_id } => writeln!(w, "{indent}FREE({})", block_id)?,
            BlockManagementCommand::FreeAll => writeln!(w, "{indent}FREEALL")?,
        },
        ExrailStmt::Stash(cmd) => match cmd {
            StashCommand::Stash { stash_id } => writeln!(w, "{indent}STASH({})", stash_id)?,
            StashCommand::PickupStash { stash_id } => writeln!(w, "{indent}PICKUPSTASH({})", stash_id)?,
            StashCommand::ClearStash { stash_id } => writeln!(w, "{indent}CLEARSTASH({})", stash_id)?,
            StashCommand::ClearAllStash => writeln!(w, "{indent}CLEARALLSTASH")?,
            StashCommand::ClearAnyStash => writeln!(w, "{indent}CLEARANYSTASH")?,
        },
        ExrailStmt::Route(cmd) => match cmd {
            RouteCommand::SetActive { route_id } => writeln!(w, "{indent}ROUTE({}).ACTIVE()", route_id)?,
            RouteCommand::SetInactive { route_id } => writeln!(w, "{indent}ROUTE({}).INACTIVE()", route_id)?,
            RouteCommand::SetHidden { route_id } => writeln!(w, "{indent}ROUTE({}).HIDDEN()", route_id)?,
            RouteCommand::SetDisabled { route_id } => writeln!(w, "{indent}ROUTE({}).DISABLED()", route_id)?,
            RouteCommand::SetCaption { route_id, caption } => writeln!(w, "{indent}ROUTE({}).CAPTION(\"{}\")", route_id, caption)?,
        },
        ExrailStmt::Consist(cmd) => match cmd {
            ConsistCommand::Build { lead_id, trail_id } => writeln!(w, "{indent}CONSIST({}, {})", lead_id, trail_id)?,
            ConsistCommand::Break => writeln!(w, "{indent}CONSIST_BREAK")?,
        },
        ExrailStmt::Output(cmd) => match cmd {
            OutputCommand::Print { text } => writeln!(w, "{indent}PRINT(\"{}\")", text)?,
            OutputCommand::Serial { text } => writeln!(w, "{indent}SERIAL(\"{}\")", text)?,
            OutputCommand::Broadcast { text } => writeln!(w, "{indent}BROADCAST(\"{}\")", text)?,
            OutputCommand::WithThrottle { text } => writeln!(w, "{indent}WITHROTTLE(\"{}\")", text)?,
            OutputCommand::Lcd { row, text } => writeln!(w, "{indent}LCD({}, \"{}\")", row, text)?,
            OutputCommand::Screen { display, row, text } => writeln!(w, "{indent}SCREEN({}, {}, \"{}\")", display, row, text)?,
            OutputCommand::Message { text } => writeln!(w, "{indent}MESSAGE(\"{}\")", text)?,
            OutputCommand::Parse { text } => writeln!(w, "{indent}PARSE(\"{}\")", text)?,
        },
        ExrailStmt::Dcc(cmd) => match cmd {
            DccCommand::Activate { address } => writeln!(w, "{indent}DCC({})", address)?,
            DccCommand::ReadLoco => writeln!(w, "{indent}READLOCO")?,
            DccCommand::Join => writeln!(w, "{indent}JOIN")?,
            DccCommand::Unjoin => writeln!(w, "{indent}UNJOIN")?,
            DccCommand::Pom { loco_id, cv, value } => writeln!(w, "{indent}POM({}, {}, {})", loco_id, cv, value)?,
        },
        ExrailStmt::Sound(cmd) => match cmd {
            SoundCommand::PlayTrack { vpin, track, volume } => writeln!(w, "{indent}PLAYTRACK({}, {}, {})", vpin, track, volume)?,
            SoundCommand::PlayRepeat { vpin, track, volume } => writeln!(w, "{indent}PLAYREPEAT({}, {}, {})", vpin, track, volume)?,
            SoundCommand::PlayStop { vpin } => writeln!(w, "{indent}PLAYSTOP({})", vpin)?,
            SoundCommand::PlayPause { vpin } => writeln!(w, "{indent}PLAYPAUSE({})", vpin)?,
            SoundCommand::PlayResume { vpin } => writeln!(w, "{indent}PLAYRESUME({})", vpin)?,
            SoundCommand::PlayReset { vpin } => writeln!(w, "{indent}PLAYRESET({})", vpin)?,
            SoundCommand::PlayVolume { vpin, volume } => writeln!(w, "{indent}PLAYVOLUME({}, {})", vpin, volume)?,
            SoundCommand::PlayEq { vpin, eq } => writeln!(w, "{indent}PLAYEQ({}, \"{}\")", vpin, eq)?,
            SoundCommand::PlayFolder { vpin, folder } => writeln!(w, "{indent}PLAYFOLDER({}, {})", vpin, folder)?,
        },
        ExrailStmt::Lcc(cmd) => match cmd {
            LccCommand::Send { event_id } => writeln!(w, "{indent}LCC_SEND({})", event_id)?,
            LccCommand::SendWithSender { sender_id, event_id } => writeln!(w, "{indent}LCC_SEND({}, {})", sender_id, event_id)?,
            LccCommand::AccOn { event_id } => writeln!(w, "{indent}LCC_ACCON({})", event_id)?,
            LccCommand::AccOff { event_id } => writeln!(w, "{indent}LCC_ACCOFF({})", event_id)?,
        },
        ExrailStmt::If { condition, then_block, else_block } => {
            render_if_condition(condition, &indent, w)?;
            render_block(then_block, depth + 1, w)?;
            if !else_block.stmts.is_empty() {
                writeln!(w, "{indent}ELSE")?;
                render_block(else_block, depth + 1, w)?;
            }
            writeln!(w, "{indent}ENDIF")?;
        }
    }
    Ok(())
}

fn render_if_condition(cond: &IfCondition, indent: &str, w: &mut impl Write) -> std::io::Result<()> {
    match cond {
        IfCondition::Active { vpin } => writeln!(w, "{indent}IF({})", vpin)?,
        IfCondition::NotActive { vpin } => writeln!(w, "{indent}IFNOT({})", vpin)?,
        IfCondition::Closed { turnout_id } => writeln!(w, "{indent}IFCLOSED({})", turnout_id)?,
        IfCondition::Thrown { turnout_id } => writeln!(w, "{indent}IFTHROWN({})", turnout_id)?,
        IfCondition::Red { signal_id } => writeln!(w, "{indent}IFRED({})", signal_id)?,
        IfCondition::Amber { signal_id } => writeln!(w, "{indent}IFAMBER({})", signal_id)?,
        IfCondition::Green { signal_id } => writeln!(w, "{indent}IFGREEN({})", signal_id)?,
        IfCondition::Gte { vpin, value } => writeln!(w, "{indent}IFGTE({}, {})", vpin, value)?,
        IfCondition::Lt { vpin, value } => writeln!(w, "{indent}IFLT({}, {})", vpin, value)?,
        IfCondition::Random { percent } => writeln!(w, "{indent}IFRANDOM({})", percent)?,
        IfCondition::Timeout => writeln!(w, "{indent}IFTIMEOUT")?,
        IfCondition::Reserved { block_id } => writeln!(w, "{indent}IFRESERVED({})", block_id)?,
        IfCondition::Loco { loco_id } => writeln!(w, "{indent}IFLOCO({})", loco_id)?,
        IfCondition::Stash { stash_id } => writeln!(w, "{indent}IFSTASH({})", stash_id)?,
        IfCondition::StashedHere { stash_id } => writeln!(w, "{indent}IFSTASHEDHERE({})", stash_id)?,
        IfCondition::BitmapAll { vpin, mask } => writeln!(w, "{indent}IFBITMAPALL({}, {})", vpin, mask)?,
        IfCondition::BitmapAny { vpin, mask } => writeln!(w, "{indent}IFBITMAPANY({}, {})", vpin, mask)?,
        IfCondition::RouteActive { route_id } => writeln!(w, "{indent}IFROUTEACTIVE({})", route_id)?,
        IfCondition::RouteInactive { route_id } => writeln!(w, "{indent}IFROUTEINACTIVE({})", route_id)?,
        IfCondition::RouteHidden { route_id } => writeln!(w, "{indent}IFROUTEHIDDEN({})", route_id)?,
        IfCondition::RouteDisabled { route_id } => writeln!(w, "{indent}IFROUTEDISABLED({})", route_id)?,
        IfCondition::TtPosition { turntable_id, position } => {
            writeln!(w, "{indent}IFTTPOSITION({}, {})", turntable_id, position)?
        }
        IfCondition::All { conditions } => {
            write!(w, "{indent}IFALL(")?;
            for (i, sub) in conditions.iter().enumerate() {
                if i > 0 { write!(w, ", ")?; }
                render_if_condition_inline(sub, w)?;
            }
            writeln!(w, ")")?;
        }
        IfCondition::Any { conditions } => {
            write!(w, "{indent}IFANY(")?;
            for (i, sub) in conditions.iter().enumerate() {
                if i > 0 { write!(w, ", ")?; }
                render_if_condition_inline(sub, w)?;
            }
            writeln!(w, ")")?;
        }
    }
    Ok(())
}

fn render_if_condition_inline(cond: &IfCondition, w: &mut impl Write) -> std::io::Result<()> {
    match cond {
        IfCondition::Active { vpin } => write!(w, "ACTIVE({})", vpin)?,
        IfCondition::NotActive { vpin } => write!(w, "NOTACTIVE({})", vpin)?,
        IfCondition::Closed { turnout_id } => write!(w, "CLOSED({})", turnout_id)?,
        IfCondition::Thrown { turnout_id } => write!(w, "THROWN({})", turnout_id)?,
        IfCondition::Red { signal_id } => write!(w, "RED({})", signal_id)?,
        IfCondition::Amber { signal_id } => write!(w, "AMBER({})", signal_id)?,
        IfCondition::Green { signal_id } => write!(w, "GREEN({})", signal_id)?,
        IfCondition::Gte { vpin, value } => write!(w, "GTE({}, {})", vpin, value)?,
        IfCondition::Lt { vpin, value } => write!(w, "LT({}, {})", vpin, value)?,
        IfCondition::Random { percent } => write!(w, "RANDOM({})", percent)?,
        IfCondition::Timeout => write!(w, "TIMEOUT")?,
        IfCondition::Reserved { block_id } => write!(w, "RESERVED({})", block_id)?,
        IfCondition::Loco { loco_id } => write!(w, "LOCO({})", loco_id)?,
        IfCondition::Stash { stash_id } => write!(w, "STASH({})", stash_id)?,
        IfCondition::StashedHere { stash_id } => write!(w, "STASHEDHERE({})", stash_id)?,
        IfCondition::BitmapAll { vpin, mask } => write!(w, "BITMAPALL({}, {})", vpin, mask)?,
        IfCondition::BitmapAny { vpin, mask } => write!(w, "BITMAPANY({}, {})", vpin, mask)?,
        IfCondition::RouteActive { route_id } => write!(w, "ROUTEACTIVE({})", route_id)?,
        IfCondition::RouteInactive { route_id } => write!(w, "ROUTEINACTIVE({})", route_id)?,
        IfCondition::RouteHidden { route_id } => write!(w, "ROUTEHIDDEN({})", route_id)?,
        IfCondition::RouteDisabled { route_id } => write!(w, "ROUTEDISABLED({})", route_id)?,
        IfCondition::TtPosition { turntable_id, position } => {
            write!(w, "TTPOSITION({}, {})", turntable_id, position)?
        }
        IfCondition::All { conditions } => {
            write!(w, "ALL(")?;
            for (i, sub) in conditions.iter().enumerate() {
                if i > 0 { write!(w, ", ")?; }
                render_if_condition_inline(sub, w)?;
            }
            write!(w, ")")?;
        }
        IfCondition::Any { conditions } => {
            write!(w, "ANY(")?;
            for (i, sub) in conditions.iter().enumerate() {
                if i > 0 { write!(w, ", ")?; }
                render_if_condition_inline(sub, w)?;
            }
            write!(w, ")")?;
        }
    }
    Ok(())
}

fn render_event_handler(handler: &EventHandler, w: &mut impl Write) -> std::io::Result<()> {
    writeln!(w)?;
    match &handler.trigger {
        EventTrigger::OnChange { vpin } => writeln!(w, "ONCHANGE({})", vpin)?,
        EventTrigger::OnButton { vpin } => writeln!(w, "ONBUTTON({})", vpin)?,
        EventTrigger::OnClose { turnout_id } => writeln!(w, "ONCLOSE({})", turnout_id)?,
        EventTrigger::OnThrow { turnout_id } => writeln!(w, "ONTHROW({})", turnout_id)?,
        EventTrigger::OnRed { signal_id } => writeln!(w, "ONRED({})", signal_id)?,
        EventTrigger::OnAmber { signal_id } => writeln!(w, "ONAMBER({})", signal_id)?,
        EventTrigger::OnGreen { signal_id } => writeln!(w, "ONGREEN({})", signal_id)?,
        EventTrigger::OnSensor { vpin } => writeln!(w, "ONSENSOR({})", vpin)?,
        EventTrigger::OnActivate { addr, subaddr } => writeln!(w, "ONACTIVATE({}, {})", addr, subaddr)?,
        EventTrigger::OnDeactivate { addr, subaddr } => writeln!(w, "ONDEACTIVATE({}, {})", addr, subaddr)?,
        EventTrigger::OnTime { hours, minutes } => writeln!(w, "ONTIME({}, {})", hours, minutes)?,
        EventTrigger::OnClockTime { minutes } => writeln!(w, "ONCLOCKTIME({})", minutes)?,
        EventTrigger::OnClockMins { minutes } => writeln!(w, "ONCLOCKMINS({})", minutes)?,
        EventTrigger::OnBitmap { vpin } => writeln!(w, "ONBITMAP({})", vpin)?,
        EventTrigger::OnBlockEnter { block_id } => writeln!(w, "ONBLOCKENTER({})", block_id)?,
        EventTrigger::OnBlockExit { block_id } => writeln!(w, "ONBLOCKEXIT({})", block_id)?,
        EventTrigger::OnRotate { turntable_id } => writeln!(w, "ONROTATE({})", turntable_id)?,
        EventTrigger::OnLcc { sender, event } => writeln!(w, "ONLCC({}, {})", sender, event)?,
        EventTrigger::OnRailSyncOn => writeln!(w, "ONRAILSYNCON")?,
        EventTrigger::OnRailSyncOff => writeln!(w, "ONRAILSYNCOFF")?,
        EventTrigger::OnAccOn { event_id } => writeln!(w, "ONACCON({})", event_id)?,
        EventTrigger::OnAccOff { event_id } => writeln!(w, "ONACCOFF({})", event_id)?,
        EventTrigger::OnOverload { track_id } => writeln!(w, "ONOVERLOAD({})", track_id)?,
    }
    // Render inline body (indented by 1 level)
    render_block(&handler.body, 1, w)?;
    // Event handlers end with DONE, not END
    writeln!(w, "DONE")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::types::*;

    #[test]
    fn render_empty_program() {
        let program = ExrailProgram { items: vec![] };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("#ifndef myAutomation_h"));
        assert!(output.contains("#define myAutomation_h"));
        assert!(output.contains("#include \"EXRAIL2.h\""));
        assert!(output.contains("#endif"));
    }

    #[test]
    fn render_turnout_definition() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Definition(ExrailDefinition::PinTurnout {
                id: TurnoutId::new_checked(1),
                vpin: VPin::new_checked(5),
                description: None,
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("PIN_TURNOUT(1, 5)"));
    }

    #[test]
    fn render_signal_definition() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Definition(ExrailDefinition::Signal {
                red_pin: VPin::new_checked(25),
                amber_pin: VPin::new_checked(26),
                green_pin: VPin::new_checked(27),
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("SIGNAL(25, 26, 27)"));
    }

    #[test]
    fn render_sequence_with_statement() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Sequence(ExrailSequence::Sequence {
                id: SequenceId::new_checked(1),
                block: ExrailBlock {
                    stmts: vec![ExrailStmt::Turnout(TurnoutCommand::Throw {
                        turnout_id: TurnoutId::new_checked(1),
                    })],
                },
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("SEQUENCE(1)"));
        assert!(output.contains("  THROW(1)"));
        assert!(output.contains("DONE"));
        assert!(!output.contains("END"));
    }

    #[test]
    fn render_event_handler() {
        let program = ExrailProgram {
            items: vec![ExrailItem::EventHandler(EventHandler {
                trigger: EventTrigger::OnChange { vpin: VPin::new_checked(1) },
                body: ExrailBlock {
                    stmts: vec![ExrailStmt::Turnout(TurnoutCommand::Throw {
                        turnout_id: TurnoutId::new_checked(1),
                    })],
                },
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("ONCHANGE(1)"));
        assert!(output.contains("  THROW(1)"));
        assert!(output.contains("DONE"));
    }

    #[test]
    fn render_if_else() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Sequence(ExrailSequence::Sequence {
                id: SequenceId::new_checked(1),
                block: ExrailBlock {
                    stmts: vec![ExrailStmt::If {
                        condition: IfCondition::Active { vpin: VPin::new_checked(1) },
                        then_block: ExrailBlock {
                            stmts: vec![ExrailStmt::Turnout(TurnoutCommand::Throw {
                                turnout_id: TurnoutId::new_checked(1),
                            })],
                        },
                        else_block: ExrailBlock {
                            stmts: vec![ExrailStmt::Turnout(TurnoutCommand::Close {
                                turnout_id: TurnoutId::new_checked(1),
                            })],
                        },
                    }],
                },
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("IF(1)"));
        assert!(output.contains("    THROW(1)"));
        assert!(output.contains("ELSE"));
        assert!(output.contains("    CLOSE(1)"));
        assert!(output.contains("ENDIF"));
    }

    #[test]
    fn render_all_definition_kinds() {
        let items = vec![
            ExrailItem::Definition(ExrailDefinition::Turnout {
                id: TurnoutId::new_checked(1), addr: DccAddress::new_checked(1),
                subaddr: DccSubaddr::new_checked(0), description: None,
            }),
            ExrailItem::Definition(ExrailDefinition::PinTurnout {
                id: TurnoutId::new_checked(2), vpin: VPin::new_checked(5), description: None,
            }),
            ExrailItem::Definition(ExrailDefinition::ServoTurnout {
                id: TurnoutId::new_checked(3), vpin: VPin::new_checked(6),
                active: ServoAngle::new_checked(200), inactive: ServoAngle::new_checked(100),
                profile: ServoProfile::Medium, description: None,
            }),
            ExrailItem::Definition(ExrailDefinition::Roster {
                id: LocoId::new_checked(1), name: "MyLoco".into(), func_map: String::new(),
            }),
        ];
        let program = ExrailProgram { items };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("TURNOUT(1, 1, 0)"));
        assert!(output.contains("PIN_TURNOUT(2, 5)"));
        assert!(output.contains("SERVO_TURNOUT(3, 6, 200, 100, MEDIUM)"));
        assert!(output.contains("ROSTER(1, \"MyLoco\", \"\")"));
    }

    #[test]
    fn render_ifall_condition() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Sequence(ExrailSequence::Sequence {
                id: SequenceId::new_checked(1),
                block: ExrailBlock {
                    stmts: vec![ExrailStmt::If {
                        condition: IfCondition::All {
                            conditions: vec![
                                IfCondition::Active { vpin: VPin::new_checked(1) },
                                IfCondition::Closed { turnout_id: TurnoutId::new_checked(2) },
                            ],
                        },
                        then_block: ExrailBlock { stmts: vec![] },
                        else_block: ExrailBlock { stmts: vec![] },
                    }],
                },
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("IFALL(ACTIVE(1), CLOSED(2))"));
    }

    #[test]
    fn render_toggle_turnout_correct_name() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Sequence(ExrailSequence::Sequence {
                id: SequenceId::new_checked(1),
                block: ExrailBlock {
                    stmts: vec![ExrailStmt::Turnout(TurnoutCommand::Toggle {
                        turnout_id: TurnoutId::new_checked(1),
                    })],
                },
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        // CORRECT name per docs: TOGGLE_TURNOUT, not TOGGLE
        assert!(output.contains("TOGGLE_TURNOUT(1)"), "Should use TOGGLE_TURNOUT, got: {output}");
    }

    #[test]
    fn render_estop_correct_name() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Sequence(ExrailSequence::Sequence {
                id: SequenceId::new_checked(1),
                block: ExrailBlock {
                    stmts: vec![ExrailStmt::Loco(LocoCommand::EStopAll)],
                },
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        // CORRECT name per docs: ESTOP, not ESTOPALL
        assert!(output.contains("ESTOP"), "Should use ESTOP");
        assert!(!output.contains("ESTOPALL"), "Should NOT use ESTOPALL");
    }

    #[test]
    fn render_invert_direction_correct_name() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Sequence(ExrailSequence::Sequence {
                id: SequenceId::new_checked(1),
                block: ExrailBlock {
                    stmts: vec![ExrailStmt::Loco(LocoCommand::Invert)],
                },
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        // CORRECT name per docs: INVERT_DIRECTION, not INVERT
        assert!(output.contains("INVERT_DIRECTION"), "Should use INVERT_DIRECTION");
        assert!(!output.contains("  INVERT\n"), "Should NOT use bare INVERT");
    }

    #[test]
    fn render_save_speed_correct_name() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Sequence(ExrailSequence::Sequence {
                id: SequenceId::new_checked(1),
                block: ExrailBlock {
                    stmts: vec![ExrailStmt::Loco(LocoCommand::SaveSpeed)],
                },
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        // CORRECT name per docs: SAVE_SPEED, not SAVESPEED
        assert!(output.contains("SAVE_SPEED"), "Should use SAVE_SPEED");
    }

    #[test]
    fn render_restore_speed_correct_name() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Sequence(ExrailSequence::Sequence {
                id: SequenceId::new_checked(1),
                block: ExrailBlock {
                    stmts: vec![ExrailStmt::Loco(LocoCommand::RestoreSpeed)],
                },
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        // CORRECT name per docs: RESTORE_SPEED, not RESTORESPEED
        assert!(output.contains("RESTORE_SPEED"), "Should use RESTORE_SPEED");
    }

    #[test]
    fn render_extturntable_correct_name() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Definition(ExrailDefinition::ExtTurntable {
                id: TurntableId::new_checked(1),
                vpin: VPin::new_checked(10),
                home_angle: 0,
                description: None,
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        // CORRECT name per docs: EXTT_TURNTABLE, not EXT_TURNTABLE
        assert!(output.contains("EXTT_TURNTABLE(1, 10, 0)"), "Should use EXTT_TURNTABLE");
    }

    #[test]
    fn render_tt_addposition_correct_name() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Definition(ExrailDefinition::AddTurntablePosition {
                id: TurntableId::new_checked(1),
                position_id: 0,
                value: 1,
                angle: 90,
                description: None,
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        // CORRECT name per docs: TT_ADDPOSITION, not ADD_TT_POSITION
        assert!(output.contains("TT_ADDPOSITION(1, 0, 1, 90)"), "Should use TT_ADDPOSITION");
    }

    #[test]
    fn render_withrottle_correct_name() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Sequence(ExrailSequence::Sequence {
                id: SequenceId::new_checked(1),
                block: ExrailBlock {
                    stmts: vec![ExrailStmt::Output(OutputCommand::WithThrottle {
                        text: "test".into(),
                    })],
                },
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        // CORRECT name per docs: WITHROTTLE, not WITHTHROTTLE
        assert!(output.contains("WITHROTTLE(\"test\")"), "Should use WITHROTTLE");
    }

    #[test]
    fn render_route_with_description() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Sequence(ExrailSequence::Route {
                id: SequenceId::new_checked(1),
                description: Some("Coal Yard".into()),
                block: ExrailBlock { stmts: vec![] },
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        // ROUTE must include description: ROUTE(1, "Coal Yard")
        assert!(
            output.contains("ROUTE(1, \"Coal Yard\")"),
            "Route should include description"
        );
    }

    #[test]
    fn render_automation_with_description() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Sequence(ExrailSequence::Automation {
                id: SequenceId::new_checked(1),
                description: Some("Loop".into()),
                block: ExrailBlock { stmts: vec![] },
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        // AUTOMATION must include description: AUTOMATION(1, "Loop")
        assert!(
            output.contains("AUTOMATION(1, \"Loop\")"),
            "Automation should include description"
        );
    }
}

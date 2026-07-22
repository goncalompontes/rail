use std::io::Write;

use super::super::ir::*;
use super::escape::escape_c_string;

pub fn render_sequence(seq: &ExrailSequence, w: &mut impl Write) -> std::io::Result<()> {
    match seq {
        ExrailSequence::Sequence { id, block } => {
            writeln!(w)?;
            writeln!(w, "SEQUENCE({})", id)?;
            render_block(block, 1, w)?;
            writeln!(w, "DONE")?;
        }
        ExrailSequence::Route {
            id,
            description,
            block,
        } => {
            writeln!(w)?;
            if let Some(desc) = description {
                writeln!(w, "ROUTE({}, \"{}\")", id, escape_c_string(desc))?;
            } else {
                writeln!(w, "ROUTE({})", id)?;
            }
            render_block(block, 1, w)?;
            writeln!(w, "DONE")?;
        }
        ExrailSequence::Automation {
            id,
            description,
            block,
        } => {
            writeln!(w)?;
            if let Some(desc) = description {
                writeln!(w, "AUTOMATION({}, \"{}\")", id, escape_c_string(desc))?;
            } else {
                writeln!(w, "AUTOMATION({})", id)?;
            }
            render_block(block, 1, w)?;
            writeln!(w, "DONE")?;
        }
    }
    Ok(())
}

pub(super) fn render_block(
    block: &ExrailBlock,
    depth: usize,
    w: &mut impl Write,
) -> std::io::Result<()> {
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
            TurnoutCommand::Toggle { turnout_id } => {
                writeln!(w, "{indent}TOGGLE_TURNOUT({})", turnout_id)?
            }
        },
        ExrailStmt::Signal(cmd) => match cmd {
            SignalCommand::Red { signal_id } => writeln!(w, "{indent}RED({})", signal_id)?,
            SignalCommand::Amber { signal_id } => writeln!(w, "{indent}AMBER({})", signal_id)?,
            SignalCommand::Green { signal_id } => writeln!(w, "{indent}GREEN({})", signal_id)?,
            SignalCommand::Drive { signal_id } => writeln!(w, "{indent}DRIVE({})", signal_id)?,
            SignalCommand::Aspect { signal_id, value } => {
                writeln!(w, "{indent}ASPECT({}, {})", signal_id, value)?
            }
            SignalCommand::WaitRed { signal_id } => {
                writeln!(w, "{indent}WAIT_WHILE_RED({})", signal_id)?
            }
        },
        ExrailStmt::Loco(cmd) => match cmd {
            LocoCommand::Fwd { speed } => writeln!(w, "{indent}FWD({})", speed)?,
            LocoCommand::Rev { speed } => writeln!(w, "{indent}REV({})", speed)?,
            LocoCommand::SetSpeed { speed } => writeln!(w, "{indent}SPEED({})", speed)?,
            LocoCommand::Stop => writeln!(w, "{indent}STOP")?,
            LocoCommand::EStopAll => writeln!(w, "{indent}ESTOP")?,
            LocoCommand::SpeedUp { steps } => writeln!(w, "{indent}SPEEDUP({})", steps)?,
            LocoCommand::SlowDown { steps } => writeln!(w, "{indent}SLOWDOWN({})", steps)?,
            LocoCommand::SpeedRel { delta } => writeln!(w, "{indent}SPEED_REL({})", delta)?,
            LocoCommand::Momentum { value } => writeln!(w, "{indent}MOMENTUM({})", value)?,
            LocoCommand::Invert => writeln!(w, "{indent}INVERT_DIRECTION")?,
            LocoCommand::SaveSpeed => writeln!(w, "{indent}SAVE_SPEED")?,
            LocoCommand::RestoreSpeed => writeln!(w, "{indent}RESTORE_SPEED")?,
            LocoCommand::Forget => writeln!(w, "{indent}FORGET")?,
        },
        ExrailStmt::ExplicitLoco(cmd) => match cmd {
            ExplicitLocoCommand::Fwd { loco_id, speed } => {
                writeln!(w, "{indent}LOCO({}).FWD({})", loco_id, speed)?
            }
            ExplicitLocoCommand::Rev { loco_id, speed } => {
                writeln!(w, "{indent}LOCO({}).REV({})", loco_id, speed)?
            }
            ExplicitLocoCommand::SetSpeed { loco_id, speed } => {
                writeln!(w, "{indent}LOCO({}).SPEED({})", loco_id, speed)?
            }
            ExplicitLocoCommand::Stop { loco_id } => {
                writeln!(w, "{indent}LOCO({}).STOP()", loco_id)?
            }
            ExplicitLocoCommand::EStop { loco_id } => {
                writeln!(w, "{indent}LOCO({}).ESTOP()", loco_id)?
            }
            ExplicitLocoCommand::SetLoco { loco_id } => {
                writeln!(w, "{indent}SETLOCO({})", loco_id)?
            }
            ExplicitLocoCommand::SpeedUp { loco_id, steps } => {
                writeln!(w, "{indent}LOCO({}).SPEEDUP({})", loco_id, steps)?
            }
            ExplicitLocoCommand::SlowDown { loco_id, steps } => {
                writeln!(w, "{indent}LOCO({}).SLOWDOWN({})", loco_id, steps)?
            }
            ExplicitLocoCommand::SpeedRel { loco_id, delta } => {
                writeln!(w, "{indent}LOCO({}).SPEEDREL({})", loco_id, delta)?
            }
            ExplicitLocoCommand::Momentum { loco_id, value } => {
                writeln!(w, "{indent}LOCO({}).MOMENTUM({})", loco_id, value)?
            }
            ExplicitLocoCommand::Invert { loco_id } => {
                writeln!(w, "{indent}LOCO({}).INVERT()", loco_id)?
            }
            ExplicitLocoCommand::SaveSpeed { loco_id } => {
                writeln!(w, "{indent}LOCO({}).SAVESPEED()", loco_id)?
            }
            ExplicitLocoCommand::RestoreSpeed { loco_id } => {
                writeln!(w, "{indent}LOCO({}).RESTORESPEED()", loco_id)?
            }
            ExplicitLocoCommand::Forget { loco_id } => {
                writeln!(w, "{indent}LOCO({}).FORGET()", loco_id)?
            }
        },
        ExrailStmt::Function(cmd) => match cmd {
            FunctionCommand::On { func } => writeln!(w, "{indent}FON({})", func)?,
            FunctionCommand::Off { func } => writeln!(w, "{indent}FOFF({})", func)?,
            FunctionCommand::Toggle { func } => writeln!(w, "{indent}FTOGGLE({})", func)?,
        },
        ExrailStmt::RemoteLoco(cmd) => match cmd {
            RemoteLocoCommand::Fwd { loco_id, speed } => {
                writeln!(w, "{indent}XFWD({}, {})", loco_id, speed)?
            }
            RemoteLocoCommand::Rev { loco_id, speed } => {
                writeln!(w, "{indent}XREV({}, {})", loco_id, speed)?
            }
            RemoteLocoCommand::Fon { loco_id, func } => {
                writeln!(w, "{indent}XFON({}, {})", loco_id, func)?
            }
            RemoteLocoCommand::Foff { loco_id, func } => {
                writeln!(w, "{indent}XFOFF({}, {})", loco_id, func)?
            }
            RemoteLocoCommand::Ftoggle { loco_id, func } => {
                writeln!(w, "{indent}XFTOGGLE({}, {})", loco_id, func)?
            }
            RemoteLocoCommand::SaveSpeed { loco_id } => {
                writeln!(w, "{indent}XSAVE_SPEED({})", loco_id)?
            }
            RemoteLocoCommand::RestoreSpeed { loco_id } => {
                writeln!(w, "{indent}XRESTORE_SPEED({})", loco_id)?
            }
        },
        ExrailStmt::Pin(cmd) => match cmd {
            PinCommand::Set { vpin } => writeln!(w, "{indent}SET({})", vpin)?,
            PinCommand::Reset { vpin } => writeln!(w, "{indent}RESET({})", vpin)?,
            PinCommand::Blink {
                vpin,
                on_ms,
                off_ms,
            } => writeln!(w, "{indent}BLINK({}, {}, {})", vpin, on_ms, off_ms)?,
            PinCommand::Fade { vpin, value, ms } => {
                writeln!(w, "{indent}FADE({}, {}, {})", vpin, value, ms)?
            }
            PinCommand::Servo {
                vpin,
                position,
                profile,
                ..
            } => {
                writeln!(
                    w,
                    "{indent}SERVO({}, {}, {})",
                    vpin,
                    position,
                    super::servo_profile_str(*profile)
                )?;
            }
            PinCommand::Latch { vpin } => writeln!(w, "{indent}LATCH({})", vpin)?,
            PinCommand::Unlatch { vpin } => writeln!(w, "{indent}UNLATCH({})", vpin)?,
        },
        ExrailStmt::Timing(cmd) => match cmd {
            TimingCommand::Delay { ms } => writeln!(w, "{indent}DELAY({})", ms)?,
            TimingCommand::DelayMins { mins } => writeln!(w, "{indent}DELAYMINS({})", mins)?,
            TimingCommand::DelayMs { ms } => writeln!(w, "{indent}DELAYMS({})", ms)?,
            // Not `RANDWAIT` — that's only the internal opcode name
            // (`OPCODE_RANDWAIT`) `DELAYRANDOM`'s macro expansion uses
            // internally; the real user-facing macro is `DELAYRANDOM`
            // (confirmed against `EXRAILMacros.h`'s real definition, and
            // matches every real-world example fetched this session).
            // Found via `examples/fuzz_exrail_ir.rs`: a generated
            // `RANDWAIT(...)` call failed with `'RANDWAIT' was not
            // declared in this scope` against real firmware.
            TimingCommand::RandWait { min_ms, max_ms } => {
                writeln!(w, "{indent}DELAYRANDOM({}, {})", min_ms, max_ms)?
            }
        },
        ExrailStmt::Wait(cmd) => match cmd {
            WaitCommand::At { vpin } => writeln!(w, "{indent}AT({})", vpin)?,
            WaitCommand::After {
                vpin,
                debounce_ms: None,
            } => writeln!(w, "{indent}AFTER({})", vpin)?,
            WaitCommand::After {
                vpin,
                debounce_ms: Some(ms),
            } => writeln!(w, "{indent}AFTER({}, {})", vpin, ms)?,
            WaitCommand::AtGte { vpin, value } => {
                writeln!(w, "{indent}ATGTE({}, {})", vpin, value)?
            }
            WaitCommand::AtLt { vpin, value } => writeln!(w, "{indent}ATLT({}, {})", vpin, value)?,
            WaitCommand::AtTimeout { vpin, timeout_ms } => {
                writeln!(w, "{indent}ATTIMEOUT({}, {})", vpin, timeout_ms)?
            }
            WaitCommand::WaitRed { signal_id } => {
                writeln!(w, "{indent}WAIT_WHILE_RED({})", signal_id)?
            }
            WaitCommand::WaitForTt { turntable_id } => {
                writeln!(w, "{indent}WAITFORTT({})", turntable_id)?
            }
        },
        ExrailStmt::ControlFlow(cmd) => match cmd {
            ControlFlowCommand::Call { sequence_id } => {
                writeln!(w, "{indent}CALL({})", sequence_id)?
            }
            ControlFlowCommand::Return => writeln!(w, "{indent}RETURN")?,
            ControlFlowCommand::Follow { sequence_id } => {
                writeln!(w, "{indent}FOLLOW({})", sequence_id)?
            }
            ControlFlowCommand::Start { sequence_id } => {
                writeln!(w, "{indent}START({})", sequence_id)?
            }
            ControlFlowCommand::StartShared { sequence_id } => {
                writeln!(w, "{indent}START_SHARED({})", sequence_id)?
            }
            ControlFlowCommand::SendLoco {
                loco_id,
                sequence_id,
            } => writeln!(w, "{indent}SENDLOCO({}, {})", loco_id, sequence_id)?,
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
            BlockManagementCommand::Reserve { block_id } => {
                writeln!(w, "{indent}RESERVE({})", block_id)?
            }
            BlockManagementCommand::Free { block_id } => writeln!(w, "{indent}FREE({})", block_id)?,
            BlockManagementCommand::FreeAll => writeln!(w, "{indent}FREEALL")?,
        },
        ExrailStmt::Stash(cmd) => match cmd {
            StashCommand::Stash { stash_id } => writeln!(w, "{indent}STASH({})", stash_id)?,
            StashCommand::PickupStash { stash_id } => {
                writeln!(w, "{indent}PICKUP_STASH({})", stash_id)?
            }
            StashCommand::ClearStash { stash_id } => {
                writeln!(w, "{indent}CLEAR_STASH({})", stash_id)?
            }
            StashCommand::ClearAllStash => writeln!(w, "{indent}CLEAR_ALL_STASH")?,
            StashCommand::ClearAnyStash => writeln!(w, "{indent}CLEAR_ANY_STASH")?,
        },
        ExrailStmt::Route(cmd) => match cmd {
            RouteCommand::SetActive { route_id } => {
                writeln!(w, "{indent}ROUTE_ACTIVE({})", route_id)?
            }
            RouteCommand::SetInactive { route_id } => {
                writeln!(w, "{indent}ROUTE_INACTIVE({})", route_id)?
            }
            RouteCommand::SetHidden { route_id } => {
                writeln!(w, "{indent}ROUTE_HIDDEN({})", route_id)?
            }
            RouteCommand::SetDisabled { route_id } => {
                writeln!(w, "{indent}ROUTE_DISABLED({})", route_id)?
            }
            RouteCommand::SetCaption { route_id, caption } => writeln!(
                w,
                "{indent}ROUTE_CAPTION({}, \"{}\")",
                route_id,
                escape_c_string(caption)
            )?,
        },
        ExrailStmt::Consist(cmd) => match cmd {
            ConsistCommand::Build { loco_id } => writeln!(w, "{indent}BUILD_CONSIST({})", loco_id)?,
            ConsistCommand::Break => writeln!(w, "{indent}BREAK_CONSIST")?,
        },
        ExrailStmt::Output(cmd) => match cmd {
            OutputCommand::Print { text } => {
                writeln!(w, "{indent}PRINT(\"{}\")", escape_c_string(text))?
            }
            OutputCommand::Serial { text } => {
                writeln!(w, "{indent}SERIAL(\"{}\")", escape_c_string(text))?
            }
            OutputCommand::Broadcast { text } => {
                writeln!(w, "{indent}BROADCAST(\"{}\")", escape_c_string(text))?
            }
            OutputCommand::WithThrottle { text } => {
                writeln!(w, "{indent}WITHROTTLE(\"{}\")", escape_c_string(text))?
            }
            OutputCommand::Lcd { row, text } => {
                writeln!(w, "{indent}LCD({}, \"{}\")", row, escape_c_string(text))?
            }
            OutputCommand::Screen { display, row, text } => writeln!(
                w,
                "{indent}SCREEN({}, {}, \"{}\")",
                display,
                row,
                escape_c_string(text)
            )?,
            OutputCommand::Message { text } => {
                writeln!(w, "{indent}MESSAGE(\"{}\")", escape_c_string(text))?
            }
            OutputCommand::Parse { text } => {
                writeln!(w, "{indent}PARSE(\"{}\")", escape_c_string(text))?
            }
        },
        ExrailStmt::Dcc(cmd) => match cmd {
            DccCommand::Activate { address, subaddr } => {
                writeln!(w, "{indent}ACTIVATE({}, {})", address, subaddr)?
            }
            DccCommand::ReadLoco => writeln!(w, "{indent}READ_LOCO")?,
            DccCommand::Join => writeln!(w, "{indent}JOIN")?,
            DccCommand::Unjoin => writeln!(w, "{indent}UNJOIN")?,
            DccCommand::Pom { cv, value } => writeln!(w, "{indent}POM({}, {})", cv, value)?,
        },
        ExrailStmt::Sound(cmd) => match cmd {
            SoundCommand::PlayTrack {
                vpin,
                track,
                volume,
            } => writeln!(w, "{indent}PLAY_TRACK({}, {}, {})", vpin, track, volume)?,
            SoundCommand::PlayRepeat {
                vpin,
                track,
                volume,
            } => writeln!(w, "{indent}PLAY_REPEAT({}, {}, {})", vpin, track, volume)?,
            SoundCommand::PlayStop { vpin } => writeln!(w, "{indent}PLAY_STOP({})", vpin)?,
            SoundCommand::PlayPause { vpin } => writeln!(w, "{indent}PLAY_PAUSE({})", vpin)?,
            SoundCommand::PlayResume { vpin } => writeln!(w, "{indent}PLAY_RESUME({})", vpin)?,
            SoundCommand::PlayReset { vpin } => writeln!(w, "{indent}PLAY_RESET({})", vpin)?,
            SoundCommand::PlayVolume { vpin, volume } => {
                writeln!(w, "{indent}PLAY_VOLUME({}, {})", vpin, volume)?
            }
            SoundCommand::PlayEq { vpin, eq } => {
                writeln!(w, "{indent}PLAY_EQ({}, \"{}\")", vpin, escape_c_string(eq))?
            }
            SoundCommand::PlayFolder { vpin, folder } => {
                writeln!(w, "{indent}PLAY_FOLDER({}, {})", vpin, folder)?
            }
        },
        ExrailStmt::Lcc(cmd) => match cmd {
            LccCommand::Send { event_id } => writeln!(w, "{indent}LCC({})", event_id)?,
            LccCommand::SendWithSender {
                sender_id,
                event_id,
            } => writeln!(w, "{indent}LCCX({}, {})", sender_id, event_id)?,
            LccCommand::AccOn { event_id } => writeln!(w, "{indent}ACON({})", event_id)?,
            LccCommand::AccOff { event_id } => writeln!(w, "{indent}ACOF({})", event_id)?,
        },
        ExrailStmt::If {
            condition,
            then_block,
            else_block,
        } => {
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

fn render_if_condition(
    cond: &IfCondition,
    indent: &str,
    w: &mut impl Write,
) -> std::io::Result<()> {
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
        IfCondition::StashedHere { stash_id } => {
            writeln!(w, "{indent}IFSTASHEDHERE({})", stash_id)?
        }
        IfCondition::BitmapAll { vpin, mask } => {
            writeln!(w, "{indent}IFBITMAPALL({}, {})", vpin, mask)?
        }
        IfCondition::BitmapAny { vpin, mask } => {
            writeln!(w, "{indent}IFBITMAPANY({}, {})", vpin, mask)?
        }
        IfCondition::RouteActive { route_id } => {
            writeln!(w, "{indent}IFROUTEACTIVE({})", route_id)?
        }
        IfCondition::RouteInactive { route_id } => {
            writeln!(w, "{indent}IFROUTEINACTIVE({})", route_id)?
        }
        IfCondition::RouteHidden { route_id } => {
            writeln!(w, "{indent}IFROUTEHIDDEN({})", route_id)?
        }
        IfCondition::RouteDisabled { route_id } => {
            writeln!(w, "{indent}IFROUTEDISABLED({})", route_id)?
        }
        IfCondition::TtPosition {
            turntable_id,
            position,
        } => writeln!(w, "{indent}IFTTPOSITION({}, {})", turntable_id, position)?,
        IfCondition::All { vpins } => {
            write!(w, "{indent}IF_ALL(")?;
            for (i, vpin) in vpins.iter().enumerate() {
                if i > 0 {
                    write!(w, ", ")?;
                }
                write!(w, "{}", vpin)?;
            }
            writeln!(w, ")")?;
        }
        IfCondition::Any { vpins } => {
            write!(w, "{indent}IF_ANY(")?;
            for (i, vpin) in vpins.iter().enumerate() {
                if i > 0 {
                    write!(w, ", ")?;
                }
                write!(w, "{}", vpin)?;
            }
            writeln!(w, ")")?;
        }
    }
    Ok(())
}

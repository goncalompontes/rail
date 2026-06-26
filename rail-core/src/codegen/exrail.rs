use std::fmt;

/// A complete EXRAIL program.
#[derive(Debug, Clone, PartialEq)]
pub struct ExrailProgram {
    pub blocks: Vec<ExrailBlock>,
}

/// A named EXRAIL block (SEQUENCE, AUTOMATION, event handler, etc).
#[derive(Debug, Clone, PartialEq)]
pub struct ExrailBlock {
    pub kind: ExrailBlockKind,
    pub name: String,
    pub stmts: Vec<ExrailStmt>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExrailBlockKind {
    Sequence,
    Automation,
    OnSensor(u32),
    OnInit,
}

/// A single EXRAIL statement.
#[derive(Debug, Clone, PartialEq)]
pub enum ExrailStmt {
    // ── I/O Output ──────────────────────────────────────────────
    /// `SET(vpin [,count])` — set pin HIGH
    Set(u32, Option<u32>),
    /// `RESET(vpin [,count])` — set pin LOW
    Reset(u32, Option<u32>),
    /// `WRITE(vpin, value)` — analog write (PWM)
    Write(u32, u16),
    /// `PWM(vpin, value)` — PWM output set
    Pwm(u32, u16),
    /// `SERVO(vpin, angle [,profile])` — set servo position
    Servo(u32, u16, Option<u8>),
    /// `BLINK(vpin, on_ms, off_ms)` — start blinking
    Blink(u32, u64, u64),

    // ── Delay / Timer ──────────────────────────────────────────
    /// `DELAY(ms)` — non-blocking wait in milliseconds
    Delay(u64),
    /// `DELAYMINS(mins)` — non-blocking wait in minutes
    DelayMins(u64),
    /// `DELAYRANDOM(min, max)` — non-blocking random delay
    DelayRandom(u64, u64),

    // ── Flow Control — Non-blocking Conditionals ───────────────
    /// `IF(vpin) ... ELSE ... ENDIF`
    If(u32, Vec<ExrailStmt>, Vec<ExrailStmt>),
    /// `IFTHROWN(turnout_id)` — test turnout thrown
    IfThrown(u32),
    /// `IFCLOSED(turnout_id)` — test turnout closed
    IfClosed(u32),
    /// `IFRED(signal_id)` — test signal aspect red
    IfRed(u32),
    /// `IFAMBER(signal_id)` — test signal aspect amber
    IfAmber(u32),
    /// `IFGREEN(signal_id)` — test signal aspect green
    IfGreen(u32),
    /// `IF(vpin)` — test sensor active
    IfSensor(u32),
    /// `IFTIMEOUT(ms)` — test timeout flag
    IfTimeout(u64),

    // ── Flow Control — Blocking ────────────────────────────────
    /// `AT(vpin)` — wait until sensor active
    At(u32),
    /// `AFTER(vpin [,debounce_ms])` — wait active then inactive
    After(u32, Option<u64>),
    /// `ATTIMEOUT(vpin, ms)` — wait with timeout
    AtTimeout(u32, u64),
    /// `WAITFOR(pin)` — wait for servo/DFPlayer to finish
    WaitFor(u32),

    // ── Jump / Sequence Control ────────────────────────────────
    /// `FOLLOW(id)` — GOTO sequence (no return)
    Follow(u32),
    /// `CALL(id)` — call sequence, expects `RETURN`
    Call(u32),
    /// `RETURN` — return from `CALL`
    Return,

    // ── Loco / Train Control ───────────────────────────────────
    /// `SETLOCO(addr)` — set active loco
    SetLoco(u32),
    /// `FWD(speed)` — forward speed (0-127)
    Fwd(u8),
    /// `REV(speed)` — reverse speed (0-127)
    Rev(u8),
    /// `SPEED(n)` — loco speed (0-127; 0=stop, 1=estop)
    Speed(u8),
    /// `STOP` — stop loco
    Stop,
    /// `ESTOP` — emergency stop this loco
    EStop,
    /// `FON(addr, function)` — loco function ON
    Fon(u32, u8),
    /// `FOFF(addr, function)` — loco function OFF
    Foff(u32, u8),

    // ── Turnout / Point Control ────────────────────────────────
    /// `THROW(turnout_id)` — set diverging route
    Throw(u32),
    /// `CLOSE(turnout_id)` — set straight route
    Close(u32),
    /// `TOGGLE_TURNOUT(turnout_id)` — toggle state
    ToggleTurnout(u32),

    // ── Signal Control ─────────────────────────────────────────
    /// `RED(signal_id)` — set aspect to red
    Red(u32),
    /// `AMBER(signal_id)` — set aspect to amber
    Amber(u32),
    /// `GREEN(signal_id)` — set aspect to green
    Green(u32),

    // ── Flag / Bitmap / Block Operations ───────────────────────
    /// `RESERVE(token_id)` — reserve virtual block
    Reserve(u32),
    /// `FREE(token_id)` — free virtual block
    Free(u32),
    /// `BITMAP_SET(vpin, value)` — set full bitmap value
    BitmapSet(u32, u32),
    /// `BITMAP_CLR(vpin, mask)` — clear bitmap bits
    BitmapClr(u32, u32),

    // ── Display / Serial ───────────────────────────────────────
    /// `PRINT("text")` — serial log
    Print(String),
    /// `PRINTLN("text")` — serial log with newline
    Println(String),

    // ── Power / Track Control ──────────────────────────────────
    /// `POWERON` — main track power ON
    PowerOn,
    /// `POWEROFF` — main track power OFF
    PowerOff,

    // ── Misc ───────────────────────────────────────────────────
    /// `DONE` — terminate task
    Done,
    /// Raw EXRAIL command text — pass-through for commands without a dedicated variant
    Raw(String),
}

impl fmt::Display for ExrailProgram {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "#include \"EXRAIL.h\"")?;
        writeln!(f)?;
        for block in &self.blocks {
            write!(f, "{block}")?;
        }
        Ok(())
    }
}

impl fmt::Display for ExrailBlock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let ExrailBlockKind::OnInit = &self.kind {
            for stmt in &self.stmts {
                writeln!(f, "{stmt}")?;
            }
            Ok(())
        } else {
            let header = match &self.kind {
                ExrailBlockKind::Sequence => format!("SEQUENCE({})", self.name),
                ExrailBlockKind::Automation => format!("AUTOMATION({})", self.name),
                ExrailBlockKind::OnSensor(vpin) => format!("ONSENSOR({vpin})"),
                ExrailBlockKind::OnInit => unreachable!(),
            };
            writeln!(f, "{header} {{")?;
            for stmt in &self.stmts {
                writeln!(f, "  {stmt}")?;
            }
            writeln!(f, "}}")
        }
    }
}

impl fmt::Display for ExrailStmt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            // ── I/O Output ────────────────────────────────────
            ExrailStmt::Set(vpin, None) => write!(f, "SET({vpin})"),
            ExrailStmt::Set(vpin, Some(count)) => write!(f, "SET({vpin}, {count})"),
            ExrailStmt::Reset(vpin, None) => write!(f, "RESET({vpin})"),
            ExrailStmt::Reset(vpin, Some(count)) => write!(f, "RESET({vpin}, {count})"),
            ExrailStmt::Write(vpin, val) => write!(f, "WRITE({vpin}, {val})"),
            ExrailStmt::Pwm(vpin, val) => write!(f, "PWM({vpin}, {val})"),
            ExrailStmt::Servo(vpin, angle, None) => write!(f, "SERVO({vpin}, {angle})"),
            ExrailStmt::Servo(vpin, angle, Some(profile)) => {
                write!(f, "SERVO({vpin}, {angle}, {profile})")
            }
            ExrailStmt::Blink(vpin, on_ms, off_ms) => {
                write!(f, "BLINK({vpin}, {on_ms}, {off_ms})")
            }

            // ── Delay / Timer ─────────────────────────────────
            ExrailStmt::Delay(ms) => write!(f, "DELAY({ms})"),
            ExrailStmt::DelayMins(mins) => write!(f, "DELAYMINS({mins})"),
            ExrailStmt::DelayRandom(min, max) => write!(f, "DELAYRANDOM({min}, {max})"),

            // ── Non-blocking Conditionals ──────────────────────
            ExrailStmt::If(vpin, then_stmts, else_stmts) => {
                writeln!(f, "IF({vpin})")?;
                for stmt in then_stmts {
                    writeln!(f, "  {stmt}")?;
                }
                if !else_stmts.is_empty() {
                    writeln!(f, "ELSE")?;
                    for stmt in else_stmts {
                        writeln!(f, "  {stmt}")?;
                    }
                }
                write!(f, "ENDIF")
            }
            ExrailStmt::IfThrown(id) => write!(f, "IFTHROWN({id})"),
            ExrailStmt::IfClosed(id) => write!(f, "IFCLOSED({id})"),
            ExrailStmt::IfRed(id) => write!(f, "IFRED({id})"),
            ExrailStmt::IfAmber(id) => write!(f, "IFAMBER({id})"),
            ExrailStmt::IfGreen(id) => write!(f, "IFGREEN({id})"),
            ExrailStmt::IfSensor(vpin) => write!(f, "IF({vpin})"),
            ExrailStmt::IfTimeout(ms) => write!(f, "IFTIMEOUT({ms})"),

            // ── Blocking ──────────────────────────────────────
            ExrailStmt::At(vpin) => write!(f, "AT({vpin})"),
            ExrailStmt::After(vpin, None) => write!(f, "AFTER({vpin})"),
            ExrailStmt::After(vpin, Some(debounce)) => write!(f, "AFTER({vpin}, {debounce})"),
            ExrailStmt::AtTimeout(vpin, ms) => write!(f, "ATTIMEOUT({vpin}, {ms})"),
            ExrailStmt::WaitFor(pin) => write!(f, "WAITFOR({pin})"),

            // ── Jump / Sequence Control ───────────────────────
            ExrailStmt::Follow(id) => write!(f, "FOLLOW({id})"),
            ExrailStmt::Call(id) => write!(f, "CALL({id})"),
            ExrailStmt::Return => write!(f, "RETURN"),

            // ── Loco / Train Control ──────────────────────────
            ExrailStmt::SetLoco(addr) => write!(f, "SETLOCO({addr})"),
            ExrailStmt::Fwd(speed) => write!(f, "FWD({speed})"),
            ExrailStmt::Rev(speed) => write!(f, "REV({speed})"),
            ExrailStmt::Speed(n) => write!(f, "SPEED({n})"),
            ExrailStmt::Stop => write!(f, "STOP"),
            ExrailStmt::EStop => write!(f, "ESTOP"),
            ExrailStmt::Fon(addr, func) => write!(f, "FON({addr}, {func})"),
            ExrailStmt::Foff(addr, func) => write!(f, "FOFF({addr}, {func})"),

            // ── Turnout / Point Control ───────────────────────
            ExrailStmt::Throw(id) => write!(f, "THROW({id})"),
            ExrailStmt::Close(id) => write!(f, "CLOSE({id})"),
            ExrailStmt::ToggleTurnout(id) => write!(f, "TOGGLE_TURNOUT({id})"),

            // ── Signal Control ────────────────────────────────
            ExrailStmt::Red(id) => write!(f, "RED({id})"),
            ExrailStmt::Amber(id) => write!(f, "AMBER({id})"),
            ExrailStmt::Green(id) => write!(f, "GREEN({id})"),

            // ── Flag / Bitmap / Block ─────────────────────────
            ExrailStmt::Reserve(token) => write!(f, "RESERVE({token})"),
            ExrailStmt::Free(token) => write!(f, "FREE({token})"),
            ExrailStmt::BitmapSet(vpin, value) => write!(f, "BITMAP_SET({vpin}, {value})"),
            ExrailStmt::BitmapClr(vpin, mask) => write!(f, "BITMAP_CLR({vpin}, {mask})"),

            // ── Display / Serial ──────────────────────────────
            ExrailStmt::Print(text) => write!(f, "PRINT(\"{text}\")"),
            ExrailStmt::Println(text) => write!(f, "PRINTLN(\"{text}\")"),

            // ── Power / Track ─────────────────────────────────
            ExrailStmt::PowerOn => write!(f, "POWERON"),
            ExrailStmt::PowerOff => write!(f, "POWEROFF"),

            // ── Misc ──────────────────────────────────────────
            ExrailStmt::Done => write!(f, "DONE"),
            ExrailStmt::Raw(code) => write!(f, "{code}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── Existing tests ──────────────────────────────────────────

    #[test]
    fn test_exrail_program_empty() {
        let prog = ExrailProgram { blocks: vec![] };
        let output = prog.to_string();
        assert!(output.contains("#include \"EXRAIL.h\""));
    }

    #[test]
    fn test_exrail_block_sequence() {
        let block = ExrailBlock {
            kind: ExrailBlockKind::Sequence,
            name: "init".into(),
            stmts: vec![ExrailStmt::Delay(1000), ExrailStmt::Done],
        };
        let prog = ExrailProgram { blocks: vec![block] };
        let output = prog.to_string();
        assert!(output.contains("SEQUENCE(init)"));
        assert!(output.contains("DELAY(1000)"));
        assert!(output.contains("DONE"));
    }

    #[test]
    fn test_exrail_stmt_set_reset() {
        let block = ExrailBlock {
            kind: ExrailBlockKind::Sequence,
            name: "test".into(),
            stmts: vec![ExrailStmt::Set(22, None), ExrailStmt::Reset(23, None)],
        };
        let prog = ExrailProgram { blocks: vec![block] };
        let output = prog.to_string();
        assert!(output.contains("SET(22)"));
        assert!(output.contains("RESET(23)"));
    }

    #[test]
    fn test_exrail_block_onsensor() {
        let block = ExrailBlock {
            kind: ExrailBlockKind::OnSensor(5),
            name: "".into(),
            stmts: vec![ExrailStmt::Set(22, None)],
        };
        let prog = ExrailProgram { blocks: vec![block] };
        let output = prog.to_string();
        assert!(output.contains("ONSENSOR(5)"));
    }

    #[test]
    fn test_exrail_if_else() {
        let block = ExrailBlock {
            kind: ExrailBlockKind::Sequence,
            name: "test_if".into(),
            stmts: vec![ExrailStmt::If(
                1,
                vec![ExrailStmt::Set(22, None)],
                vec![ExrailStmt::Reset(22, None)],
            )],
        };
        let prog = ExrailProgram { blocks: vec![block] };
        let output = prog.to_string();
        assert!(output.contains("IF(1)"));
        assert!(output.contains("SET(22)"));
        assert!(output.contains("ELSE"));
        assert!(output.contains("RESET(22)"));
        assert!(output.contains("ENDIF"));
    }

    // ── I/O Output variants ────────────────────────────────────

    #[test]
    fn test_io_output() {
        let stmts = vec![
            (ExrailStmt::Set(10, Some(3)), "SET(10, 3)"),
            (ExrailStmt::Write(11, 128), "WRITE(11, 128)"),
            (ExrailStmt::Pwm(12, 200), "PWM(12, 200)"),
            (ExrailStmt::Servo(13, 90, None), "SERVO(13, 90)"),
            (ExrailStmt::Servo(14, 45, Some(1)), "SERVO(14, 45, 1)"),
            (ExrailStmt::Blink(15, 500, 300), "BLINK(15, 500, 300)"),
        ];
        for (stmt, expected) in stmts {
            assert_eq!(stmt.to_string(), *expected);
        }
    }

    // ── Delay / Timer ──────────────────────────────────────────

    #[test]
    fn test_delay_timer() {
        let stmts = vec![
            (ExrailStmt::Delay(250), "DELAY(250)"),
            (ExrailStmt::DelayMins(5), "DELAYMINS(5)"),
            (ExrailStmt::DelayRandom(100, 500), "DELAYRANDOM(100, 500)"),
        ];
        for (stmt, expected) in stmts {
            assert_eq!(stmt.to_string(), *expected);
        }
    }

    // ── Non-blocking Conditionals ──────────────────────────────

    #[test]
    fn test_conditionals() {
        let stmts = vec![
            (ExrailStmt::IfThrown(1), "IFTHROWN(1)"),
            (ExrailStmt::IfClosed(2), "IFCLOSED(2)"),
            (ExrailStmt::IfRed(3), "IFRED(3)"),
            (ExrailStmt::IfAmber(4), "IFAMBER(4)"),
            (ExrailStmt::IfGreen(5), "IFGREEN(5)"),
            (ExrailStmt::IfSensor(6), "IF(6)"),
            (ExrailStmt::IfTimeout(1000), "IFTIMEOUT(1000)"),
        ];
        for (stmt, expected) in stmts {
            assert_eq!(stmt.to_string(), *expected);
        }
    }

    // ── Blocking ───────────────────────────────────────────────

    #[test]
    fn test_blocking() {
        let stmts = vec![
            (ExrailStmt::At(10), "AT(10)"),
            (ExrailStmt::After(11, None), "AFTER(11)"),
            (ExrailStmt::After(11, Some(50)), "AFTER(11, 50)"),
            (ExrailStmt::AtTimeout(12, 5000), "ATTIMEOUT(12, 5000)"),
            (ExrailStmt::WaitFor(13), "WAITFOR(13)"),
        ];
        for (stmt, expected) in stmts {
            assert_eq!(stmt.to_string(), *expected);
        }
    }

    // ── Jump / Sequence Control ────────────────────────────────

    #[test]
    fn test_jump_sequence() {
        let stmts = vec![
            (ExrailStmt::Follow(100), "FOLLOW(100)"),
            (ExrailStmt::Call(200), "CALL(200)"),
            (ExrailStmt::Return, "RETURN"),
        ];
        for (stmt, expected) in stmts {
            assert_eq!(stmt.to_string(), *expected);
        }
    }

    // ── Loco / Train Control ───────────────────────────────────

    #[test]
    fn test_loco_control() {
        let stmts = vec![
            (ExrailStmt::SetLoco(9999), "SETLOCO(9999)"),
            (ExrailStmt::Fwd(75), "FWD(75)"),
            (ExrailStmt::Rev(50), "REV(50)"),
            (ExrailStmt::Speed(127), "SPEED(127)"),
            (ExrailStmt::Stop, "STOP"),
            (ExrailStmt::EStop, "ESTOP"),
            (ExrailStmt::Fon(9999, 1), "FON(9999, 1)"),
            (ExrailStmt::Foff(9999, 2), "FOFF(9999, 2)"),
        ];
        for (stmt, expected) in stmts {
            assert_eq!(stmt.to_string(), *expected);
        }
    }

    // ── Turnout / Point Control ────────────────────────────────

    #[test]
    fn test_turnout_control() {
        let stmts = vec![
            (ExrailStmt::Throw(1), "THROW(1)"),
            (ExrailStmt::Close(2), "CLOSE(2)"),
            (ExrailStmt::ToggleTurnout(3), "TOGGLE_TURNOUT(3)"),
        ];
        for (stmt, expected) in stmts {
            assert_eq!(stmt.to_string(), *expected);
        }
    }

    // ── Signal Control ─────────────────────────────────────────

    #[test]
    fn test_signal_control() {
        let stmts = vec![
            (ExrailStmt::Red(22), "RED(22)"),
            (ExrailStmt::Amber(23), "AMBER(23)"),
            (ExrailStmt::Green(24), "GREEN(24)"),
        ];
        for (stmt, expected) in stmts {
            assert_eq!(stmt.to_string(), *expected);
        }
    }

    // ── Flag / Bitmap / Block ──────────────────────────────────

    #[test]
    fn test_flag_bitmap_block() {
        let stmts = vec![
            (ExrailStmt::Reserve(255), "RESERVE(255)"),
            (ExrailStmt::Free(255), "FREE(255)"),
            (ExrailStmt::BitmapSet(200, 5), "BITMAP_SET(200, 5)"),
            (ExrailStmt::BitmapClr(200, 2), "BITMAP_CLR(200, 2)"),
        ];
        for (stmt, expected) in stmts {
            assert_eq!(stmt.to_string(), *expected);
        }
    }

    // ── Display / Serial ───────────────────────────────────────

    #[test]
    fn test_display_serial() {
        let stmts = vec![
            (
                ExrailStmt::Print("Hello".into()),
                "PRINT(\"Hello\")",
            ),
            (
                ExrailStmt::Println("Hello".into()),
                "PRINTLN(\"Hello\")",
            ),
        ];
        for (stmt, expected) in stmts {
            assert_eq!(stmt.to_string(), *expected);
        }
    }

    // ── Power / Track ──────────────────────────────────────────

    #[test]
    fn test_power_track() {
        let stmts = vec![
            (ExrailStmt::PowerOn, "POWERON"),
            (ExrailStmt::PowerOff, "POWEROFF"),
        ];
        for (stmt, expected) in stmts {
            assert_eq!(stmt.to_string(), *expected);
        }
    }

    // ── Raw pass-through ───────────────────────────────────────

    #[test]
    fn test_raw() {
        let stmt = ExrailStmt::Raw("STEALTH(/* custom code */)".into());
        assert_eq!(stmt.to_string(), "STEALTH(/* custom code */)");
    }

    // ── Set with count ─────────────────────────────────────────

    #[test]
    fn test_set_with_count() {
        let stmt = ExrailStmt::Set(22, Some(3));
        assert_eq!(stmt.to_string(), "SET(22, 3)");
    }

    #[test]
    fn test_reset_with_count() {
        let stmt = ExrailStmt::Reset(22, Some(3));
        assert_eq!(stmt.to_string(), "RESET(22, 3)");
    }

    // ── Integration: sequence with multiple command types ──────

    #[test]
    fn test_sequence_mixed_commands() {
        let block = ExrailBlock {
            kind: ExrailBlockKind::Sequence,
            name: "crossing".into(),
            stmts: vec![
                ExrailStmt::SetLoco(9999),
                ExrailStmt::BitmapSet(200, 1),
                ExrailStmt::If(
                    5,
                    vec![
                        ExrailStmt::Red(22),
                        ExrailStmt::Servo(9, 90, Some(1)),
                        ExrailStmt::Fon(9999, 1),
                    ],
                    vec![ExrailStmt::Green(24)],
                ),
                ExrailStmt::Done,
            ],
        };
        let prog = ExrailProgram { blocks: vec![block] };
        let output = prog.to_string();
        assert!(output.contains("SEQUENCE(crossing)"));
        assert!(output.contains("SETLOCO(9999)"));
        assert!(output.contains("BITMAP_SET(200, 1)"));
        assert!(output.contains("IF(5)"));
        assert!(output.contains("RED(22)"));
        assert!(output.contains("SERVO(9, 90, 1)"));
        assert!(output.contains("FON(9999, 1)"));
        assert!(output.contains("ELSE"));
        assert!(output.contains("GREEN(24)"));
        assert!(output.contains("ENDIF"));
        assert!(output.contains("DONE"));
    }

    // ── Blocking within a sequence ─────────────────────────────

    #[test]
    fn test_sequence_with_blocking() {
        let block = ExrailBlock {
            kind: ExrailBlockKind::Sequence,
            name: "approach".into(),
            stmts: vec![
                ExrailStmt::At(100),
                ExrailStmt::After(101, Some(200)),
                ExrailStmt::AtTimeout(102, 10000),
                ExrailStmt::Red(1),
            ],
        };
        let output = block.to_string();
        assert!(output.contains("AT(100)"));
        assert!(output.contains("AFTER(101, 200)"));
        assert!(output.contains("ATTIMEOUT(102, 10000)"));
        assert!(output.contains("RED(1)"));
    }

    // ── Jump / Call / Return in sequence ───────────────────────

    #[test]
    fn test_sequence_jump_call_return() {
        let block = ExrailBlock {
            kind: ExrailBlockKind::Sequence,
            name: "router".into(),
            stmts: vec![
                ExrailStmt::IfThrown(1),
                ExrailStmt::Follow(42),
                ExrailStmt::Call(99),
                ExrailStmt::Return,
                ExrailStmt::Done,
            ],
        };
        let output = block.to_string();
        assert!(output.contains("IFTHROWN(1)"));
        assert!(output.contains("FOLLOW(42)"));
        assert!(output.contains("CALL(99)"));
        assert!(output.contains("RETURN"));
        assert!(output.contains("DONE"));
    }

    // ── Automation block ───────────────────────────────────────

    #[test]
    fn test_automation_block() {
        let block = ExrailBlock {
            kind: ExrailBlockKind::Automation,
            name: "Auto Run".into(),
            stmts: vec![
                ExrailStmt::SetLoco(100),
                ExrailStmt::Fwd(60),
                ExrailStmt::Delay(2000),
                ExrailStmt::Rev(40),
                ExrailStmt::Delay(1000),
                ExrailStmt::Stop,
            ],
        };
        let output = block.to_string();
        assert!(output.contains("AUTOMATION(Auto Run)"));
        assert!(output.contains("FWD(60)"));
        assert!(output.contains("REV(40)"));
        assert!(output.contains("STOP"));
    }
}

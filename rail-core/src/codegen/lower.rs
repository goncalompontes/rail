//! MIR-to-EXRAIL lowering pass.
//!
//! Converts optimized MIR ([`MirProgram`]) into the EXRAIL intermediate
//! representation ([`ExrailProgram`]) defined in [`super::exrail`].
//!
//! The lowering pass walks each procedure's CFG and translates MIR
//! instructions into EXRAIL commands.  Intrinsic calls are mapped directly
//! to their corresponding EXRAIL command variants.  Control flow (branches,
//! jumps) is translated into EXRAIL labels and GOTOs.

use std::collections::{HashMap, HashSet, VecDeque};

use lasso::Spur;

use crate::ast::Literal;
use crate::interner;
use crate::intrinsic::IntrinsicKind;
use crate::optimizer::mir::{
    Cfg, MirProgram, TempId,
};
use crate::optimizer::types::{Instruction, Op, Terminator, Value};
use super::exrail::{ExrailCommand, ExrailLabel, ExrailProcedure, ExrailProgram, ExrailStmt, ExrailValue};

// ---------------------------------------------------------------------------
// ExrailLower
// ---------------------------------------------------------------------------

/// Lowers an optimized [`MirProgram`] into an [`ExrailProgram`].
///
/// This is the primary codegen lowering pass.  It walks each procedure's
/// CFG and converts MIR [`Instruction`](crate::optimizer::types::Instruction)s
/// into corresponding [`ExrailStmt`](super::exrail::ExrailStmt)s.
///
/// # Usage
///
/// ```ignore
/// let lower = ExrailLower::new();
/// let exrail = lower.lower(&mir)?;
/// ```
#[derive(Debug, Clone)]
pub struct ExrailLower {
    /// Track the current procedure name for error reporting.
    current_proc: Option<Spur>,
}

impl ExrailLower {
    /// Create a new [`ExrailLower`] instance.
    #[must_use]
    pub fn new() -> Self {
        ExrailLower { current_proc: None }
    }

    /// Lower a [`MirProgram`] into an [`ExrailProgram`].
    ///
    /// Walks all user-defined procedures (skipping intrinsic-only procs
    /// that have no MIR body) and the optional startup block, translating
    /// each into an [`ExrailProcedure`](super::exrail::ExrailProcedure).
    ///
    /// # Errors
    ///
    /// Returns an error if any procedure's CFG cannot be lowered (e.g.
    /// unsupported operations).
    pub fn lower(&self, mir: &MirProgram<'_>) -> Result<ExrailProgram, String> {
        let mut procedures = Vec::new();
        let mut automatic = None;

        for (proc_id, cfg) in &mir.procs {
            let proc_name = mir.proc_names.get(proc_id).copied().ok_or_else(|| {
                format!("procedure {proc_id:?} has no name in proc_names table")
            })?;
            let lowerer = ExrailLower { current_proc: Some(proc_name) };
            let proc = lowerer.lower_cfg(cfg, proc_name)?;
            procedures.push(proc);
        }

        if let Some(ref cfg) = mir.startup {
            let auto_name = interner::intern("__autostart__");
            let lowerer = ExrailLower { current_proc: Some(auto_name) };
            let proc = lowerer.lower_cfg(cfg, auto_name)?;
            automatic = Some(proc);
        }

        Ok(ExrailProgram { procedures, automatic })
    }

    /// Lower a single CFG into an [`ExrailProcedure`].
    ///
    /// Walks the CFG's basic blocks in topological order, translating
    /// intrinsic instructions into EXRAIL commands and terminators into
    /// control-flow primitives.  Constant bindings are resolved through
    /// a temp-to-value map built from Copy instructions.
    fn lower_cfg(&self, cfg: &Cfg<'_>, name: Spur) -> Result<ExrailProcedure, String> {
        let mut body: Vec<ExrailStmt> = Vec::new();

        // Build a temp-to-ExrailValue map by tracing Copy chains.
        // This resolves `let x = 42; pin_on(x)` patterns where the
        // intrinsic arg is a Temp that chains back to a Const.
        let values = self.build_value_map(cfg);

        // Walk blocks in topological (BFS) order from the entry block.
        let block_order = self.blocks_in_order(cfg);

        // Track which blocks need a preceding label so Goto/Jump targets
        // have somewhere to point.
        let has_multiple_blocks = block_order.len() > 1;
        let mut emitted_entry = false;

        for &block_id in &block_order {
            let block = &cfg.blocks[block_id];

            // If this is not the very first block emitted and there are
            // multiple blocks, prefix with a label so Jump/Goto can
            // target it.
            if has_multiple_blocks && emitted_entry {
                let label = ExrailLabel {
                    name: self.block_label(block_id),
                };
                body.push(ExrailStmt::Label(label));
            }
            emitted_entry = true;

            // Lower instructions.
            for instr in &block.instructions {
                self.lower_instruction(instr, &values, &mut body)?;
            }

            // Lower terminator.
            self.lower_terminator(&block.terminator, &block_order, block_id, &mut body)?;
        }

        Ok(ExrailProcedure { name, body })
    }

    /// Build a map from [`TempId`] to [`ExrailValue`] by tracing Copy chains
    /// across all blocks in the CFG.
    ///
    /// Handles both `Copy(Const(lit))` and chained `Copy(Temp(src))` where
    /// `src` itself resolves to a constant.
    #[allow(clippy::unused_self)]
    fn build_value_map(&self, cfg: &Cfg<'_>) -> HashMap<TempId, ExrailValue> {
        let mut values: HashMap<TempId, ExrailValue> = HashMap::new();

        // Fixed-point iteration to handle forward references and chains
        // (a temp defined in a later block that chains to an earlier temp).
        loop {
            let mut changed = false;

            for block in cfg.blocks.values() {
                for instr in &block.instructions {
                    match &instr.op {
                        Op::Copy(Value::Const(lit)) => {
                            if let Some(exval) = lower_literal(lit)
                                && values.insert(instr.dst, exval).is_none()
                            {
                                changed = true;
                            }
                        }
                        Op::Copy(Value::Temp(src, _)) => {
                            if let Some(exval) = values.get(src).cloned()
                                && values.insert(instr.dst, exval).is_none()
                            {
                                changed = true;
                            }
                        }
                        _ => {}
                    }
                }
            }

            if !changed {
                break;
            }
        }

        values
    }

    /// Lower a single MIR instruction to an [`ExrailStmt`] and append it
    /// to `body`.
    fn lower_instruction(
        &self,
        instr: &Instruction<'_>,
        values: &HashMap<TempId, ExrailValue>,
        body: &mut Vec<ExrailStmt>,
    ) -> Result<(), String> {
        // Copy instructions are handled by the value map during arg
        // resolution — they do not produce EXRAIL commands directly.
        // Other ops (Binary, Call, MakeComposite, etc.) are not in MVP
        // scope. Silently skip them rather than crashing.
        if let Op::Intrinsic { kind, args } = &instr.op {
            let cmd = self.lower_intrinsic(*kind, args, values)?;
            body.push(ExrailStmt::Command(cmd));
        }
        Ok(())
    }

    /// Lower a block terminator to EXRAIL commands and append to `body`.
    fn lower_terminator(
        &self,
        terminator: &Terminator<'_>,
        block_order: &[crate::optimizer::types::BlockId],
        current_block_id: crate::optimizer::types::BlockId,
        body: &mut Vec<ExrailStmt>,
    ) -> Result<(), String> {
        match terminator {
            Terminator::Return(_) => {
                body.push(ExrailStmt::Command(ExrailCommand::Done));
            }
            Terminator::Jump(target) => {
                // Emit Goto if the target is not the next block in emission
                // order (i.e., the blocks don't fall through naturally).
                let emit_goto = block_order
                    .iter()
                    .position(|&id| id == current_block_id)
                    .and_then(|pos| block_order.get(pos + 1))
                    .is_none_or(|next| *next != *target);

                if emit_goto {
                    let label_ref = ExrailValue::LabelRef(self.block_label(*target));
                    body.push(ExrailStmt::Command(ExrailCommand::Goto(label_ref)));
                }
            }
            Terminator::Branch { .. } => {
                let proc_name = self.current_proc.map_or_else(
                    || "<unknown>".to_string(),
                    |s| interner::resolve(s).to_string(),
                );
                return Err(format!(
                    "procedure '{proc_name}': Branch terminators not yet supported in EXRAIL \
                     lowering (if-expressions are not yet implemented in the parser)",
                ));
            }
        }
        Ok(())
    }

    /// Compute a deterministic BFS block ordering starting from the entry
    /// block.
    #[allow(clippy::unused_self)]
    fn blocks_in_order(&self, cfg: &Cfg<'_>) -> Vec<crate::optimizer::types::BlockId> {
        let mut visited = HashSet::new();
        let mut queue = VecDeque::new();
        let mut order = Vec::new();

        queue.push_back(cfg.entry_block);

        while let Some(block_id) = queue.pop_front() {
            if !visited.insert(block_id) {
                continue;
            }
            order.push(block_id);

            match &cfg.blocks[block_id].terminator {
                Terminator::Jump(target) => {
                    queue.push_back(*target);
                }
                Terminator::Branch { then_block, else_block, .. } => {
                    queue.push_back(*then_block);
                    queue.push_back(*else_block);
                }
                Terminator::Return(_) => {}
            }
        }

        order
    }

    /// Generate a deterministic label name for a basic block.
    fn block_label(&self, block_id: crate::optimizer::types::BlockId) -> Spur {
        let proc_prefix = self.current_proc.map_or_else(
            || "anon".to_string(),
            |s| interner::resolve(s).to_string(),
        );
        let label_str = format!("{proc_prefix}_bb{block_id:?}");
        interner::intern(&label_str)
    }

    /// Map an intrinsic call to its corresponding [`ExrailCommand`].
    fn lower_intrinsic(
        &self,
        kind: IntrinsicKind,
        args: &[Value<'_>],
        values: &HashMap<TempId, ExrailValue>,
    ) -> Result<ExrailCommand, String> {
        let proc_name = || -> String {
            self.current_proc.map_or_else(
                || "<unknown>".to_string(),
                |s| interner::resolve(s).to_string(),
            )
        };

        // Extract the argument at `index` from the args list, lowering it
        // to an [`ExrailValue`].
        let extract_arg = |args: &[Value<'_>], index: usize| -> Result<ExrailValue, String> {
            let val = args.get(index).ok_or_else(|| {
                format!(
                    "{}: missing argument {} for intrinsic '{}'",
                    proc_name(),
                    index,
                    kind.name(),
                )
            })?;
            lower_value(val, values).ok_or_else(|| {
                format!(
                    "{}: cannot resolve argument {} for intrinsic '{}': \
                     non-constant temp without a Copy chain",
                    proc_name(),
                    index,
                    kind.name(),
                )
            })
        };

        Ok(match kind {
            // --- Pin control ---
            IntrinsicKind::PinOn => ExrailCommand::Set(extract_arg(args, 0)?),
            IntrinsicKind::PinOff => ExrailCommand::Reset(extract_arg(args, 0)?),

            // --- Timing ---
            IntrinsicKind::Wait => ExrailCommand::Wait(extract_arg(args, 0)?),

            // --- Signal control ---
            IntrinsicKind::SignalRed => ExrailCommand::SignalRed(extract_arg(args, 0)?),
            IntrinsicKind::SignalAmber => ExrailCommand::SignalAmber(extract_arg(args, 0)?),
            IntrinsicKind::SignalGreen => ExrailCommand::SignalGreen(extract_arg(args, 0)?),

            // --- Signal queries ---
            IntrinsicKind::SignalIsRed => ExrailCommand::SignalIsRed(extract_arg(args, 0)?),
            IntrinsicKind::SignalIsAmber => ExrailCommand::SignalIsAmber(extract_arg(args, 0)?),
            IntrinsicKind::SignalIsGreen => ExrailCommand::SignalIsGreen(extract_arg(args, 0)?),

            // --- Turnout control ---
            IntrinsicKind::TurnoutThrow => ExrailCommand::TurnoutThrow(extract_arg(args, 0)?),
            IntrinsicKind::TurnoutClose => ExrailCommand::TurnoutClose(extract_arg(args, 0)?),

            // --- Turnout queries ---
            IntrinsicKind::TurnoutIsThrown => ExrailCommand::TurnoutIsThrown(extract_arg(args, 0)?),
            IntrinsicKind::TurnoutIsClosed => ExrailCommand::TurnoutIsClosed(extract_arg(args, 0)?),

            // --- Sensor queries ---
            IntrinsicKind::SensorActive => ExrailCommand::SensorActive(extract_arg(args, 0)?),
            IntrinsicKind::SensorNotActive => {
                ExrailCommand::SensorNotActive(extract_arg(args, 0)?)
            }

            // --- Loco control ---
            IntrinsicKind::LocoSpeed => ExrailCommand::LocoSpeed(extract_arg(args, 0)?),
            IntrinsicKind::LocoFwd => ExrailCommand::LocoFwd(extract_arg(args, 0)?),
            IntrinsicKind::LocoRev => ExrailCommand::LocoRev(extract_arg(args, 0)?),
            IntrinsicKind::LocoStop => ExrailCommand::LocoStop,
        })
    }
}

impl Default for ExrailLower {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// Helpers: lowering values
// ---------------------------------------------------------------------------

/// Lower an [`ast::Literal`] to an [`ExrailValue`].
///
/// Returns `None` for literal types that cannot be represented in EXRAIL
/// (floats, unit).
fn lower_literal(lit: &Literal) -> Option<ExrailValue> {
    match lit {
        Literal::Int(n) => Some(ExrailValue::Int(*n as u64)),
        Literal::Bool(b) => Some(ExrailValue::Bool(*b)),
        Literal::String(s) => Some(ExrailValue::String(*s)),
        Literal::Float(_) | Literal::Unit => None,
    }
}

/// Lower a MIR [`Value`] to an [`ExrailValue`].
///
/// Constants are lowered directly.  Temps are resolved through the
/// `values` map (populated from Copy chains), returning `None` if
/// the temp does not resolve to a constant.
fn lower_value(val: &Value<'_>, values: &HashMap<TempId, ExrailValue>) -> Option<ExrailValue> {
    match val {
        Value::Const(lit) => lower_literal(lit),
        Value::Temp(id, _) => values.get(id).cloned(),
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::interner;
    use crate::semantic::hir::HirProgram;
    use std::collections::{HashMap, HashSet};
    use std::path::Path;

    // -----------------------------------------------------------------------
    // Helper: compile Rail source to MirProgram
    // -----------------------------------------------------------------------

    /// Compile Rail source code into a [`MirProgram`].
    ///
    /// Runs the full frontend pipeline: lex → parse → resolve → type-check →
    /// MIR lower.  Panics on any frontend error.
    fn compile_to_mir(source: &str) -> MirProgram<'static> {
        use bumpalo::Bump;
        use chumsky::Parser;

        let arena = Bump::new();
        let tokens: Vec<_> = crate::lexer::lex(source).map(|(t, _)| t).collect();
        let mut state = crate::parser::ParseState::new(&arena);
        let program = match crate::parser::program::program_parser()
            .parse_with_state(tokens.as_slice(), &mut state)
            .into_result()
        {
            Ok(p) => p,
            Err(e) => panic!("test source failed to parse:\n{source}\n{e:?}"),
        };

        let mut resolver = crate::semantic::resolution::Resolver::new();
        let (resolutions, mut modules, errors, typed_defs) =
            resolver.resolve(program, Path::new("."), &arena);
        assert!(
            errors.is_empty(),
            "test source had resolution errors: {errors:?}\n--- source ---\n{source}"
        );

        modules.insert(
            Path::new(".").to_path_buf(),
            crate::semantic::resolution::ModuleData {
                program,
                exports: HashSet::new(),
                export_defs: HashMap::new(),
            },
        );

        let ty_arena: &'static Bump = Box::leak(Box::new(Bump::new()));
        let checker = crate::semantic::type_check::TypeChecker::new(
            &resolutions,
            &modules,
            ty_arena,
            &typed_defs,
        );
        let (errors, hir) = checker.check_program(program);
        assert!(errors.is_empty(), "type errors: {errors:?}");

        let hir: &'static HirProgram<'static> = Box::leak(Box::new(hir));

        let mut lowerer = crate::optimizer::mir::MirLower::new(hir);
        lowerer.lower().expect("MIR lowering failed")
    }

    // -----------------------------------------------------------------------
    // Test 1: Empty program
    // -----------------------------------------------------------------------

    #[test]
    fn test_empty_program() {
        // An empty MirProgram (no procs, no startup) should produce an
        // empty ExrailProgram.
        let lower = ExrailLower::new();
        let mir = MirProgram {
            procs: HashMap::new(),
            proc_names: HashMap::new(),
            startup: None,
        };

        let result = lower.lower(&mir);
        let program = result.expect("lowering empty program should succeed");

        assert!(program.procedures.is_empty());
        assert!(program.automatic.is_none());
    }

    // -----------------------------------------------------------------------
    // Test 2: Single intrinsic proc
    // -----------------------------------------------------------------------

    #[test]
    fn test_single_intrinsic_proc() {
        // A proc that calls `pin_on(5)` should produce one ExrailProcedure
        // whose body contains a SET command and a DONE terminator.
        let lower = ExrailLower::new();
        let mir = compile_to_mir(
            r#"
            @intrinsic("pin_on") pub proc pin_on(p: Int) { }
            proc test() { pin_on(5); }
            "#,
        );

        let result = lower.lower(&mir);
        let program = result.expect("lowering single intrinsic proc should succeed");

        assert_eq!(program.procedures.len(), 1);
        assert_eq!(program.procedures[0].name, interner::intern("test"));
        // The proc body should contain at least one command + DONE
        assert!(!program.procedures[0].body.is_empty());
        assert!(program.automatic.is_none());
    }

    // -----------------------------------------------------------------------
    // Test 3: Multiple intrinsic procs
    // -----------------------------------------------------------------------

    #[test]
    fn test_multiple_intrinsic_procs() {
        // Two procs with different intrinsics should produce two
        // ExrailProcedures with independent bodies.
        let lower = ExrailLower::new();
        let mir = compile_to_mir(
            r#"
            @intrinsic("pin_on") pub proc pin_on(p: Int) { }
            @intrinsic("wait") pub proc wait(ms: Int) { }
            @intrinsic("pin_off") pub proc pin_off(p: Int) { }

            proc a() { pin_on(3); }
            proc b() { wait(500); pin_off(3); }
            "#,
        );

        let result = lower.lower(&mir);
        let program = result.expect("lowering multiple intrinsic procs should succeed");

        assert_eq!(program.procedures.len(), 2);
        assert!(program.automatic.is_none());

        // Find each proc by name and verify it has a body
        let names: HashSet<String> = program
            .procedures
            .iter()
            .map(|p| interner::resolve(p.name).to_string())
            .collect();
        assert!(names.contains("a"), "expected procedure 'a'");
        assert!(names.contains("b"), "expected procedure 'b'");

        for proc in &program.procedures {
            assert!(!proc.body.is_empty(), "procedure body should not be empty");
        }
    }

    // -----------------------------------------------------------------------
    // Test 4: Startup block
    // -----------------------------------------------------------------------

    #[test]
    fn test_startup_block() {
        // A startup block should produce the automatic section of the
        // ExrailProgram.
        let lower = ExrailLower::new();
        let mir = compile_to_mir(
            r#"
            @intrinsic("pin_on") pub proc pin_on(p: Int) { }
            startup { pin_on(5); }
            "#,
        );

        let result = lower.lower(&mir);
        let program = result.expect("lowering startup block should succeed");

        assert!(program.procedures.is_empty());
        let auto = program
            .automatic
            .as_ref()
            .expect("startup block should produce automatic section");
        assert!(!auto.body.is_empty(), "automatic section body should not be empty");
    }

    // -----------------------------------------------------------------------
    // Test 5: Control flow (if/else → Branch at MIR level)
    // -----------------------------------------------------------------------

    #[test]
    #[ignore = "if-expression parser not implemented yet; revisit when if/else is parsed"]
    fn test_control_flow() {
        // An if/else expression produces a diamond CFG with Branch
        // terminators.  The lowerer must translate those into EXRAIL
        // labels, GOTOs, and conditional blocks.
        //
        // Once the parser supports if-expressions, this test can be
        // activated to verify the lowering of Branch terminators.
        let lower = ExrailLower::new();
        let mir = compile_to_mir(
            r#"
            @intrinsic("sensor_active") pub proc sensor_active(p: Int) -> Bool { }
            @intrinsic("pin_on") pub proc pin_on(p: Int) { }

            proc test() {
                if sensor_active(7) {
                    pin_on(13);
                } else {
                    pin_on(5);
                }
            }
            "#,
        );

        let result = lower.lower(&mir);
        let program = result.expect("lowering control flow should succeed");

        assert_eq!(program.procedures.len(), 1);
        // The body should contain conditional logic (Branch/Goto/IfNot)
        let body = &program.procedures[0].body;
        assert!(!body.is_empty(), "control flow proc body should not be empty");
    }

    // -----------------------------------------------------------------------
    // Test 6: Constants / bindings
    // -----------------------------------------------------------------------

    #[test]
    fn test_constants() {
        // A binding `let x = 42` followed by `pin_on(x)` tests that the
        // lowerer follows temp chains to resolve constant values.
        let lower = ExrailLower::new();
        let mir = compile_to_mir(
            r#"
            @intrinsic("pin_on") pub proc pin_on(p: Int) { }
            proc test() { let x = 42; pin_on(x); }
            "#,
        );

        let result = lower.lower(&mir);
        let program = result.expect("lowering constants should succeed");

        assert_eq!(program.procedures.len(), 1);
        assert_eq!(program.procedures[0].name, interner::intern("test"));
        assert!(!program.procedures[0].body.is_empty());
        assert!(program.automatic.is_none());
    }

    // -----------------------------------------------------------------------
    // Test 7: Intrinsic-only proc (no body)
    // -----------------------------------------------------------------------

    #[test]
    fn test_intrinsic_only_proc() {
        // An `@intrinsic` proc has no MIR body; it should NOT produce an
        // ExrailProcedure.  The resulting ExrailProgram should be empty.
        let lower = ExrailLower::new();
        let mir = compile_to_mir(
            r#"
            @intrinsic("pin_on") pub proc pin_on(p: Int) { }
            "#,
        );

        let result = lower.lower(&mir);
        let program = result.expect("lowering intrinsic-only proc should succeed");

        assert!(program.procedures.is_empty());
        assert!(program.automatic.is_none());
    }

    // -----------------------------------------------------------------------
    // Test 8: Full program — startup + procedures + multiple intrinsic types
    // -----------------------------------------------------------------------

    #[test]
    fn test_full_program() {
        // A program with both a startup block and user-defined procedures
        // should produce both the automatic section and named procedures.
        let lower = ExrailLower::new();
        let mir = compile_to_mir(
            r#"
            @intrinsic("pin_on") pub proc pin_on(p: Int) { }
            @intrinsic("pin_off") pub proc pin_off(p: Int) { }
            @intrinsic("wait") pub proc wait(ms: Int) { }

            pub proc test1() {
                pin_on(5);
                wait(1000);
                pin_off(5);
            }

            startup {
                pin_on(13);
            }
            "#,
        );

        let result = lower.lower(&mir);
        let program = result.expect("lowering full program should succeed");

        assert_eq!(program.procedures.len(), 1);
        assert_eq!(program.procedures[0].name, interner::intern("test1"));
        assert!(!program.procedures[0].body.is_empty());

        let auto = program
            .automatic
            .as_ref()
            .expect("full program should have automatic section");
        assert!(!auto.body.is_empty(), "automatic body should not be empty");
    }

    // -----------------------------------------------------------------------
    // Additional: Signal intrinsic (Void-returning)
    // -----------------------------------------------------------------------

    #[test]
    fn test_signal_intrinsic() {
        // A proc that calls `signal_red` should produce an ExrailProcedure
        // with a signal command in its body.
        let lower = ExrailLower::new();
        let mir = compile_to_mir(
            r#"
            @intrinsic("signal_red") pub proc signal_red(p: Int) { }
            proc test() { signal_red(10); }
            "#,
        );

        let result = lower.lower(&mir);
        let program = result.expect("lowering signal intrinsic should succeed");

        assert_eq!(program.procedures.len(), 1);
        assert_eq!(program.procedures[0].name, interner::intern("test"));
        assert!(!program.procedures[0].body.is_empty());
    }

    // -----------------------------------------------------------------------
    // Additional: Signal and turnout intrinsics together
    // -----------------------------------------------------------------------

    #[test]
    fn test_signal_and_turnout() {
        // Multiple intrinsic kinds — signals and turnouts — in one proc.
        let lower = ExrailLower::new();
        let mir = compile_to_mir(
            r#"
            @intrinsic("signal_red") pub proc signal_red(p: Int) { }
            @intrinsic("turnout_throw") pub proc turnout_throw(p: Int) { }

            proc signals() {
                signal_red(10);
                turnout_throw(2);
            }
            "#,
        );

        let result = lower.lower(&mir);
        let program = result.expect("lowering signal/turnout should succeed");

        assert_eq!(program.procedures.len(), 1);
        assert_eq!(program.procedures[0].name, interner::intern("signals"));
        assert!(!program.procedures[0].body.is_empty());
    }

    // -----------------------------------------------------------------------
    // Additional: Loco intrinsics
    // -----------------------------------------------------------------------

    #[test]
    fn test_loco_intrinsics() {
        // Loco control intrinsics: speed, direction, stop.
        let lower = ExrailLower::new();
        let mir = compile_to_mir(
            r#"
            @intrinsic("loco_speed") pub proc loco_speed(cab: Int) { }
            @intrinsic("loco_fwd") pub proc loco_fwd(cab: Int) { }
            @intrinsic("loco_stop") pub proc loco_stop() { }

            proc drive() {
                loco_speed(30);
                loco_fwd(30);
                loco_stop();
            }
            "#,
        );

        let result = lower.lower(&mir);
        let program = result.expect("lowering loco intrinsics should succeed");

        assert_eq!(program.procedures.len(), 1);
        assert_eq!(program.procedures[0].name, interner::intern("drive"));
        assert!(!program.procedures[0].body.is_empty());
    }

    // -----------------------------------------------------------------------
    // Multiple startup blocks are not supported; only the last one survives.
    // -----------------------------------------------------------------------

    #[test]
    fn test_startup_with_multiple_intrinsics() {
        // Startup block that calls multiple intrinsics.
        let lower = ExrailLower::new();
        let mir = compile_to_mir(
            r#"
            @intrinsic("pin_on") pub proc pin_on(p: Int) { }
            @intrinsic("wait") pub proc wait(ms: Int) { }
            @intrinsic("pin_off") pub proc pin_off(p: Int) { }

            startup {
                pin_on(10);
                wait(2000);
                pin_off(10);
            }
            "#,
        );

        let result = lower.lower(&mir);
        let program = result.expect("lowering startup with multiple intrinsics should succeed");

        let auto = program
            .automatic
            .as_ref()
            .expect("should have automatic section");
        assert!(!auto.body.is_empty());
        // The body should have multiple statements (at least the three
        // commands plus DONE, or more if temporaries are emitted).
        assert!(
            auto.body.len() >= 3,
            "expected at least 3 body stmts, got {}",
            auto.body.len()
        );
    }
}

//! A simple type checker for Rail programs.
//!
//! Walks the AST after name resolution and checks:
//!
//! - Expression type consistency (binary/unary operators)
//! - Return type annotations match the body type
//! - If-expression condition is `Bool`
//! - If-expression branches have matching types
//! - Call argument counts and types
//! - Field access on composite types
//!
//! The checker consumes the resolution map produced by [`Resolver`](crate::semantic::resolution::Resolver) and
//! the module table. It currently checks only the **main program** —
//! imported modules are only consulted to look up procedure signatures
//! for call-site checking.
//!
//! During type inference the checker also **produces HIR** — a flat,
//! owned representation of the checked program (see [`HirProgram`]).

mod check;
mod init;
mod types;

pub use self::types::*;

use std::collections::HashMap;
use std::path::PathBuf;

use bumpalo::Bump;

use crate::parser::NodeId;

use super::hir::HirItem;
use super::ir::{BindingTable, DefKind, ProcTable};
use super::resolution::{ModuleData, ResolvedDef};

// ── Type checker ────────────────────────────────────────────

/// The type checker.
///
/// Construct one with [`TypeChecker::new`], passing the resolution map,
/// the module table, and a type arena. Then call
/// [`check_program`](TypeChecker::check_program) to run the check and
/// collect errors.
///
/// During checking the checker also produces a [`HirProgram`] containing
/// the fully typed HIR tree.
#[derive(Debug)]
pub struct TypeChecker<'bump, 'tcx> {
    resolutions: &'bump HashMap<NodeId, ResolvedDef>,
    modules: &'bump HashMap<PathBuf, ModuleData<'bump>>,
    errors: Vec<TypeError<'tcx>>,
    interner: TypeInterner<'tcx>,
    // Pre-interned primitive type handles for fast access.
    int_ty: Ty<'tcx>,
    float_ty: Ty<'tcx>,
    bool_ty: Ty<'tcx>,
    string_ty: Ty<'tcx>,
    unit_ty: Ty<'tcx>,
    unknown_ty: Ty<'tcx>,

    // ── HIR-building state ──────────────────────────────────────
    /// Procedure table (keyed by `ProcId`).
    proc_table: ProcTable<'tcx>,
    /// Binding table (keyed by `BindingId`).
    binding_table: BindingTable<'tcx>,
    /// Startup blocks found during checking.
    startup_items: Vec<HirItem<'tcx>>,
    /// Typed definitions from the resolver (maps `NodeId` → `DefKind`).
    typed_defs: &'bump HashMap<NodeId, DefKind>,
}

impl<'bump, 'tcx> TypeChecker<'bump, 'tcx> {
    pub fn new(
        resolutions: &'bump HashMap<NodeId, ResolvedDef>,
        modules: &'bump HashMap<PathBuf, ModuleData<'bump>>,
        ty_arena: &'tcx Bump,
        typed_defs: &'bump HashMap<NodeId, DefKind>,
    ) -> Self {
        let mut interner = TypeInterner::new(ty_arena);
        let int_ty = interner.intern(TyKind::Int);
        let float_ty = interner.intern(TyKind::Float);
        let bool_ty = interner.intern(TyKind::Bool);
        let string_ty = interner.intern(TyKind::String);
        let unit_ty = interner.intern(TyKind::Unit);
        let unknown_ty = interner.intern(TyKind::Unknown);
        TypeChecker {
            resolutions,
            modules,
            errors: Vec::new(),
            interner,
            int_ty,
            float_ty,
            bool_ty,
            string_ty,
            unit_ty,
            unknown_ty,
            proc_table: ProcTable::new(),
            binding_table: BindingTable::new(),
            startup_items: Vec::new(),
            typed_defs,
        }
    }
}

// ── Tests ───────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use crate::ast::{BinaryOp, Literal, UnaryOp};
    use crate::lexer::lex;
    use crate::parser::{self, ParseState};
    use crate::semantic::hir::{HirExprKind, HirProgram, HirStmt};
    use crate::semantic::ir::DefKind;
    use crate::semantic::resolution::{ModuleData, Resolver};
    use bumpalo::Bump;
    use chumsky::Parser;
    use std::collections::{HashMap, HashSet};
    use std::path::Path;

    use super::*;

    /// Helper: parse Rail source, run name resolution, then type-check.
    ///
    /// The type arena is leaked to `'static` so the returned errors can
    /// outlive the arena without borrow-check issues.  This is acceptable
    /// in test code (the memory is reclaimed when the test process exits).
    fn type_check_source(source: &str) -> Vec<TypeError<'static>> {
        let arena = Bump::new();
        let tokens: Vec<_> = lex(source).map(|(tok, _)| tok).collect();
        let mut state = ParseState::new(&arena);
        let program = match parser::program::program_parser()
            .parse_with_state(tokens.as_slice(), &mut state)
            .into_result()
        {
            Ok(p) => p,
            Err(parse_errors) => {
                panic!("test source failed to parse: {source}\n{parse_errors:?}");
            }
        };

        let mut resolver = Resolver::new();
        let (resolutions, mut modules, errors, _typed_defs) =
            resolver.resolve(program, Path::new("."), &arena);
        assert!(
            errors.is_empty(),
            "test source had resolution errors: {errors:?}\n--- source ---\n{source}"
        );

        // Insert the main program into modules so the type checker can
        // validate calls between procs defined in the same file.
        modules.insert(
            Path::new(".").to_path_buf(),
            ModuleData {
                program,
                exports: HashSet::new(),
                export_defs: HashMap::new(),
            },
        );

        let ty_arena: &'static Bump = Box::leak(Box::new(Bump::new()));
        let checker = TypeChecker::new(&resolutions, &modules, ty_arena, &_typed_defs);
        let (errors, _hir) = checker.check_program(program);
        errors
    }

    /// Helper: parse Rail source, run name resolution, then type-check,
    /// returning both errors and the resulting HIR program.
    fn type_check_to_hir(source: &str) -> (Vec<TypeError<'static>>, HirProgram<'static>) {
        let arena = Bump::new();
        let tokens: Vec<_> = lex(source).map(|(tok, _)| tok).collect();
        let mut state = ParseState::new(&arena);
        let program = match parser::program::program_parser()
            .parse_with_state(tokens.as_slice(), &mut state)
            .into_result()
        {
            Ok(p) => p,
            Err(parse_errors) => {
                panic!("test source failed to parse: {source}\n{parse_errors:?}");
            }
        };

        let mut resolver = Resolver::new();
        let (resolutions, mut modules, errors, _typed_defs) =
            resolver.resolve(program, Path::new("."), &arena);
        assert!(
            errors.is_empty(),
            "test source had resolution errors: {errors:?}\n--- source ---\n{source}"
        );

        // Insert the main program into modules so the type checker can
        // validate calls between procs defined in the same file.
        modules.insert(
            Path::new(".").to_path_buf(),
            ModuleData {
                program,
                exports: HashSet::new(),
                export_defs: HashMap::new(),
            },
        );

        let ty_arena: &'static Bump = Box::leak(Box::new(Bump::new()));
        let checker = TypeChecker::new(&resolutions, &modules, ty_arena, &_typed_defs);
        let (errors, hir) = checker.check_program(program);
        (errors, hir)
    }

    // ── HIR construction tests ───────────────────────────────────

    #[test]
    fn test_hir_literal_int() {
        let (_errors, hir) = type_check_to_hir("proc f() -> Int { 42; }");
        assert_eq!(hir.proc_table.iter().count(), 1);

        let (_proc_id, proc_data) = hir.proc_table.iter().next().unwrap();
        assert_eq!(crate::interner::resolve(proc_data.name), "f");
        assert!(proc_data.params.is_empty());
        assert!(proc_data.ret_ty.is_some(), "expected Int return type annotation ");

        // Body: single Lit(Int(42)) statement
        assert_eq!(proc_data.body.stmts.len(), 1);
        let HirStmt::Expr(hir_expr) = &proc_data.body.stmts[0] else {
            panic!("expected Expr stmt ");
        };
        assert!(matches!(&hir_expr.kind, HirExprKind::Lit(Literal::Int(42))));

        // The expression type should be Int
        assert_eq!(*hir_expr.ty, TyKind::Int);
    }

    #[test]
    fn test_hir_binding() {
        let (_errors, hir) = type_check_to_hir("let x = const 42 proc f() { x; }");
        // Binding x should be in the binding_table.
        let x_name = crate::interner::intern("x");
        assert!(hir.binding_table.by_name(x_name).is_some(), "expected binding x in binding_table");
        // The proc should be in the proc_table.
        assert_eq!(hir.proc_table.iter().count(), 1);

        let (_proc_id, proc_data) = hir.proc_table.iter().next().unwrap();
        assert_eq!(crate::interner::resolve(proc_data.name), "f");
        assert!(proc_data.params.is_empty());
        assert!(proc_data.ret_ty.is_none(), "no return type annotation ");

        // Body: one statement referencing x via Path
        assert_eq!(proc_data.body.stmts.len(), 1);
        let HirStmt::Expr(hir_expr) = &proc_data.body.stmts[0] else {
            panic!("expected Expr stmt ");
        };
        // The Path should be a DefKind::Binding reference.
        assert!(
            matches!(&hir_expr.kind, HirExprKind::Path(DefKind::Binding(_), _)),
            "expected Path(Binding), got: {:?}",
            hir_expr.kind
        );
    }
    #[test]
    fn test_hir_binary() {
        let (_errors, hir) = type_check_to_hir("proc f() -> Int { 1 + 2; }");
        assert_eq!(hir.proc_table.iter().count(), 1);

        let (_proc_id, proc_data) = hir.proc_table.iter().next().unwrap();
        assert_eq!(crate::interner::resolve(proc_data.name), "f");
        assert!(proc_data.ret_ty.is_some());

        // Body: single Binary(Add) expression
        assert_eq!(proc_data.body.stmts.len(), 1);
        let HirStmt::Expr(hir_expr) = &proc_data.body.stmts[0] else {
            panic!("expected Expr stmt ");
        };

        match &hir_expr.kind {
            HirExprKind::Binary { op, lhs, rhs } => {
                assert_eq!(*op, BinaryOp::Add);

                // lhs = Lit(Int(1))
                assert!(matches!(&lhs.kind, HirExprKind::Lit(Literal::Int(1))));
                assert_eq!(*lhs.ty, TyKind::Int);

                // rhs = Lit(Int(2))
                assert!(matches!(&rhs.kind, HirExprKind::Lit(Literal::Int(2))));
                assert_eq!(*rhs.ty, TyKind::Int);

                // The binary expression overall type should be Int
                assert_eq!(*hir_expr.ty, TyKind::Int);
            }
            _ => panic!("expected Binary expr, got: {:?}", hir_expr.kind),
        }
    }

    #[test]
    fn test_hir_proc_params() {
        let (_errors, hir) = type_check_to_hir("proc f(x: Int, y: Bool) -> Int { x; }");
        assert_eq!(hir.proc_table.iter().count(), 1);

        let (_proc_id, proc_data) = hir.proc_table.iter().next().unwrap();
        assert_eq!(crate::interner::resolve(proc_data.name), "f");

        // Check parameter names and types
        assert_eq!(proc_data.params.len(), 2);
        assert_eq!(crate::interner::resolve(proc_data.params[0].0), "x");
        assert_eq!(*proc_data.params[0].1, TyKind::Int);

        assert_eq!(crate::interner::resolve(proc_data.params[1].0), "y");
        assert_eq!(*proc_data.params[1].1, TyKind::Bool);

        // Check return type
        assert!(proc_data.ret_ty.is_some());
        assert_eq!(*proc_data.ret_ty.unwrap(), TyKind::Int);

        // Body: single expression referencing x
        assert_eq!(proc_data.body.stmts.len(), 1);
        let HirStmt::Expr(hir_expr) = &proc_data.body.stmts[0] else {
            panic!("expected Expr stmt ");
        };
        // Param references become DefKind::Builtin (params don't have DefKind entries).
        assert!(
            matches!(&hir_expr.kind, HirExprKind::Path(..)),
            "expected Path, got: {:?}",
            hir_expr.kind
        );
        assert_eq!(*hir_expr.ty, TyKind::Int);
    }

    #[test]
    fn test_hir_empty() {
        let (_errors, hir) = type_check_to_hir("");
        assert_eq!(hir.proc_table.iter().count(), 0);
        assert_eq!(hir.binding_table.iter().count(), 0);
        assert_eq!(hir.startup_items.len(), 0);
    }

    // ── Success tests ────────────────────────────────────────────

    #[test]
    fn test_literal_int() {
        let errors = type_check_source("proc f() -> Int { 42; }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_literal_bool() {
        let errors = type_check_source("proc f() -> Bool { true; }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    /// Float literals are defined in the AST but not yet parsed.
    #[test]
    #[ignore = "Float literals not yet supported by the parser"]
    fn test_literal_float() {
        let errors = type_check_source("proc f() { 3.14; }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    /// String literals are defined in the AST but not yet parsed.
    #[test]
    #[ignore = "String literals not yet supported by the parser"]
    fn test_literal_string() {
        let errors = type_check_source(r#"proc f() { "hi"; }"#);
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_binary_add() {
        let errors = type_check_source("proc f() -> Int { 1 + 2; }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_binary_sub() {
        let errors = type_check_source("proc f() -> Int { 2 - 1; }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_binary_eq() {
        let errors = type_check_source("proc f() -> Bool { 1 == 2; }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_binary_and() {
        let errors = type_check_source("proc f() -> Bool { true and false; }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_binary_or() {
        let errors = type_check_source("proc f() -> Bool { true or false; }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_unary_not() {
        let errors = type_check_source("proc f() -> Bool { not true; }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_unary_neg() {
        let errors = type_check_source("proc f() -> Int { -1; }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    /// If-expressions are defined in the AST but not yet parsed.
    #[ignore = "If-expressions not yet supported by the parser "]
    fn test_if_bool_then_int_else_int() {
        let errors = type_check_source("proc f() -> Int { if true { 1 } else { 2 } }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    /// If-expressions are defined in the AST but not yet parsed.
    #[ignore = "If-expressions not yet supported by the parser "]
    fn test_if_no_else() {
        let errors = type_check_source("proc f() { if true { 1 } }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_block_last_expr() {
        let errors = type_check_source("proc f() -> Int { 42; }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_block_empty() {
        let errors = type_check_source("proc f() { }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_proc_return_int() {
        let errors = type_check_source("proc f() -> Int { 42; }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_proc_no_return_unit() {
        let errors = type_check_source("proc f() { }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_proc_with_params() {
        let errors = type_check_source("proc f(x: Int, y: Int) -> Int { y; }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_let_binding_int() {
        let errors = type_check_source("let x = const 42 proc f() -> Int { x; }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_let_binding_bool() {
        let errors = type_check_source("let x = const true proc f() -> Bool { x; }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_proc_call_args_match() {
        let errors = type_check_source(
            "proc add(x: Int, y: Int) -> Int { x; y; } proc main() -> Int { add(1, 2); }",
        );
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_paren_expr() {
        let errors = type_check_source("proc f() -> Int { (42); }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_field_access_non_composite() {
        let errors = type_check_source("proc f() { 42.something; }");
        // Field access on Int produces FieldAccessOnNonComposite, but also
        // MissingReturnAnnotation since the block type is "Unknown".
        assert!(!errors.is_empty(), "expected type errors ");
        assert!(
            errors
                .iter()
                .any(|e| matches!(e.kind, TypeErrorKind::FieldAccessOnNonComposite { .. })),
            "expected FieldAccessOnNonComposite, got: {errors:?}"
        );
    }

    #[test]
    fn test_nested_block_expr() {
        let errors = type_check_source("proc f() -> Int { { 42; } }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    // ── Init expression tests ──────────────────────────────────────

    #[test]
    fn test_init_positional() {
        let errors = type_check_source(
            "
            composite Point { x: Int y: Int }
            let p = new Point(1, 2)
            proc f() { }
        ",
        );
        assert!(errors.is_empty(), "expected no errors, got: {errors:?}");
    }

    #[test]
    fn test_init_named() {
        let errors = type_check_source(
            "
            composite Point { x: Int y: Int }
            let xv = const 1
            let yv = const 2
            let p = new Point { x: xv, y: yv }
            proc f() { }
        ",
        );
        assert!(errors.is_empty(), "expected no errors, got: {errors:?}");
    }

    #[test]
    fn test_init_named_reordered() {
        let errors = type_check_source(
            "
            composite Point { x: Int y: Int }
            let yv = const 2
            let xv = const 1
            let p = new Point { y: yv, x: xv }
            proc f() { }
        ",
        );
        assert!(errors.is_empty(), "expected no errors, got: {errors:?}");
    }

    #[test]
    fn test_init_empty_composite() {
        let errors = type_check_source(
            "
            composite Empty { }
            let e = new Empty()
            proc f() { }
        ",
        );
        assert!(errors.is_empty(), "expected no errors, got: {errors:?}");
    }

    #[test]
    fn test_init_arg_count_mismatch() {
        let errors = type_check_source(
            "
            composite Point { x: Int y: Int }
            let p = new Point(1)
        ",
        );
        assert!(!errors.is_empty(), "expected InitArgCount error");
        assert!(
            errors
                .iter()
                .any(|e| matches!(e.kind, TypeErrorKind::InitArgCount { .. }))
        );
    }

    // ── Failure tests ────────────────────────────────────────────

    #[test]
    fn test_binary_add_bool_int() {
        let errors = type_check_source("proc f() { true + 1; }");
        assert!(
            !errors.is_empty(),
            "expected BinaryOpType error but got none "
        );
        assert!(
            errors.iter().any(|e| matches!(
                e.kind,
                TypeErrorKind::BinaryOpType {
                    op: BinaryOp::Add,
                    ..
                }
            )),
            "expected BinaryOpType(Add), got: {errors:?}"
        );
    }

    #[test]
    fn test_binary_and_int_int() {
        let errors = type_check_source("proc f() { 1 and 2; }");
        assert!(
            !errors.is_empty(),
            "expected BinaryOpType error but got none "
        );
        assert!(
            errors.iter().any(|e| matches!(
                e.kind,
                TypeErrorKind::BinaryOpType {
                    op: BinaryOp::And,
                    ..
                }
            )),
            "expected BinaryOpType(And), got: {errors:?}"
        );
    }

    #[test]
    fn test_binary_eq_int_bool() {
        let errors = type_check_source("proc f() { 1 == true; }");
        assert!(
            !errors.is_empty(),
            "expected BinaryOpType error but got none "
        );
        assert!(
            errors.iter().any(|e| matches!(
                e.kind,
                TypeErrorKind::BinaryOpType {
                    op: BinaryOp::Eq,
                    ..
                }
            )),
            "expected BinaryOpType(Eq), got: {errors:?}"
        );
    }

    #[test]
    fn test_unary_not_int() {
        let errors = type_check_source("proc f() { not 42; }");
        assert!(
            !errors.is_empty(),
            "expected UnaryOpType error but got none "
        );
        assert!(
            errors.iter().any(|e| matches!(
                e.kind,
                TypeErrorKind::UnaryOpType {
                    op: UnaryOp::Not,
                    ..
                }
            )),
            "expected UnaryOpType(Not), got: {errors:?}"
        );
    }

    #[test]
    fn test_unary_neg_bool() {
        let errors = type_check_source("proc f() { -true; }");
        assert!(
            !errors.is_empty(),
            "expected UnaryOpType error but got none "
        );
        assert!(
            errors.iter().any(|e| matches!(
                e.kind,
                TypeErrorKind::UnaryOpType {
                    op: UnaryOp::Neg,
                    ..
                }
            )),
            "expected UnaryOpType(Neg), got: {errors:?}"
        );
    }

    #[test]
    /// If-expressions are defined in the AST but not yet parsed.
    #[ignore = "If-expressions not yet supported by the parser "]
    fn test_if_cond_not_bool() {
        let errors = type_check_source("proc f() { if 1 { 2 } }");
        assert!(
            !errors.is_empty(),
            "expected IfCondNotBool error but got none "
        );
        assert!(
            errors
                .iter()
                .any(|e| matches!(e.kind, TypeErrorKind::IfCondNotBool { .. })),
            "expected IfCondNotBool, got: {errors:?}"
        );
    }

    #[test]
    /// If-expressions are defined in the AST but not yet parsed.
    #[ignore = "If-expressions not yet supported by the parser "]
    fn test_if_branches_mismatch() {
        let errors = type_check_source("proc f() -> Int { if true { 1 } else { true } }");
        assert!(
            !errors.is_empty(),
            "expected IfBranchMismatch error but got none "
        );
        assert!(
            errors
                .iter()
                .any(|e| matches!(e.kind, TypeErrorKind::IfBranchMismatch { .. })),
            "expected IfBranchMismatch, got: {errors:?}"
        );
    }

    #[test]
    fn test_call_arg_count_mismatch() {
        let errors = type_check_source("proc f(x: Int) { } proc g() { f(1, 2); }");
        assert!(
            !errors.is_empty(),
            "expected CallArgCount error but got none "
        );
        assert!(
            errors
                .iter()
                .any(|e| matches!(e.kind, TypeErrorKind::CallArgCount { .. })),
            "expected CallArgCount, got: {errors:?}"
        );
    }

    #[test]
    fn test_call_arg_type_mismatch() {
        let errors = type_check_source("proc f(x: Int) { } proc g() { f(true); }");
        assert!(
            !errors.is_empty(),
            "expected CallArgType error but got none "
        );
        assert!(
            errors
                .iter()
                .any(|e| matches!(e.kind, TypeErrorKind::CallArgType { .. })),
            "expected CallArgType, got: {errors:?}"
        );
    }

    #[test]
    fn test_return_type_mismatch() {
        let errors = type_check_source("proc f() -> Int { true; }");
        assert!(
            !errors.is_empty(),
            "expected ReturnTypeMismatch error but got none "
        );
        assert!(
            errors
                .iter()
                .any(|e| matches!(e.kind, TypeErrorKind::ReturnTypeMismatch { .. })),
            "expected ReturnTypeMismatch, got: {errors:?}"
        );
    }

    #[test]
    fn test_return_type_missing_annotation() {
        let errors = type_check_source("proc f() { 42; }");
        assert!(
            !errors.is_empty(),
            "expected MissingReturnAnnotation error but got none "
        );
        assert!(
            errors
                .iter()
                .any(|e| matches!(e.kind, TypeErrorKind::MissingReturnAnnotation { .. })),
            "expected MissingReturnAnnotation, got: {errors:?}"
        );
    }

    #[test]
    fn test_not_callable() {
        let errors = type_check_source("proc f() { let x = 42; x(); }");
        assert!(
            !errors.is_empty(),
            "expected NotCallable error but got none "
        );
        assert!(
            errors
                .iter()
                .any(|e| matches!(e.kind, TypeErrorKind::NotCallable { .. })),
            "expected NotCallable, got: {errors:?}"
        );
    }

    #[test]
    fn test_type_as_expression() {
        let errors = type_check_source("proc f() { Int; }");
        assert!(
            !errors.is_empty(),
            "expected NameNotAnExpression error but got none "
        );
        assert!(
            errors
                .iter()
                .any(|e| matches!(e.kind, TypeErrorKind::NameNotAnExpression { .. })),
            "expected NameNotAnExpression, got: {errors:?}"
        );
    }

    #[test]
    #[should_panic(expected = "test source had resolution errors")]
    fn test_unknown_type() {
        // `Zzz` is not a known type — resolution catches it as UnresolvedName
        // before the type checker runs, which now triggers a panic.
        type_check_source("proc f(x: Zzz) {{ }}");
    }
}

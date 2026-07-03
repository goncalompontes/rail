use bumpalo::Bump;
use rail_core::interner::intern;
use rail_core::semantic::type_builder::TyKind;
use rail_core::semantic::type_builder::TypeInterner;

/// Helper to create Ty references (leaked Box, valid for 'static in tests).
fn make_ty(kind: TyKind<'static>) -> rail_core::semantic::type_builder::Ty<'static> {
    Box::leak(Box::new(kind))
}

#[test]
fn test_ty_kind_display_int() {
    assert_eq!(format!("{}", TyKind::Int), "Int");
}

#[test]
fn test_ty_kind_display_bool() {
    assert_eq!(format!("{}", TyKind::Bool), "Bool");
}

#[test]
fn test_ty_kind_display_float() {
    assert_eq!(format!("{}", TyKind::Float), "Float");
}

#[test]
fn test_ty_kind_display_string() {
    assert_eq!(format!("{}", TyKind::String), "String");
}

#[test]
fn test_ty_kind_display_unit() {
    assert_eq!(format!("{}", TyKind::Unit), "Unit");
}

#[test]
fn test_ty_kind_display_never() {
    assert_eq!(format!("{}", TyKind::Never), "Never");
}

#[test]
fn test_ty_kind_display_unknown() {
    assert_eq!(format!("{}", TyKind::Unknown), "Unknown");
}

#[test]
fn test_ty_kind_display_composite() {
    let kind = TyKind::Composite(intern("MyType"));
    assert_eq!(format!("{kind}"), "MyType");
}

#[test]
fn test_ty_kind_display_fn_def() {
    let params: &[rail_core::semantic::type_builder::Ty<'static>] =
        Box::leak(Box::new([make_ty(TyKind::Int), make_ty(TyKind::Bool)]));
    let kind = TyKind::FnDef {
        params,
        ret: make_ty(TyKind::Unit),
    };
    let s = format!("{kind}");
    assert!(s.contains("Fn("), "FnDef display should contain Fn(: {s}");
}

#[test]
fn test_type_interner_dedup() {
    let arena = Bump::new();
    let mut interner = TypeInterner::new(&arena);
    let t1 = interner.intern(TyKind::Int);
    let t2 = interner.intern(TyKind::Int);
    // Same type should return the same reference
    assert!(
        std::ptr::eq(t1, t2),
        "same TyKind should dedup to same ptr"
    );
}

#[test]
fn test_type_interner_different_types() {
    let arena = Bump::new();
    let mut interner = TypeInterner::new(&arena);
    let t1 = interner.intern(TyKind::Int);
    let t2 = interner.intern(TyKind::Bool);
    assert!(
        !std::ptr::eq(t1, t2),
        "different TyKind should be different ptrs"
    );
}

use rail_core::ast::{BinaryOp, Literal, UnaryOp};
use rail_core::intrinsic::IntrinsicKind;
use rail_core::interner::intern;
use rail_core::optimizer::types::*;
use rail_core::semantic::ir::ProcId;
use slotmap::SlotMap;

/// Create a Ty for use in tests.
fn make_ty() -> rail_core::semantic::type_builder::Ty<'static> {
    Box::leak(Box::new(rail_core::semantic::type_builder::TyKind::Int))
}

/// Helper to create a Temp value.
fn temp(id: u32) -> Value<'static> {
    Value::Temp(TempId::from_u32(id), make_ty())
}

/// Helper to create a Const value.
fn const_int(n: i64) -> Value<'static> {
    Value::Const(Literal::Int(n))
}

#[test]
fn test_walk_operands_binary() {
    let op = Op::Binary {
        op: BinaryOp::Add,
        lhs: temp(0),
        rhs: const_int(1),
    };
    let mut count = 0;
    op.walk_operands(&mut |_| count += 1);
    assert_eq!(count, 2, "binary should visit 2 operands");
}

#[test]
fn test_walk_operands_unary() {
    let op = Op::Unary {
        op: UnaryOp::Not,
        operand: const_int(1),
    };
    let mut count = 0;
    op.walk_operands(&mut |_| count += 1);
    assert_eq!(count, 1, "unary should visit 1 operand");
}

#[test]
fn test_walk_operands_call() {
    let mut ids: SlotMap<ProcId, ()> = SlotMap::with_key();
    let callee = ids.insert(());
    let op = Op::Call {
        callee,
        args: vec![temp(0), temp(1)],
    };
    let mut count = 0;
    op.walk_operands(&mut |_| count += 1);
    assert_eq!(count, 2, "call should visit 2 args");
}

#[test]
fn test_walk_operands_make_composite() {
    let op = Op::MakeComposite {
        ty: make_ty(),
        args: vec![const_int(1), const_int(2), const_int(3)],
    };
    let mut count = 0;
    op.walk_operands(&mut |_| count += 1);
    assert_eq!(count, 3, "make_composite should visit 3 args");
}

#[test]
fn test_walk_operands_intrinsic() {
    let op = Op::Intrinsic {
        kind: IntrinsicKind::PinOn,
        args: vec![const_int(22)],
    };
    let mut count = 0;
    op.walk_operands(&mut |_| count += 1);
    assert_eq!(count, 1, "intrinsic should visit 1 arg");
}

#[test]
fn test_walk_operands_copy() {
    let op = Op::Copy(temp(0));
    let mut count = 0;
    op.walk_operands(&mut |_| count += 1);
    assert_eq!(count, 1, "copy should visit 1 operand");
}

#[test]
fn test_walk_operands_field() {
    let op = Op::Field {
        receiver: temp(0),
        name: intern("x"),
    };
    let mut count = 0;
    op.walk_operands(&mut |_| count += 1);
    assert_eq!(count, 1, "field should visit 1 operand");
}

#[test]
fn test_walk_operands_method_call() {
    let op = Op::MethodCall {
        receiver: temp(0),
        method: intern("foo"),
        args: vec![const_int(1), const_int(2)],
    };
    let mut count = 0;
    op.walk_operands(&mut |_| count += 1);
    assert_eq!(
        count, 3,
        "method_call should visit receiver + 2 args"
    );
}

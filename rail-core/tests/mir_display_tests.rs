/// Test Display for Value::Const with various literal types.
#[test]
fn test_value_display_const_int() {
    use rail_core::ast::Literal;
    use rail_core::optimizer::types::Value;
    let v = Value::Const(Literal::Int(42));
    assert_eq!(v.to_string(), "42");
}

#[test]
fn test_value_display_const_bool() {
    use rail_core::ast::Literal;
    use rail_core::optimizer::types::Value;
    assert_eq!(Value::Const(Literal::Bool(true)).to_string(), "true");
    assert_eq!(Value::Const(Literal::Bool(false)).to_string(), "false");
}

#[test]
fn test_value_display_const_unit() {
    use rail_core::ast::Literal;
    use rail_core::optimizer::types::Value;
    assert_eq!(Value::Const(Literal::Unit).to_string(), "()");
}

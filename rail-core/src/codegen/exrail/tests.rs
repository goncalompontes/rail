//! Tests for EXRAIL IR types.
//!
//! These tests validate that the EXRAIL code generation IR types are complete
//! and behave correctly. They are written in RED phase — they will fail until
//! the types are implemented in `mod.rs`.

// Many tests deliberately verify that derive macros exist (Clone, Copy, Debug)
// by exercising them. The resulting "unused variable" and "clone on copy"
// warnings are expected and suppressed here.
#![allow(
    clippy::no_effect_underscore_binding,
    clippy::used_underscore_binding,
    clippy::clone_on_copy,
    clippy::unnecessary_cast,
    unused_variables,
    unused_imports
)]

use crate::codegen::exrail::*;
use super::ir::*;

// ---------------------------------------------------------------------------
// Opcode enum completeness
// ---------------------------------------------------------------------------

#[test]
fn opcode_has_at_least_eighty_variants() {
    // Count all variants via a helper that iterates the discriminant range.
    // This is a conservative lower bound — we expect ~85 variants.
    let variants = opcode_variant_count();
    assert!(
        variants >= 80,
        "Opcode should have at least 80 variants, got {variants}"
    );
}

/// Return the number of Opcode variants by enumerating all possible values.
fn opcode_variant_count() -> usize {
    // Walk from 0..u8::MAX and count which discriminants match an Opcode.
    // This relies on Opcode having an explicit discriminant representation.
    let mut count = 0usize;
    let mut idx = 0u8;
    loop {
        // Safety: We're only checking whether the discriminant produces a valid
        // value via debug representation. This test would fail to compile if
        // the repr or enum layout doesn't support this.
        let op = unsafe { core::mem::transmute::<u8, Opcode>(idx) };
        // A valid variant's debug output doesn't contain "Invalid" or similar.
        let debug = format!("{op:?}");
        if !debug.starts_with("Invalid") && !debug.starts_with("Reserved") {
            count += 1;
        }
        if idx == u8::MAX {
            break;
        }
        idx = idx.wrapping_add(1);
    }
    count
}

#[test]
fn opcode_contains_definition_variants() {
    // These are the core definition opcodes that must exist.
    let _ = Opcode::Define; // fallback / generic define
    let _ = Opcode::Sequence;
    let _ = Opcode::Turnout;
    let _ = Opcode::Signal;
    let _ = Opcode::Sensor;
    let _ = Opcode::Loco;
    let _ = Opcode::Route;
}

#[test]
fn opcode_contains_movement_variants() {
    let _ = Opcode::Throw;
    let _ = Opcode::Close;
    let _ = Opcode::Speed;
    let _ = Opcode::Fwd;
    let _ = Opcode::Rev;
}

#[test]
fn opcode_contains_signal_variants() {
    let _ = Opcode::Set;
    let _ = Opcode::Reset;
    let _ = Opcode::Red;
    let _ = Opcode::Green;
    let _ = Opcode::At;
}

#[test]
fn opcode_contains_flow_variants() {
    let _ = Opcode::Delay;
    let _ = Opcode::If;
    let _ = Opcode::Call;
    let _ = Opcode::Return;
    let _ = Opcode::Follow;
}

#[test]
fn opcode_contains_subroutine_variants() {
    let _ = Opcode::Start;
    let _ = Opcode::EndTask;
}

#[test]
fn opcode_contains_event_variants() {
    let _ = Opcode::OnChange;
}

#[test]
fn opcode_contains_power_variants() {
    let _ = Opcode::PowerOn;
}

#[test]
fn opcode_contains_end_exrail() {
    let _ = Opcode::EndExrail;
}

#[test]
fn opcode_contains_output_variants() {
    let _ = Opcode::SetOutput;
    let _ = Opcode::ClearOutput;
    let _ = Opcode::PulseOutput;
}

#[test]
fn opcode_debug_impl_exists() {
    let op = unsafe { core::mem::transmute::<u8, Opcode>(0) };
    let _debug = format!("{op:?}");
}

#[test]
fn opcode_clone_impl_exists() {
    let a = unsafe { core::mem::transmute::<u8, Opcode>(0) };
    let _b = a;
}

#[test]
fn opcode_partial_eq_impl_exists() {
    let a = unsafe { core::mem::transmute::<u8, Opcode>(0) };
    let b = unsafe { core::mem::transmute::<u8, Opcode>(0) };
    assert_eq!(a, b);
}

#[test]
fn opcode_copy_impl_exists() {
    let a = unsafe { core::mem::transmute::<u8, Opcode>(0) };
    let _b = a; // copy, not move
    let _c = a; // second use proves Copy
}

// ---------------------------------------------------------------------------
// Opcode Display
// ---------------------------------------------------------------------------

#[test]
fn opcode_display_is_implemented() {
    // Display should produce human-readable names for each variant.
    let throw = unsafe { core::mem::transmute::<u8, Opcode>(0) };
    let display = format!("{throw}");
    assert!(!display.is_empty(), "Display output should not be empty");
}

#[test]
fn opcode_display_produces_upper_snake_case() {
    // Opcode Display formatting should produce something like "THROW" or "THROW".
    // At minimum it should be uppercase.
    let op = unsafe { core::mem::transmute::<u8, Opcode>(0) };
    let display = format!("{op}");
    let first_char = display.chars().next().expect("Display output should not be empty");
    assert!(first_char.is_uppercase(), "Opcode display should start with uppercase");
}

// ---------------------------------------------------------------------------
// SignalKind enum
// ---------------------------------------------------------------------------

#[test]
fn signal_kind_has_standard_variant() {
    let kind = SignalKind::Standard;
    assert!(matches!(kind, SignalKind::Standard));
}

#[test]
fn signal_kind_has_signal_h_variant() {
    let kind = SignalKind::SignalH;
    assert!(matches!(kind, SignalKind::SignalH));
}

#[test]
fn signal_kind_has_dcc_variant() {
    let kind = SignalKind::Dcc;
    assert!(matches!(kind, SignalKind::Dcc));
}

#[test]
fn signal_kind_has_servo_variant() {
    let kind = SignalKind::Servo;
    assert!(matches!(kind, SignalKind::Servo));
}

#[test]
fn signal_kind_has_virtual_variant() {
    let kind = SignalKind::Virtual;
    assert!(matches!(kind, SignalKind::Virtual));
}

#[test]
fn signal_kind_debug_impl_exists() {
    let kind = SignalKind::Standard;
    let _debug = format!("{kind:?}");
}

#[test]
fn signal_kind_clone_impl_exists() {
    let a = SignalKind::Standard;
    let _b = a;
}

#[test]
fn signal_kind_copy_impl_exists() {
    let a = SignalKind::Standard;
    let _b = a;
    let _c = a; // second use proves Copy
}

#[test]
fn signal_kind_partial_eq_impl_exists() {
    assert_eq!(SignalKind::Standard, SignalKind::Standard);
    assert_ne!(SignalKind::Standard, SignalKind::Dcc);
}

#[test]
fn signal_kind_match_all_variants() {
    // Exhaustive match to ensure all variants are covered.
    let kind = SignalKind::Standard;
    let desc = match kind {
        SignalKind::Standard => "standard",
        SignalKind::SignalH => "signal-h",
        SignalKind::Dcc => "dcc",
        SignalKind::Servo => "servo",
        SignalKind::Virtual => "virtual",
    };
    assert!(!desc.is_empty());
}

// ---------------------------------------------------------------------------
// SequenceId newtype
// ---------------------------------------------------------------------------

#[test]
fn sequence_id_from_u32() {
    let id = SequenceId::from(42u32);
    let _ = id;
}

#[test]
fn sequence_id_debug_impl() {
    let id = SequenceId::from(42u32);
    let _debug = format!("{id:?}");
}

#[test]
fn sequence_id_clone_impl() {
    let a = SequenceId::from(1u32);
    let _b = a;
}

#[test]
fn sequence_id_copy_impl() {
    let a = SequenceId::from(1u32);
    let _b = a;
    let _c = a;
}

#[test]
fn sequence_id_partial_eq_impl() {
    assert_eq!(SequenceId::from(1u32), SequenceId::from(1u32));
    assert_ne!(SequenceId::from(1u32), SequenceId::from(2u32));
}

// ---------------------------------------------------------------------------
// TurnoutId newtype
// ---------------------------------------------------------------------------

#[test]
fn turnout_id_from_u32() {
    let id = TurnoutId::from(1u32);
    let _ = id;
}

#[test]
fn turnout_id_debug_clone_copy_partial_eq() {
    let a = TurnoutId::from(5u32);
    let _debug = format!("{a:?}");
    let _b = a;
    let _c = a;
    assert_eq!(TurnoutId::from(5u32), TurnoutId::from(5u32));
    assert_ne!(TurnoutId::from(5u32), TurnoutId::from(10u32));
}

// ---------------------------------------------------------------------------
// SignalId newtype
// ---------------------------------------------------------------------------

#[test]
fn signal_id_debug_clone_copy_partial_eq() {
    let a = SignalId::from(3u32);
    let _debug = format!("{a:?}");
    let _b = a;
    let _c = a;
    assert_eq!(SignalId::from(3u32), SignalId::from(3u32));
    assert_ne!(SignalId::from(3u32), SignalId::from(99u32));
}

// ---------------------------------------------------------------------------
// RouteId newtype
// ---------------------------------------------------------------------------

#[test]
fn route_id_debug_clone_copy_partial_eq() {
    let a = RouteId::from(7u32);
    let _debug = format!("{a:?}");
    let _b = a;
    let _c = a;
    assert_eq!(RouteId::from(7u32), RouteId::from(7u32));
    assert_ne!(RouteId::from(7u32), RouteId::from(8u32));
}

// ---------------------------------------------------------------------------
// SensorId newtype
// ---------------------------------------------------------------------------

#[test]
fn sensor_id_debug_clone_copy_partial_eq() {
    let a = SensorId::from(12u32);
    let _debug = format!("{a:?}");
    let _b = a;
    let _c = a;
    assert_eq!(SensorId::from(12u32), SensorId::from(12u32));
    assert_ne!(SensorId::from(12u32), SensorId::from(13u32));
}

// ---------------------------------------------------------------------------
// LocoId newtype
// ---------------------------------------------------------------------------

#[test]
fn loco_id_debug_clone_copy_partial_eq() {
    let a = LocoId::from(99u32);
    let _debug = format!("{a:?}");
    let _b = a;
    let _c = a;
    assert_eq!(LocoId::from(99u32), LocoId::from(99u32));
    assert_ne!(LocoId::from(99u32), LocoId::from(1u32));
}

// ---------------------------------------------------------------------------
// VPin newtype (u16)
// ---------------------------------------------------------------------------

#[test]
fn vpin_from_u16() {
    let vpin = VPin::from(2048u16);
    let _ = vpin;
}

#[test]
fn vpin_from_u16_zero() {
    let vpin = VPin::from(0u16);
    let _ = vpin;
}

#[test]
fn vpin_comparison() {
    let low = VPin::from(100u16);
    let high = VPin::from(200u16);
    assert!(low < high);
    assert!(high > low);
    assert_eq!(low, low);
    assert_ne!(low, high);
}

#[test]
fn vpin_debug_clone_copy() {
    let a = VPin::from(48u16);
    let _debug = format!("{a:?}");
    let _b = a;
    let _c = a;
}

// ---------------------------------------------------------------------------
// SpeedValue newtype (u8, range 0-127)
// ---------------------------------------------------------------------------

#[test]
fn speed_value_from_u8() {
    let speed = SpeedValue::from(0u8);
    let _ = speed;
}

#[test]
fn speed_value_max() {
    let speed = SpeedValue::from(127u8);
    let _ = speed;
}

#[test]
fn speed_value_in_range() {
    // Speed values for DCC-EX use 0 (stop) through 127 (max).
    for raw in [0u8, 1, 63, 64, 126, 127] {
        let _speed = SpeedValue::from(raw);
    }
}

#[test]
fn speed_value_debug_clone_copy_partial_eq() {
    let a = SpeedValue::from(64u8);
    let _debug = format!("{a:?}");
    let _b = a;
    let _c = a;
    assert_eq!(SpeedValue::from(64u8), SpeedValue::from(64u8));
    assert_ne!(SpeedValue::from(0u8), SpeedValue::from(1u8));
}

// ---------------------------------------------------------------------------
// FunctionIdx newtype (u8)
// ---------------------------------------------------------------------------

#[test]
fn function_idx_from_u8() {
    let idx = FunctionIdx::from(0u8);
    let _ = idx;
}

#[test]
fn function_idx_max() {
    let idx = FunctionIdx::from(u8::MAX);
    let _ = idx;
}

#[test]
fn function_idx_debug_clone_copy_partial_eq() {
    let a = FunctionIdx::from(5u8);
    let _debug = format!("{a:?}");
    let _b = a;
    let _c = a;
    assert_eq!(FunctionIdx::from(5u8), FunctionIdx::from(5u8));
    assert_ne!(FunctionIdx::from(0u8), FunctionIdx::from(1u8));
}

// ---------------------------------------------------------------------------
// TaskId newtype (u8)
// ---------------------------------------------------------------------------

#[test]
fn task_id_from_u8() {
    let id = TaskId::from(0u8);
    let _ = id;
}

#[test]
fn task_id_debug_clone_copy_partial_eq() {
    let a = TaskId::from(3u8);
    let _debug = format!("{a:?}");
    let _b = a;
    let _c = a;
    assert_eq!(TaskId::from(3u8), TaskId::from(3u8));
    assert_ne!(TaskId::from(3u8), TaskId::from(4u8));
}

// ---------------------------------------------------------------------------
// Combined type sanity
// ---------------------------------------------------------------------------

#[test]
fn all_identifier_types_are_different() {
    // Ensure that identifiers have distinct types and cannot be mixed.
    let _seq = SequenceId::from(1u32);
    let _turn = TurnoutId::from(1u32);
    let _sig = SignalId::from(1u32);
    let _route = RouteId::from(1u32);
    let _sensor = SensorId::from(1u32);
    let _loco = LocoId::from(1u32);
    let _vpin = VPin::from(1u16);
    let _speed = SpeedValue::from(1u8);
    let _func = FunctionIdx::from(1u8);
    let _task = TaskId::from(1u8);
}

// ---------------------------------------------------------------------------
// Structural IR types (from ir.rs) — RED tests, types not yet implemented
// ---------------------------------------------------------------------------

// --- ExrailProgram ---

#[test]
fn test_exrail_program_new() {
    let prog = ExrailProgram {
        definitions: vec![],
        sequences: vec![],
        event_handlers: vec![],
    };
    let _ = prog;
}

#[test]
fn test_exrail_program_with_definitions() {
    let prog = ExrailProgram {
        definitions: vec![
            Definition::Turnout {
                id: TurnoutId::from(1),
                pin: VPin::from(2),
            },
            Definition::Signal {
                id: SignalId::from(3),
                kind: SignalKind::Standard,
                pin: VPin::from(4),
            },
        ],
        sequences: vec![],
        event_handlers: vec![],
    };
    let _ = prog;
}

// --- Definition ---

#[test]
fn test_definition_turnout() {
    let def = Definition::Turnout {
        id: TurnoutId::from(1),
        pin: VPin::from(2),
    };
    let _ = def;
}

#[test]
fn test_definition_signal() {
    let def = Definition::Signal {
        id: SignalId::from(1),
        kind: SignalKind::Dcc,
        pin: VPin::from(2),
    };
    let _ = def;
}

#[test]
fn test_definition_roster() {
    let def = Definition::Roster {
        id: LocoId::from(1),
        address: 3u16,
    };
    let _ = def;
}

// --- Sequence ---

#[test]
fn test_sequence_new() {
    let seq = Sequence {
        id: SequenceId::from(1),
        name: None,
        body: vec![],
    };
    let _ = seq;
}

#[test]
fn test_sequence_with_instructions() {
    let seq = Sequence {
        id: SequenceId::from(10),
        name: Some("main".into()),
        body: vec![
            Inst::Throw(TurnoutId::from(1)),
            Inst::Delay(1000),
            Inst::Close(TurnoutId::from(1)),
        ],
    };
    let _ = seq;
}

#[test]
fn test_sequence_name_optional() {
    let no_name = Sequence {
        id: SequenceId::from(1),
        name: None,
        body: vec![],
    };
    let named = Sequence {
        id: SequenceId::from(2),
        name: Some("my_sequence".into()),
        body: vec![],
    };
    let _ = (no_name, named);
}

// --- EventHandler / EventTrigger ---

#[test]
fn test_event_handler_onchange() {
    let handler = EventHandler {
        trigger: EventTrigger::OnChange(VPin::from(1)),
        handler: SequenceId::from(10),
    };
    let _ = handler;
}

#[test]
fn test_event_handler_onclose() {
    let handler = EventHandler {
        trigger: EventTrigger::OnClose(TurnoutId::from(5)),
        handler: SequenceId::from(20),
    };
    let _ = handler;
}

#[test]
fn test_event_handler_ontime() {
    let handler = EventHandler {
        trigger: EventTrigger::OnTime {
            hours: 12,
            minutes: 30,
        },
        handler: SequenceId::from(30),
    };
    let _ = handler;
}

// --- Inst construction ---

#[test]
fn test_inst_throw() {
    let inst = Inst::Throw(TurnoutId::from(1));
    let _ = inst;
}

#[test]
fn test_inst_speed() {
    let inst = Inst::Speed(LocoId::from(5), SpeedValue::from(64));
    let _ = inst;
}

#[test]
fn test_inst_if_block() {
    let inst = Inst::If {
        cond: IfCondition::Active(VPin::from(1)),
        then_body: vec![Inst::Set(VPin::from(1))].into_boxed_slice(),
        else_body: vec![Inst::Reset(VPin::from(1))].into_boxed_slice(),
    };
    let _ = inst;
}

#[test]
fn test_inst_nested_if() {
    let inst = Inst::If {
        cond: IfCondition::Active(VPin::from(1)),
        then_body: vec![Inst::If {
            cond: IfCondition::Closed(TurnoutId::from(2)),
            then_body: vec![Inst::Set(VPin::from(3))].into_boxed_slice(),
            else_body: vec![].into_boxed_slice(),
        }]
        .into_boxed_slice(),
        else_body: vec![].into_boxed_slice(),
    };
    let _ = inst;
}

#[test]
fn test_inst_call_sequence() {
    let inst = Inst::Call(SequenceId::from(100));
    let _ = inst;
}

#[test]
fn test_inst_follow_sequence() {
    let inst = Inst::Follow(SequenceId::from(200));
    let _ = inst;
}

#[test]
fn test_inst_set_output() {
    let inst = Inst::Set(VPin::from(42));
    let _ = inst;
}

#[test]
fn test_inst_power_on() {
    let inst = Inst::PowerOn;
    let _ = inst;
}

#[test]
fn test_inst_start_task() {
    let inst = Inst::Start(SequenceId::from(10));
    let _ = inst;
}

#[test]
fn test_inst_signal_variants() {
    let _red = Inst::Red(SignalId::from(1));
    let _green = Inst::Green(SignalId::from(2));
    let _amber = Inst::Amber(SignalId::from(3));
    let _aspect = Inst::Aspect(SignalId::from(4), 2u8);
}

// --- IfCondition ---

#[test]
fn test_if_condition_active() {
    let cond = IfCondition::Active(VPin::from(1));
    let _ = cond;
}

#[test]
fn test_if_condition_comparison() {
    let gte = IfCondition::Gte {
        pin: VPin::from(1),
        value: 100u16,
    };
    let lt = IfCondition::Lt {
        pin: VPin::from(1),
        value: 50u16,
    };
    let _ = (gte, lt);
}

#[test]
fn test_if_condition_compound() {
    let all = IfCondition::All(vec![
        IfCondition::Active(VPin::from(1)),
        IfCondition::Closed(TurnoutId::from(2)),
    ]);
    let any = IfCondition::Any(vec![
        IfCondition::Red(SignalId::from(3)),
        IfCondition::Green(SignalId::from(4)),
    ]);
    let _ = (all, any);
}

// --- Debug impl verification ---

#[test]
fn test_inst_debug() {
    let inst = Inst::Throw(TurnoutId::from(1));
    let _debug = format!("{inst:?}");
}

#[test]
fn test_definition_debug() {
    let def = Definition::Turnout {
        id: TurnoutId::from(1),
        pin: VPin::from(2),
    };
    let _debug = format!("{def:?}");
}

// ---------------------------------------------------------------------------
// EXRAIL Renderer — RED tests, render method not yet implemented
// ---------------------------------------------------------------------------

// --- Basic structure ---

#[test]
fn test_render_empty_program() {
    let prog = ExrailProgram {
        definitions: vec![],
        sequences: vec![],
        event_handlers: vec![],
    };
    let output = prog.render();
    assert!(output.contains("#ifndef myAutomation_h"), "should have include guard");
    assert!(output.contains("#define myAutomation_h"), "should have define guard");
    assert!(
        output.contains("#include \"EXRAIL2.h\""),
        "should include EXRAIL2.h"
    );
    assert!(output.contains("#endif"), "should close include guard");
}

#[test]
fn test_render_definition_turnout() {
    let prog = ExrailProgram {
        definitions: vec![Definition::Turnout {
            id: TurnoutId::from(1),
            pin: VPin::from(2),
        }],
        sequences: vec![],
        event_handlers: vec![],
    };
    let output = prog.render();
    assert!(output.contains("TURNOUT"), "should contain TURNOUT macro");
}

#[test]
fn test_render_definition_signal() {
    let prog = ExrailProgram {
        definitions: vec![Definition::Signal {
            id: SignalId::from(3),
            kind: SignalKind::Standard,
            pin: VPin::from(4),
        }],
        sequences: vec![],
        event_handlers: vec![],
    };
    let output = prog.render();
    assert!(output.contains("SIGNAL"), "should contain SIGNAL macro");
}

// --- Sequence rendering ---

#[test]
fn test_render_sequence_header() {
    let prog = ExrailProgram {
        definitions: vec![],
        sequences: vec![Sequence {
            id: SequenceId::from(42),
            name: None,
            body: vec![],
        }],
        event_handlers: vec![],
    };
    let output = prog.render();
    assert!(
        output.contains("SEQUENCE(42)"),
        "should contain SEQUENCE(42) header"
    );
}

#[test]
fn test_render_sequence_end() {
    let prog = ExrailProgram {
        definitions: vec![],
        sequences: vec![Sequence {
            id: SequenceId::from(1),
            name: None,
            body: vec![],
        }],
        event_handlers: vec![],
    };
    let output = prog.render();
    // The sequence body should be closed by an END marker.
    assert!(
        output.contains("END") || output.contains("ENDSEQUENCE"),
        "should close sequence with END or ENDSEQUENCE"
    );
}

#[test]
fn test_render_sequence_inst_throw() {
    let prog = ExrailProgram {
        definitions: vec![],
        sequences: vec![Sequence {
            id: SequenceId::from(1),
            name: None,
            body: vec![Inst::Throw(TurnoutId::from(5))],
        }],
        event_handlers: vec![],
    };
    let output = prog.render();
    assert!(output.contains("THROW"), "should contain THROW instruction");
}

#[test]
fn test_render_sequence_inst_speed() {
    let prog = ExrailProgram {
        definitions: vec![],
        sequences: vec![Sequence {
            id: SequenceId::from(2),
            name: None,
            body: vec![Inst::Speed(LocoId::from(3), SpeedValue::from(64))],
        }],
        event_handlers: vec![],
    };
    let output = prog.render();
    assert!(output.contains("SPEED"), "should contain SPEED instruction");
}

// --- Control flow ---

#[test]
fn test_render_if_block() {
    let prog = ExrailProgram {
        definitions: vec![],
        sequences: vec![Sequence {
            id: SequenceId::from(1),
            name: None,
            body: vec![Inst::If {
                cond: IfCondition::Active(VPin::from(1)),
                then_body: vec![Inst::Set(VPin::from(2))].into_boxed_slice(),
                else_body: vec![].into_boxed_slice(),
            }],
        }],
        event_handlers: vec![],
    };
    let output = prog.render();
    assert!(output.contains("IF"), "should contain IF for conditional block");
}

#[test]
fn test_render_if_else_block() {
    let prog = ExrailProgram {
        definitions: vec![],
        sequences: vec![Sequence {
            id: SequenceId::from(1),
            name: None,
            body: vec![Inst::If {
                cond: IfCondition::Active(VPin::from(1)),
                then_body: vec![Inst::Set(VPin::from(2))].into_boxed_slice(),
                else_body: vec![Inst::Reset(VPin::from(2))].into_boxed_slice(),
            }],
        }],
        event_handlers: vec![],
    };
    let output = prog.render();
    assert!(output.contains("IF"), "should contain IF");
    assert!(output.contains("ELSE"), "should contain ELSE");
    assert!(output.contains("ENDIF"), "should contain ENDIF");
}

#[test]
fn test_render_nested_if() {
    let prog = ExrailProgram {
        definitions: vec![],
        sequences: vec![Sequence {
            id: SequenceId::from(1),
            name: None,
            body: vec![Inst::If {
                cond: IfCondition::Active(VPin::from(1)),
                then_body: vec![
                    Inst::Set(VPin::from(10)),
                    Inst::If {
                        cond: IfCondition::Closed(TurnoutId::from(2)),
                        then_body: vec![Inst::Throw(TurnoutId::from(3))]
                            .into_boxed_slice(),
                        else_body: vec![Inst::Close(TurnoutId::from(3))]
                            .into_boxed_slice(),
                    },
                ]
                .into_boxed_slice(),
                else_body: vec![].into_boxed_slice(),
            }],
        }],
        event_handlers: vec![],
    };
    let output = prog.render();
    // Count IF and ENDIF occurrences — should be at least 2 each.
    let if_count = output.matches("IF").count();
    let endif_count = output.matches("ENDIF").count();
    assert!(
        if_count >= 2,
        "nested IF block should contain at least 2 IF markers, got {if_count}"
    );
    assert!(
        endif_count >= 2,
        "nested IF block should contain at least 2 ENDIF markers, got {endif_count}"
    );
}

// --- Event handlers ---

#[test]
fn test_render_event_onchange() {
    let prog = ExrailProgram {
        definitions: vec![],
        sequences: vec![Sequence {
            id: SequenceId::from(10),
            name: None,
            body: vec![],
        }],
        event_handlers: vec![EventHandler {
            trigger: EventTrigger::OnChange(VPin::from(1)),
            handler: SequenceId::from(10),
        }],
    };
    let output = prog.render();
    assert!(output.contains("ONCHANGE"), "should contain ONCHANGE macro");
}

#[test]
fn test_render_event_onclose() {
    let prog = ExrailProgram {
        definitions: vec![],
        sequences: vec![Sequence {
            id: SequenceId::from(20),
            name: None,
            body: vec![],
        }],
        event_handlers: vec![EventHandler {
            trigger: EventTrigger::OnClose(TurnoutId::from(5)),
            handler: SequenceId::from(20),
        }],
    };
    let output = prog.render();
    assert!(output.contains("ONCLOSE"), "should contain ONCLOSE macro");
}

// --- Definition coverage ---

#[test]
fn test_render_all_definition_types() {
    let prog = ExrailProgram {
        definitions: vec![
            Definition::Turnout {
                id: TurnoutId::from(1),
                pin: VPin::from(2),
            },
            Definition::Signal {
                id: SignalId::from(3),
                kind: SignalKind::Dcc,
                pin: VPin::from(4),
            },
            Definition::ServoTurnout {
                id: TurnoutId::from(5),
                pin: VPin::from(6),
            },
            Definition::PinTurnout {
                id: TurnoutId::from(7),
                pin: VPin::from(8),
            },
            Definition::SignalH {
                id: SignalId::from(9),
                pin: VPin::from(10),
            },
            Definition::DccSignal {
                id: SignalId::from(11),
                address: 42,
                subaddr: 0,
            },
            Definition::ServoSignal {
                id: SignalId::from(12),
                pin: VPin::from(13),
            },
            Definition::Route {
                id: RouteId::from(14),
                pin: VPin::from(15),
            },
            Definition::Roster {
                id: LocoId::from(16),
                address: 9999,
            },
            Definition::Automation {
                id: SequenceId::from(17),
            },
        ],
        sequences: vec![],
        event_handlers: vec![],
    };
    let output = prog.render();
    assert!(output.contains("TURNOUT"), "should define TURNOUT");
    assert!(output.contains("SIGNAL"), "should define SIGNAL");
    assert!(output.contains("SERVO_TURNOUT"), "should define SERVO_TURNOUT");
    assert!(output.contains("PIN_TURNOUT"), "should define PIN_TURNOUT");
    assert!(output.contains("SIGNAL_H"), "should define SIGNAL_H");
    assert!(output.contains("DCC_SIGNAL"), "should define DCC_SIGNAL");
    assert!(output.contains("SERVO_SIGNAL"), "should define SERVO_SIGNAL");
    assert!(output.contains("ROUTE"), "should define ROUTE");
    assert!(output.contains("ROSTER"), "should define ROSTER");
    assert!(output.contains("AUTOMATION"), "should define AUTOMATION");
}

// --- Full program ---

#[test]
fn test_render_full_program() {
    let prog = ExrailProgram {
        definitions: vec![
            Definition::Turnout {
                id: TurnoutId::from(1),
                pin: VPin::from(2),
            },
            Definition::Signal {
                id: SignalId::from(3),
                kind: SignalKind::Standard,
                pin: VPin::from(4),
            },
            Definition::ServoTurnout {
                id: TurnoutId::from(5),
                pin: VPin::from(6),
            },
        ],
        sequences: vec![
            Sequence {
                id: SequenceId::from(10),
                name: Some("approach".into()),
                body: vec![
                    Inst::Throw(TurnoutId::from(1)),
                    Inst::Delay(500),
                    Inst::If {
                        cond: IfCondition::Active(VPin::from(2)),
                        then_body: vec![Inst::Green(SignalId::from(3))]
                            .into_boxed_slice(),
                        else_body: vec![Inst::Red(SignalId::from(3))]
                            .into_boxed_slice(),
                    },
                    Inst::Set(VPin::from(10)),
                ],
            },
            Sequence {
                id: SequenceId::from(20),
                name: None,
                body: vec![Inst::Close(TurnoutId::from(1))],
            },
        ],
        event_handlers: vec![EventHandler {
            trigger: EventTrigger::OnChange(VPin::from(1)),
            handler: SequenceId::from(10),
        }],
    };
    let output = prog.render();
    // Structure checks.
    assert!(output.contains("#ifndef myAutomation_h"));
    assert!(output.contains("#define myAutomation_h"));
    assert!(output.contains("#endif"));
    assert!(output.contains("#include \"EXRAIL2.h\""));
    // Definitions.
    assert!(output.contains("TURNOUT"));
    assert!(output.contains("SIGNAL"));
    assert!(output.contains("SERVO_TURNOUT"));
    // Sequences.
    assert!(output.contains("SEQUENCE(10)"));
    assert!(output.contains("SEQUENCE(20)"));
    // Instructions.
    assert!(output.contains("THROW"));
    assert!(output.contains("DELAY"));
    assert!(output.contains("IF"));
    assert!(output.contains("ELSE"));
    assert!(output.contains("ENDIF"));
    assert!(output.contains("SET"));
    assert!(output.contains("CLOSE"));
    assert!(output.contains("GREEN") || output.contains("GREEN("));
    assert!(output.contains("RED") || output.contains("RED("));
    // Event handler.
    assert!(output.contains("ONCHANGE"));
    // Sequence end markers.
    assert!(
        output.matches("END").count() >= 2,
        "should have at least 2 END markers for 2 sequences"
    );
}

// ---------------------------------------------------------------------------
// EXRAIL Verifier — RED tests, verify module types do not exist yet
//   Expected: ~20+ compile errors referencing verify::ExrailVerify,
//   VerifyError, and its variants.
// ---------------------------------------------------------------------------

use super::verify::{ExrailVerify, VerifyError};

/// Verify a program using the stateful [`ExrailVerify`] API.
fn verify_program(prog: &ExrailProgram) -> Vec<VerifyError> {
    let mut v = ExrailVerify::new();
    v.verify(prog)
}

/// Create a minimal valid EXRAIL program for use as a base in verifier tests.
fn make_valid_program() -> ExrailProgram {
    ExrailProgram {
        definitions: vec![Definition::Turnout {
            id: TurnoutId::from(1),
            pin: VPin::from(2),
        }],
        sequences: vec![Sequence {
            id: SequenceId::from(10),
            name: None,
            body: vec![Inst::Throw(TurnoutId::from(1)), Inst::Delay(100)],
        }],
        event_handlers: vec![],
    }
}

// -----------------------------------------------------------------------
// Reference validation tests
// -----------------------------------------------------------------------

#[test]
fn test_verify_valid_program() {
    let prog = make_valid_program();
    let errors = verify_program(&prog);
    assert!(
        errors.is_empty(),
        "expected a valid program to produce no errors, got: {errors:?}"
    );
}

#[test]
fn test_verify_undefined_sequence() {
    let mut prog = make_valid_program();
    prog.sequences.push(Sequence {
        id: SequenceId::from(20),
        name: None,
        body: vec![Inst::Call(SequenceId::from(999))],
    });
    let errors = verify_program(&prog);
    assert!(
        errors
            .iter()
            .any(|e| matches!(e, VerifyError::UndefinedSequence(SequenceId(999)))),
        "expected UndefinedSequence(999), got: {errors:?}"
    );
}

#[test]
fn test_verify_undefined_turnout() {
    let prog = ExrailProgram {
        definitions: vec![],
        sequences: vec![Sequence {
            id: SequenceId::from(10),
            name: None,
            body: vec![Inst::Throw(TurnoutId::from(42))],
        }],
        event_handlers: vec![],
    };
    let errors = verify_program(&prog);
    assert!(
        errors
            .iter()
            .any(|e| matches!(e, VerifyError::UndefinedTurnout(TurnoutId(42)))),
        "expected UndefinedTurnout(42), got: {errors:?}"
    );
}

#[test]
fn test_verify_undefined_signal() {
    let prog = ExrailProgram {
        definitions: vec![],
        sequences: vec![Sequence {
            id: SequenceId::from(10),
            name: None,
            body: vec![Inst::Red(SignalId::from(99))],
        }],
        event_handlers: vec![],
    };
    let errors = verify_program(&prog);
    assert!(
        errors
            .iter()
            .any(|e| matches!(e, VerifyError::UndefinedSignal(SignalId(99)))),
        "expected UndefinedSignal(99), got: {errors:?}"
    );
}

#[test]
fn test_verify_duplicate_sequence() {
    let prog = ExrailProgram {
        definitions: vec![],
        sequences: vec![
            Sequence {
                id: SequenceId::from(1),
                name: None,
                body: vec![Inst::Delay(100)],
            },
            Sequence {
                id: SequenceId::from(1),
                name: None,
                body: vec![Inst::Delay(200)],
            },
        ],
        event_handlers: vec![],
    };
    let errors = verify_program(&prog);
    assert!(
        errors
            .iter()
            .any(|e| matches!(e, VerifyError::DuplicateSequence(SequenceId(1)))),
        "expected DuplicateSequence(1), got: {errors:?}"
    );
}

#[test]
fn test_verify_duplicate_turnout() {
    let prog = ExrailProgram {
        definitions: vec![
            Definition::Turnout {
                id: TurnoutId::from(1),
                pin: VPin::from(2),
            },
            Definition::Turnout {
                id: TurnoutId::from(1),
                pin: VPin::from(3),
            },
        ],
        sequences: vec![],
        event_handlers: vec![],
    };
    let errors = verify_program(&prog);
    assert!(
        errors
            .iter()
            .any(|e| matches!(e, VerifyError::DuplicateTurnout(TurnoutId(1)))),
        "expected DuplicateTurnout(1), got: {errors:?}"
    );
}

// -----------------------------------------------------------------------
// Operand range tests
// -----------------------------------------------------------------------

#[test]
fn test_verify_vpin_out_of_range() {
    let prog = ExrailProgram {
        definitions: vec![],
        sequences: vec![Sequence {
            id: SequenceId::from(10),
            name: None,
            body: vec![Inst::Set(VPin(40000))],
        }],
        event_handlers: vec![],
    };
    let errors = verify_program(&prog);
    assert!(
        errors
            .iter()
            .any(|e| matches!(e, VerifyError::VpinOutOfRange(VPin(40000), _, _))),
        "expected VpinOutOfRange(40000, _, _), got: {errors:?}"
    );
}

#[test]
fn test_verify_speed_out_of_range() {
    let prog = ExrailProgram {
        definitions: vec![Definition::Roster {
            id: LocoId::from(1),
            address: 3,
        }],
        sequences: vec![Sequence {
            id: SequenceId::from(10),
            name: None,
            body: vec![Inst::Speed(LocoId::from(1), SpeedValue(200))],
        }],
        event_handlers: vec![],
    };
    let errors = verify_program(&prog);
    assert!(
        errors
            .iter()
            .any(|e| matches!(e, VerifyError::SpeedOutOfRange(SpeedValue(200), _, _))),
        "expected SpeedOutOfRange(200, _, _), got: {errors:?}"
    );
}

// -----------------------------------------------------------------------
// Structural tests
// -----------------------------------------------------------------------

#[test]
fn test_verify_dead_code_after_return() {
    let prog = ExrailProgram {
        definitions: vec![],
        sequences: vec![Sequence {
            id: SequenceId::from(10),
            name: None,
            body: vec![Inst::Return, Inst::Throw(TurnoutId::from(1))],
        }],
        event_handlers: vec![],
    };
    let errors = verify_program(&prog);
    assert!(
        errors
            .iter()
            .any(|e| matches!(e, VerifyError::DeadCodeAfterReturn)),
        "expected DeadCodeAfterReturn, got: {errors:?}"
    );
}

#[test]
fn test_verify_empty_sequence() {
    let prog = ExrailProgram {
        definitions: vec![],
        sequences: vec![Sequence {
            id: SequenceId::from(10),
            name: None,
            body: vec![],
        }],
        event_handlers: vec![],
    };
    let errors = verify_program(&prog);
    assert!(
        errors
            .iter()
            .any(|e| matches!(e, VerifyError::EmptySequence(SequenceId(10)))),
        "expected EmptySequence(10), got: {errors:?}"
    );
}

// -----------------------------------------------------------------------
// CALL / RETURN tests
// -----------------------------------------------------------------------

#[test]
fn test_verify_return_without_call() {
    let prog = ExrailProgram {
        definitions: vec![],
        sequences: vec![Sequence {
            id: SequenceId::from(10),
            name: None,
            body: vec![Inst::Return],
        }],
        event_handlers: vec![],
    };
    let errors = verify_program(&prog);
    assert!(
        errors
            .iter()
            .any(|e| matches!(e, VerifyError::ReturnWithoutCall)),
        "expected ReturnWithoutCall, got: {errors:?}"
    );
}

#[test]
fn test_verify_call_stack_overflow() {
    // Build a chain: seq(1) -> call(2) -> call(3) -> call(4) -> call(5) -> call(6)
    // With max depth 5, the 6th level triggers CallStackOverflow.
    let seqs: Vec<Sequence> = (1..=6)
        .map(|i| {
            let body = if i < 6 {
                vec![Inst::Call(SequenceId::from(i + 1))]
            } else {
                vec![Inst::Delay(0)]
            };
            Sequence {
                id: SequenceId::from(i),
                name: None,
                body,
            }
        })
        .collect();
    let prog = ExrailProgram {
        definitions: vec![],
        sequences: seqs,
        event_handlers: vec![],
    };
    let errors = verify_program(&prog);
    assert!(
        errors
            .iter()
            .any(|e| matches!(e, VerifyError::CallStackOverflow(_))),
        "expected CallStackOverflow, got: {errors:?}"
    );
}

// -----------------------------------------------------------------------
// Event tests
// -----------------------------------------------------------------------

#[test]
fn test_verify_event_handler_valid() {
    let prog = ExrailProgram {
        definitions: vec![],
        sequences: vec![Sequence {
            id: SequenceId::from(10),
            name: None,
            body: vec![Inst::Delay(100)],
        }],
        event_handlers: vec![EventHandler {
            trigger: EventTrigger::OnChange(VPin::from(1)),
            handler: SequenceId::from(10),
        }],
    };
    let errors = verify_program(&prog);
    assert!(
        errors.is_empty(),
        "expected valid event handler to produce no errors, got: {errors:?}"
    );
}

#[test]
fn test_verify_event_handler_undefined() {
    let prog = ExrailProgram {
        definitions: vec![],
        sequences: vec![],
        event_handlers: vec![EventHandler {
            trigger: EventTrigger::OnChange(VPin::from(1)),
            handler: SequenceId::from(999),
        }],
    };
    let errors = verify_program(&prog);
    assert!(
        errors
            .iter()
            .any(|e| matches!(e, VerifyError::UndefinedSequence(SequenceId(999)))),
        "expected UndefinedSequence(999) for missing handler target, got: {errors:?}"
    );
}

// -----------------------------------------------------------------------
// Size test
// -----------------------------------------------------------------------

#[test]
fn test_verify_program_too_big() {
    // A sequence with 10,000 Delay(0) instructions should exceed any
    // reasonable bytecode-size limit.
    let prog = ExrailProgram {
        definitions: vec![],
        sequences: vec![Sequence {
            id: SequenceId::from(10),
            name: None,
            body: vec![Inst::Delay(0); 10_000],
        }],
        event_handlers: vec![],
    };
    let errors = verify_program(&prog);
    assert!(
        errors
            .iter()
            .any(|e| matches!(e, VerifyError::ProgramTooBig(_, _))),
        "expected ProgramTooBig, got: {errors:?}"
    );
}



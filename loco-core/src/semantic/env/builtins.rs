//! Built-in device types — the DEVICE_TYPES table and register_builtins().
//!
//! Defines the standard set of device types (turnout, signal, sensor, loco, roster)
//! that every Rail program can use. The `register_builtins` method installs these
//! types plus an implicit loco into each module's namespace before user
//! declarations are processed.

use std::iter;

use lasso::Spur;
use smolvec::SmolVec;

use crate::{
    codegen::hw::PinKind,
    core::id::Id,
    parser::ast::Visibility,
    semantic::check::module_tree::ModuleKind,
    semantic::ir::ty::{DeviceDef, DeviceKind, Field, Param, ProcDef, ProcKind, Ty},
    shared::interner,
};

use super::Env;

/// Method set shared by every turnout-like device kind (plain pin-based,
/// servo, DCC-address, and virtual) — they only differ in their fields and
/// `DeviceKind`, never in what a caller can do with one.
const TURNOUT_METHODS: &[(&str, &[(&str, Ty)])] = &[
    ("throw", &[]),
    ("close", &[]),
    ("is_closed", &[]),
    ("is_thrown", &[]),
];

/// Method set shared by every signal-like device kind (plain 3-pin, DCC-address,
/// and servo) — same rationale as `TURNOUT_METHODS`.
const SIGNAL_METHODS: &[(&str, &[(&str, Ty)])] = &[
    ("red", &[]),
    ("green", &[]),
    ("amber", &[]),
    ("is_red", &[]),
    ("is_green", &[]),
    ("is_amber", &[]),
];

/// Each built-in device entry:
/// (type_name, kind, [(field_name, field_ty)], [(method_name, [(param_name, param_ty)])])
const DEVICE_TYPES: &[(
    &str,
    DeviceKind,
    &[(&str, Ty)],
    &[(&str, &[(&str, Ty)])],
    &[Option<PinKind>],
)] = &[
    (
        "turnout",
        DeviceKind::Turnout,
        &[("pin", Ty::Pin)],
        TURNOUT_METHODS,
        &[Some(PinKind::DigitalOut)],
    ),
    (
        "servo_turnout",
        DeviceKind::ServoTurnout,
        &[
            ("pin", Ty::Pin),
            ("active", Ty::Int),
            ("inactive", Ty::Int),
            ("profile", Ty::String),
        ],
        TURNOUT_METHODS,
        &[Some(PinKind::PWM), None, None, None],
    ),
    (
        "dcc_turnout",
        DeviceKind::DccTurnout,
        &[("addr", Ty::Int), ("subaddr", Ty::Int)],
        TURNOUT_METHODS,
        &[None, None],
    ),
    (
        "virtual_turnout",
        DeviceKind::VirtualTurnout,
        &[],
        TURNOUT_METHODS,
        &[],
    ),
    (
        "signal",
        DeviceKind::Signal,
        &[
            ("red_pin", Ty::Pin),
            ("amber_pin", Ty::Pin),
            ("green_pin", Ty::Pin),
        ],
        // Not `SIGNAL_METHODS` — `signal` alone (not `dcc_signal`/
        // `servo_signal`, which share `SIGNAL_METHODS`) has 3 real raw
        // output pins, so it alone can support blink/fade (raw-VPIN
        // effects, bypassing the SIGNAL macro's own red/amber/green
        // semantics) and a blocking wait-for-red.
        &[
            ("red", &[]),
            ("green", &[]),
            ("amber", &[]),
            ("is_red", &[]),
            ("is_green", &[]),
            ("is_amber", &[]),
            ("wait_red", &[]),
            ("blink_red", &[("on_ms", Ty::Int), ("off_ms", Ty::Int)]),
            ("blink_amber", &[("on_ms", Ty::Int), ("off_ms", Ty::Int)]),
            ("blink_green", &[("on_ms", Ty::Int), ("off_ms", Ty::Int)]),
            ("fade_red", &[("value", Ty::Int), ("ms", Ty::Int)]),
            ("fade_amber", &[("value", Ty::Int), ("ms", Ty::Int)]),
            ("fade_green", &[("value", Ty::Int), ("ms", Ty::Int)]),
        ],
        &[
            Some(PinKind::DigitalOut),
            Some(PinKind::DigitalOut),
            Some(PinKind::DigitalOut),
        ],
    ),
    (
        "dcc_signal",
        DeviceKind::DccSignal,
        &[("addr", Ty::Int), ("subaddr", Ty::Int)],
        SIGNAL_METHODS,
        &[None, None],
    ),
    (
        "servo_signal",
        DeviceKind::ServoSignal,
        &[
            ("pin", Ty::Pin),
            ("red", Ty::Int),
            ("amber", Ty::Int),
            ("green", Ty::Int),
        ],
        SIGNAL_METHODS,
        &[Some(PinKind::PWM), None, None, None],
    ),
    (
        "sensor",
        DeviceKind::Sensor,
        &[("pin", Ty::Pin)],
        &[
            ("wait", &[]),
            ("is_active", &[]),
            ("at", &[]),
            ("after", &[("ms", Ty::Int)]),
            ("latch", &[]),
            ("unlatch", &[]),
            ("wait_gte", &[("value", Ty::Int)]),
            ("wait_lt", &[("value", Ty::Int)]),
            ("wait_timeout", &[("ms", Ty::Int)]),
        ],
        &[Some(PinKind::DigitalIn)],
    ),
    (
        "loco",
        DeviceKind::Loco,
        &[("addr", Ty::Int)],
        &[
            ("forward", &[("speed", Ty::Int)]),
            ("reverse", &[("speed", Ty::Int)]),
            ("stop", &[]),
            ("set_speed", &[("speed", Ty::Int)]),
            ("function_on", &[("n", Ty::Int)]),
            ("function_off", &[("n", Ty::Int)]),
        ],
        &[None],
    ),
    ("roster", DeviceKind::Roster, &[], &[], &[]),
    (
        "pin",
        DeviceKind::GenericPin,
        &[("pin", Ty::Pin)],
        &[
            ("set", &[]),
            ("reset", &[]),
            ("blink", &[("on_ms", Ty::Int), ("off_ms", Ty::Int)]),
            ("fade", &[("value", Ty::Int), ("ms", Ty::Int)]),
            (
                "servo",
                &[
                    ("position", Ty::Int),
                    ("profile", Ty::String),
                    ("duration", Ty::Int),
                ],
            ),
            ("latch", &[]),
            ("unlatch", &[]),
        ],
        &[Some(PinKind::DigitalOut)],
    ),
];

/// Builtin free (non-device) functions: (proc_name, [(param_name, param_ty)]).
/// Registered as ordinary global procs in every module's `procs` namespace
/// (unlike `DEVICE_TYPES`, which goes into the `types` namespace) — see
/// `semantic/ir/free_intrinsic.rs` for how `HirBuilder` recognizes a call to
/// one of these names and lowers it to a `FreeIntrinsicCall` instead of an
/// ordinary proc `Call`.
const FREE_INTRINSICS: &[(&str, &[(&str, Ty)])] = &[
    ("delay", &[("ms", Ty::Int)]),
    ("delay_mins", &[("mins", Ty::Int)]),
    ("delay_random", &[("min_ms", Ty::Int), ("max_ms", Ty::Int)]),
    ("poweron", &[]),
    ("poweroff", &[]),
    ("join", &[]),
    ("unjoin", &[]),
    ("read_loco", &[]),
    ("print", &[("msg", Ty::String)]),
    ("serial", &[("msg", Ty::String)]),
    ("set_loco", &[("addr", Ty::Int)]),
];

impl<'prog> Env<'prog> {
    /// Register built-in device types (Turnout, Signal, Sensor, Loco, Roster)
    /// into every module's namespace before user declarations are processed.
    ///
    /// For each device type:
    /// - Allocates a `DeviceDef` in `DefStore`
    /// - Creates `ProcDef` entries for all device methods and stores them in `DeviceDef.methods`
    /// - Registers the type name (e.g. `turnout`) in each module's `types` namespace
    ///
    /// No constructor procs or method procs are registered in the `procs` namespace —
    /// methods are resolved via `DeviceDef.methods` lookup at type-check time.
    ///
    /// This must be called before `declare()` so that user code can reference
    /// device type names in type annotations.
    pub fn register_builtins(&mut self) {
        let implicit_id = self.store.allocate_device();
        let implicit_methods: [(&str, &[(&str, Ty)]); 6] = [
            ("forward", &[("speed", Ty::Int)]),
            ("reverse", &[("speed", Ty::Int)]),
            ("stop", &[]),
            ("set_speed", &[("speed", Ty::Int)]),
            ("function_on", &[("n", Ty::Int)]),
            ("function_off", &[("n", Ty::Int)]),
        ];
        let method_defs: SmolVec<(Spur, Id<ProcDef>)> = implicit_methods
            .iter()
            .map(|(method_name, params)| {
                let proc = ProcDef {
                    kind: ProcKind::Proc,
                    name: interner::intern(method_name),
                    params: iter::once(Param(interner::intern("self"), Ty::Device(implicit_id)))
                        .chain(params.iter().map(|(param_name, param_ty)| {
                            Param(interner::intern(param_name), *param_ty)
                        }))
                        .collect(),
                    param_ids: SmolVec::new(),
                    ret: Some(Ty::Unit),
                };
                (interner::intern(method_name), self.store.insert_proc(proc))
            })
            .collect();
        let implicit_def = DeviceDef {
            kind: DeviceKind::ImplicitLoco,
            fields: SmolVec::new(),
            methods: method_defs,
            pin_requirements: Vec::new(),
        };
        self.store.define_device(&implicit_id, implicit_def);
        self.implicit_loco = Some(implicit_id);

        for (_, module) in self.modules.iter_mut() {
            let ModuleKind::File(module) = module else {
                continue;
            };

            for (type_name, kind, fields, methods, pin_reqs) in DEVICE_TYPES {
                let name = interner::intern(type_name);

                let id = self.store.allocate_device();

                let method_defs: SmolVec<(Spur, Id<ProcDef>)> = methods
                    .iter()
                    .map(|(method_name, params)| {
                        let is_condition = matches!(
                            *method_name,
                            "is_red"
                                | "is_green"
                                | "is_amber"
                                | "is_closed"
                                | "is_thrown"
                                | "is_active"
                        );
                        let proc = ProcDef {
                            kind: ProcKind::Proc,
                            name: interner::intern(method_name),
                            params: iter::once(Param(interner::intern("self"), Ty::Device(id)))
                                .chain(params.iter().map(|(param_name, param_ty)| {
                                    Param(interner::intern(param_name), *param_ty)
                                }))
                                .collect(),
                            param_ids: SmolVec::new(),
                            ret: Some(if is_condition {
                                Ty::Condition
                            } else {
                                Ty::Unit
                            }),
                        };
                        (interner::intern(method_name), self.store.insert_proc(proc))
                    })
                    .collect();

                let def = DeviceDef {
                    kind: *kind,
                    fields: fields
                        .iter()
                        .map(|(field_name, field_ty)| {
                            Field(interner::intern(field_name), *field_ty)
                        })
                        .collect(),
                    methods: method_defs,
                    pin_requirements: pin_reqs.to_vec(),
                };
                self.store.define_device(&id, def);

                module.namespace.insert_type(name, Ty::Device(id));
            }

            for (proc_name, params) in FREE_INTRINSICS {
                let proc = ProcDef {
                    kind: ProcKind::Proc,
                    name: interner::intern(proc_name),
                    params: params
                        .iter()
                        .map(|(param_name, param_ty)| Param(interner::intern(param_name), *param_ty))
                        .collect(),
                    param_ids: SmolVec::new(),
                    ret: Some(Ty::Unit),
                };
                let id = self.store.insert_proc(proc);
                module
                    .namespace
                    .insert_proc(interner::intern(proc_name), id, Visibility::Public);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::id_vec::IdVec;
    use crate::semantic::check::module_tree::{FileModule, ModuleKind};
    use crate::semantic::check::store::DefStore;
    use crate::semantic::ir::ty::DeviceKind;

    /// §3.4 regression: every method name declared in `DEVICE_TYPES` must
    /// have a matching `DeviceMethod::from_name` arm — a name present in
    /// one table but not the other is silently dropped by
    /// `infer_method_call` (no error) and only surfaces later as a panic
    /// in `HirBuilder::build_expr_kind`. This test is the consistency
    /// check that catches the mismatch immediately instead.
    #[test]
    fn every_device_type_method_name_has_a_device_method() {
        use crate::semantic::ir::ty::DeviceMethod;
        for (type_name, _kind, _fields, methods, _pin_reqs) in DEVICE_TYPES {
            for (method_name, _params) in *methods {
                assert!(
                    DeviceMethod::from_name(method_name).is_some(),
                    "DEVICE_TYPES has method `{method_name}` on `{type_name}` with no \
                     matching DeviceMethod::from_name arm in semantic/ir/ty.rs — \
                     infer_method_call will silently drop it and builder.rs will \
                     later panic",
                );
            }
        }
    }

    // Deliberately no reverse-direction test (from_name -> DEVICE_TYPES):
    // DeviceMethod's match arms aren't enumerable without either a crate
    // dependency (strum) or a third hand-maintained name list, which would
    // just reintroduce the exact "two lists must stay in sync by hand"
    // risk this test exists to close. The forward direction above is the
    // one that actually causes the silent-drop-then-panic bug; the reverse
    // direction is at worst dead code, not a crash risk.

    #[test]
    fn device_type_table_has_eleven_entries() {
        assert_eq!(DEVICE_TYPES.len(), 11);
        assert_eq!(DEVICE_TYPES[0].0, "turnout");
        assert_eq!(DEVICE_TYPES[1].0, "servo_turnout");
        assert_eq!(DEVICE_TYPES[2].0, "dcc_turnout");
        assert_eq!(DEVICE_TYPES[3].0, "virtual_turnout");
        assert_eq!(DEVICE_TYPES[4].0, "signal");
        assert_eq!(DEVICE_TYPES[5].0, "dcc_signal");
        assert_eq!(DEVICE_TYPES[6].0, "servo_signal");
        assert_eq!(DEVICE_TYPES[7].0, "sensor");
        assert_eq!(DEVICE_TYPES[8].0, "loco");
        assert_eq!(DEVICE_TYPES[9].0, "roster");
        assert_eq!(DEVICE_TYPES[10].0, "pin");
    }

    #[test]
    fn pin_has_seven_methods() {
        let entry = &DEVICE_TYPES[10];
        assert_eq!(entry.1, DeviceKind::GenericPin);
        assert_eq!(entry.3.len(), 7);
        assert_eq!(entry.3[0].0, "set");
        assert_eq!(entry.3[1].0, "reset");
        assert_eq!(entry.3[2].0, "blink");
        assert_eq!(entry.3[3].0, "fade");
        assert_eq!(entry.3[4].0, "servo");
        assert_eq!(entry.3[5].0, "latch");
        assert_eq!(entry.3[6].0, "unlatch");
    }

    #[test]
    fn turnout_has_four_methods() {
        let entry = &DEVICE_TYPES[0];
        assert_eq!(entry.1, DeviceKind::Turnout);
        assert_eq!(entry.3.len(), 4);
        assert_eq!(entry.3[0].0, "throw");
        assert_eq!(entry.3[1].0, "close");
        assert_eq!(entry.3[2].0, "is_closed");
        assert_eq!(entry.3[3].0, "is_thrown");
    }

    #[test]
    fn servo_turnout_has_pwm_pin_and_four_methods() {
        let entry = &DEVICE_TYPES[1];
        assert_eq!(entry.1, DeviceKind::ServoTurnout);
        assert_eq!(entry.2, &[("pin", Ty::Pin), ("active", Ty::Int), ("inactive", Ty::Int), ("profile", Ty::String)]);
        assert_eq!(entry.3.len(), 4);
        assert_eq!(entry.4, &[Some(PinKind::PWM), None, None, None]);
    }

    #[test]
    fn dcc_turnout_has_no_pin_fields() {
        let entry = &DEVICE_TYPES[2];
        assert_eq!(entry.1, DeviceKind::DccTurnout);
        assert_eq!(entry.2, &[("addr", Ty::Int), ("subaddr", Ty::Int)]);
        assert_eq!(entry.4, &[None, None]);
    }

    #[test]
    fn virtual_turnout_has_no_fields() {
        let entry = &DEVICE_TYPES[3];
        assert_eq!(entry.1, DeviceKind::VirtualTurnout);
        assert!(entry.2.is_empty());
        assert!(entry.4.is_empty());
    }

    #[test]
    fn signal_has_thirteen_methods() {
        let entry = &DEVICE_TYPES[4];
        assert_eq!(entry.1, DeviceKind::Signal);
        assert_eq!(entry.3.len(), 13);
        assert_eq!(entry.3[0].0, "red");
        assert_eq!(entry.3[1].0, "green");
        assert_eq!(entry.3[2].0, "amber");
        assert_eq!(entry.3[3].0, "is_red");
        assert_eq!(entry.3[4].0, "is_green");
        assert_eq!(entry.3[5].0, "is_amber");
        assert_eq!(entry.3[6].0, "wait_red");
        assert_eq!(entry.3[7].0, "blink_red");
        assert_eq!(entry.3[8].0, "blink_amber");
        assert_eq!(entry.3[9].0, "blink_green");
        assert_eq!(entry.3[10].0, "fade_red");
        assert_eq!(entry.3[11].0, "fade_amber");
        assert_eq!(entry.3[12].0, "fade_green");
    }

    #[test]
    fn dcc_signal_has_no_pin_fields() {
        let entry = &DEVICE_TYPES[5];
        assert_eq!(entry.1, DeviceKind::DccSignal);
        assert_eq!(entry.2, &[("addr", Ty::Int), ("subaddr", Ty::Int)]);
        assert_eq!(entry.4, &[None, None]);
    }

    #[test]
    fn servo_signal_has_pwm_pin_and_six_methods() {
        let entry = &DEVICE_TYPES[6];
        assert_eq!(entry.1, DeviceKind::ServoSignal);
        assert_eq!(entry.2, &[("pin", Ty::Pin), ("red", Ty::Int), ("amber", Ty::Int), ("green", Ty::Int)]);
        assert_eq!(entry.3.len(), 6);
        assert_eq!(entry.4, &[Some(PinKind::PWM), None, None, None]);
    }

    #[test]
    fn sensor_has_nine_methods() {
        let entry = &DEVICE_TYPES[7];
        assert_eq!(entry.1, DeviceKind::Sensor);
        assert_eq!(entry.3.len(), 9);
        assert_eq!(entry.3[0].0, "wait");
        assert_eq!(entry.3[1].0, "is_active");
        assert_eq!(entry.3[2].0, "at");
        assert_eq!(entry.3[3].0, "after");
        assert_eq!(entry.3[4].0, "latch");
        assert_eq!(entry.3[5].0, "unlatch");
        assert_eq!(entry.3[6].0, "wait_gte");
        assert_eq!(entry.3[7].0, "wait_lt");
        assert_eq!(entry.3[8].0, "wait_timeout");
    }

    #[test]
    fn loco_has_six_methods() {
        let entry = &DEVICE_TYPES[8];
        assert_eq!(entry.1, DeviceKind::Loco);
        assert_eq!(entry.3.len(), 6);
        assert_eq!(entry.3[0].0, "forward");
        assert_eq!(entry.3[1].0, "reverse");
        assert_eq!(entry.3[2].0, "stop");
        assert_eq!(entry.3[3].0, "set_speed");
        assert_eq!(entry.3[4].0, "function_on");
        assert_eq!(entry.3[5].0, "function_off");
    }

    #[test]
    fn roster_has_no_methods() {
        let entry = &DEVICE_TYPES[9];
        assert_eq!(entry.1, DeviceKind::Roster);
        assert!(entry.3.is_empty());
    }

    #[test]
    fn register_builtins_does_not_crash_with_empty_env() {
        use bumpalo::Bump;
        let arena = Bump::new();
        let mut env = Env {
            modules: IdVec::new(),
            root_id: IdVec::<ModuleKind>::new().allocate(),
            store: DefStore::new(),
            arena: &arena,
            implicit_loco: None,
        };
        env.register_builtins();
    }

    #[test]
    fn register_builtins_registers_type_names_in_namespace() {
        use bumpalo::Bump;
        use std::collections::HashMap;
        use std::path::PathBuf;

        use crate::parser::ast::Program;
        use crate::semantic::check::namespace::Namespace;

        let arena = Bump::new();

        // Build a minimal empty program
        let items: &[crate::parser::ast::ProgramItem] = &[];
        let program = arena.alloc(Program { items });

        let mut modules = IdVec::new();
        let file_id = modules.insert(ModuleKind::File(FileModule {
            program,
            namespace: Namespace::with_builtins(),
            rel_path: PathBuf::from("test.rail"),
            file: crate::shared::interner::intern("test.rail"),
            source: String::new(),
            binds: HashMap::new(),
            proc_refs: HashMap::new(),
            startup_proc: None,
            event_handlers: HashMap::new(),
            duplicate_items: std::collections::HashSet::new(),
        }));

        let store = DefStore::new();

        let mut env = Env {
            modules,
            root_id: file_id,
            store,
            arena: &arena,
            implicit_loco: None,
        };

        env.register_builtins();

        // Verify every device type is registered in the namespace
        let first_module: &FileModule = match &env.modules[file_id] {
            ModuleKind::File(m) => m,
            _ => unreachable!(),
        };
        for (type_name, _kind, _fields, _methods, _pin_reqs) in DEVICE_TYPES {
            let spur = interner::intern(type_name);
            assert!(
                first_module.namespace.lookup_type(spur).is_some(),
                "device type `{type_name}` should be registered in namespace"
            );
        }

        // Verify methods are NOT in proc namespace
        let no_proc_names = ["throw", "close", "red", "green", "amber", "forward", "wait"];
        for name in &no_proc_names {
            let spur = interner::intern(name);
            assert!(
                first_module.namespace.lookup_proc(spur).is_none(),
                "method `{name}` should NOT be in proc namespace"
            );
        }
    }
}

use std::collections::HashMap;

use crate::recode::{hir::{HirProc, Value}, id_vec::Id, ty::ProcDef};

pub struct MonoKey(Id<ProcDef>, Vec<Value>);

pub struct MonoCtx {
    pub monoed: HashMap<MonoKey, Id<ProcDef>>,
}

fn specialize(mono_ctx: &mut MonoCtx, proc: HirProc) {
}
//! Event handler lowering — resolves an `on <condition> { body }`
//! declaration's trigger to a real `EventTrigger` and its body to an
//! `ExrailBlock`.

use crate::codegen::ir::{EventTrigger, ExrailItem};
use crate::core::id::Id;
use crate::core::id_vec::IdVec;
use crate::error::{LowerError, LowerErrorKind};
use crate::semantic::ir::program::HirExpr;

use super::ctx::{DeviceCondition, LowerCtx};

impl<'a> LowerCtx<'a> {
    /// Lower every event handler to an `ExrailItem::EventHandler`.
    pub fn lower_event_handlers(&mut self) -> Vec<ExrailItem> {
        let mut items = Vec::new();
        for handler in self.program.event_handlers.clone() {
            let Some(hir_proc) = self.program.proc_bodies.get(handler.proc_id) else {
                continue;
            };
            let Some(trigger) = self.resolve_event_trigger(&hir_proc.body.exprs, handler.condition)
            else {
                self.errors.push(
                    LowerError::new(LowerErrorKind::UnlowerableExpression, hir_proc.body.exprs[handler.condition].span)
                        .with_note("event trigger must be a device condition method call (e.g. signal.is_red())"),
                );
                continue;
            };
            let block = self.lower_block(&hir_proc.body);
            items.push(ExrailItem::EventHandler { trigger, block });
        }
        items
    }

    /// Thin wrapper over `LowerCtx::resolve_device_condition` (defined
    /// alongside `if`-condition resolution in `codegen/lower/expr.rs`) —
    /// no duplicated device-id-extraction logic between the two trigger
    /// forms.
    fn resolve_event_trigger(
        &mut self,
        exprs: &IdVec<HirExpr>,
        cond: Id<HirExpr>,
    ) -> Option<EventTrigger> {
        Some(match self.resolve_device_condition(exprs, cond)? {
            DeviceCondition::Red(signal_id) => EventTrigger::OnRed { signal_id },
            DeviceCondition::Amber(signal_id) => EventTrigger::OnAmber { signal_id },
            DeviceCondition::Green(signal_id) => EventTrigger::OnGreen { signal_id },
            DeviceCondition::Closed(turnout_id) => EventTrigger::OnClose { turnout_id },
            DeviceCondition::Thrown(turnout_id) => EventTrigger::OnThrow { turnout_id },
            DeviceCondition::Active(vpin) => EventTrigger::OnSensor { vpin },
        })
    }
}

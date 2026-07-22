//! Sequence lowering — converts procedures to EXRAIL SEQUENCE/ROUTE/AUTOMATION blocks.
use crate::codegen::ir::*;
use crate::codegen::types::*;
use crate::error::{LowerError, LowerErrorKind};
use crate::semantic::ir::ty::ProcKind;
use crate::shared::interner;

use super::ctx::LowerCtx;

impl<'a> LowerCtx<'a> {
    /// Lower all procedure bodies to ExrailSequences.
    ///
    /// Startup proc is handled separately. Each proc gets a sequential
    /// SequenceId. The proc_seq_map is populated for CALL resolution.
    pub fn lower_all_procs(&mut self) -> Vec<ExrailItem> {
        let mut sequences = Vec::new();
        let proc_ids: Vec<_> = self.program.proc_bodies.keys().collect();
        for proc_id in proc_ids {
            // Skip startup proc — handled separately
            if Some(proc_id) == self.program.startup_proc {
                continue;
            }
            // Skip event handler procs — handled separately by
            // `lower_event_handlers`, since their body isn't a numbered
            // sequence but an `ON*` handler block.
            if self
                .program
                .event_handlers
                .iter()
                .any(|h| h.proc_id == proc_id)
            {
                continue;
            }
            let Some(hir_proc) = self.program.proc_bodies.get(proc_id) else {
                continue;
            };
            let Some(seq_id) = self.allocate_seq_id() else {
                self.errors.push(LowerError::new(
                    LowerErrorKind::SequenceIdOverflow,
                    crate::shared::span::dummy_span(0..0),
                ));
                continue;
            };
            let block = self.lower_block(&hir_proc.body);
            let proc_def = self.program.store.proc(proc_id);
            let name = interner::resolve(proc_def.name);
            self.proc_seq_map.insert(proc_id, seq_id);
            let seq = match hir_proc.kind {
                ProcKind::Proc => ExrailSequence::Sequence { id: seq_id, block },
                ProcKind::Route => ExrailSequence::Route {
                    id: seq_id,
                    description: Some(name.to_string()),
                    block,
                },
                ProcKind::Automation => ExrailSequence::Automation {
                    id: seq_id,
                    description: Some(name.to_string()),
                    block,
                },
            };
            sequences.push(ExrailItem::Sequence(seq));
        }
        sequences
    }

    /// Lower the startup block to SEQUENCE(0).
    pub fn lower_startup(&mut self) -> Option<ExrailItem> {
        let proc_id = self.program.startup_proc?;
        let hir_proc = self.program.proc_bodies.get(proc_id)?;
        let block = self.lower_block(&hir_proc.body);
        Some(ExrailItem::Sequence(ExrailSequence::Sequence {
            id: SequenceId::new_checked(0),
            block,
        }))
    }
}

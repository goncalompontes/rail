//! Pin allocator — assigns VPINs to board instances and, eventually, to devices.
//!
//! The allocator processes a `HardwareConfig` and produces a flat list of
//! allocated VPIN ranges per board instance, with full address conflict
//! detection.

use std::collections::HashSet;

use crate::shared::span::Span as SimpleSpan;

use super::config::{
    AddressRange, BoardInstance, BoardType, HardwareConfig, PinCapabilities, PinKind,
};
use crate::semantic::ir::ty::DeviceKind;

impl super::config::AddressRange {
    /// Return all addresses in this range, skipping any in `excluded`.
    pub fn available(&self, excluded: &HashSet<u8>) -> Vec<u8> {
        (self.start..=self.end)
            .filter(|a| !excluded.contains(a))
            .collect()
    }
}

/// A single allocated board on the I2C bus.
#[derive(Debug, Clone)]
pub struct AllocatedBoard {
    /// The board type this was allocated from.
    pub type_name: String,
    /// The I2C address assigned to this board.
    pub address: u8,
    /// Pin capabilities (inherited from the board type).
    pub pins: PinCapabilities,
    /// The VPIN offset range assigned to this board's pins.
    pub vpin_offset: u16,
}

/// Result of the allocation pass.
#[derive(Debug, Clone)]
pub struct AllocationResult {
    pub boards: Vec<AllocatedBoard>,
    pub errors: Vec<String>,
    pub next_free_vpin: u16,
    /// Per-pin allocation details (populated by passes::allocate).
    pub pins: Vec<PinAllocation>,
}

/// A single pin allocation: which board, which pin, the assigned VPIN, and the device kind.
#[derive(Debug, Clone)]
pub struct PinAllocation {
    /// Index into the allocated boards list.
    pub board_index: usize,
    /// The pin number within the board.
    pub pin: u8,
    /// The assigned VPIN.
    pub vpin: u16,
    /// The kind of device this pin is allocated to.
    pub device: DeviceKind,
    /// Path to the device in the source (e.g. qualified name segments).
    pub path: Vec<String>,
    /// Span of the device MakeComposite in the source.
    pub span: SimpleSpan,
}

/// Higher-level result of the HW allocation pass, including per-pin allocations.
#[derive(Debug, Clone)]
pub struct AllocateResult {
    /// Allocated board instances.
    pub boards: Vec<AllocatedBoard>,
    /// Per-pin allocation details.
    pub pins: Vec<PinAllocation>,
    /// Errors encountered during allocation.
    pub errors: Vec<String>,
    /// Next free VPIN for downstream use.
    pub next_free_vpin: u16,
}

/// Allocate all board instances from the config.
///
/// Returns both allocated boards and any errors (address conflicts, etc.).
/// The caller decides whether to treat errors as fatal.
pub fn allocate(config: &HardwareConfig) -> AllocationResult {
    let mut boards: Vec<AllocatedBoard> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    let mut claimed: HashSet<u8> = HashSet::new();
    let mut next_vpin: u16 = 0;

    // Phase 1: collect all explicitly-address instances
    'phase1: for inst in &config.instance {
        if let Some(addr) = inst.address {
            let Some(board_type) = find_board_type(config, &inst.type_name) else {
                errors.push(format!("unknown board type `{}`", inst.type_name));
                continue;
            };

            if !claimed.insert(addr) {
                errors.push(format!(
                    "address 0x{addr:02X} claimed twice for `{}`",
                    inst.type_name
                ));
                continue;
            }

            if addr < board_type.address_range.start || addr > board_type.address_range.end {
                errors.push(format!(
                    "address 0x{addr:02X} out of range for `{}` (0x{:02X}–0x{:02X})",
                    inst.type_name, board_type.address_range.start, board_type.address_range.end
                ));
                continue;
            }

            // Real EXRAIL VPINs are int16_t (max 32767, per VPin's own
            // range) — validate *this* board's whole range fits before
            // pushing it, not just that the next offset would be in range
            // (checking only the next offset would let a board's own
            // range run past 32767 while still "fitting" by that weaker
            // check).
            match next_vpin.checked_add(board_type.pins.count as u16) {
                Some(v) if v <= 32767 => {
                    boards.push(AllocatedBoard {
                        type_name: inst.type_name.clone(),
                        address: addr,
                        pins: board_type.pins.clone(),
                        vpin_offset: next_vpin,
                    });
                    next_vpin = v;
                }
                _ => {
                    errors.push("VPIN overflow: too many boards allocated (VPIN range is 0–32767)".into());
                    // next_vpin can't advance further — stop allocating
                    // entirely (across all remaining instances too), or
                    // every later board would be handed this same stale
                    // offset (a real double-allocation, not just an error).
                    break 'phase1;
                }
            }
        }
    }

    // Phase 2: auto-allocate count-based instances
    'phase2: for inst in &config.instance {
        let board_type = match find_board_type(config, &inst.type_name) {
            Some(bt) => bt,
            None => continue, // error already reported in Phase 1
        };

        let actual_count = if inst.address.is_some() {
            0
        } else {
            inst.count
        };

        let available = board_type.address_range.available(&claimed);
        if (available.len() as u8) < actual_count {
            errors.push(format!(
                "not enough free addresses for `{}` (need {}, have {} in range 0x{:02X}–0x{:02X})",
                inst.type_name,
                actual_count,
                available.len(),
                board_type.address_range.start,
                board_type.address_range.end
            ));
            continue;
        }

        for &addr in available.iter().take(actual_count as usize) {
            match next_vpin.checked_add(board_type.pins.count as u16) {
                Some(v) if v <= 32767 => {
                    claimed.insert(addr);
                    boards.push(AllocatedBoard {
                        type_name: inst.type_name.clone(),
                        address: addr,
                        pins: board_type.pins.clone(),
                        vpin_offset: next_vpin,
                    });
                    next_vpin = v;
                }
                _ => {
                    errors.push("VPIN overflow: too many boards allocated (VPIN range is 0–32767)".into());
                    break 'phase2;
                }
            }
        }
    }

    AllocationResult {
        boards,
        errors,
        next_free_vpin: next_vpin,
        pins: vec![],
    }
}

fn find_board_type<'a>(config: &'a HardwareConfig, name: &str) -> Option<&'a BoardType> {
    config.board.iter().find(|b| b.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_config() -> HardwareConfig {
        HardwareConfig {
            board: vec![
                BoardType {
                    name: "MCP23017_16io".into(),
                    description: None,
                    address_range: AddressRange {
                        start: 0x20,
                        end: 0x27,
                    },
                    pins: PinCapabilities {
                        kind: vec![PinKind::DigitalIn, PinKind::DigitalOut],
                        count: 16,
                    },
                },
                BoardType {
                    name: "PCA9685_16pwm".into(),
                    description: None,
                    address_range: AddressRange {
                        start: 0x40,
                        end: 0x7F,
                    },
                    pins: PinCapabilities {
                        kind: vec![PinKind::PWM],
                        count: 16,
                    },
                },
            ],
            instance: vec![
                BoardInstance {
                    type_name: "MCP23017_16io".into(),
                    count: 2,
                    address: None,
                },
                BoardInstance {
                    type_name: "PCA9685_16pwm".into(),
                    count: 1,
                    address: Some(0x40),
                },
            ],
        }
    }

    #[test]
    fn allocates_addresses() {
        let config = sample_config();
        let result = allocate(&config);
        assert!(result.errors.is_empty(), "{:?}", result.errors);
        // Phase 1 (explicit): PCA at 0x40
        // Phase 2 (auto): 2 × MCP23017 at 0x20, 0x21 = 3 boards
        assert_eq!(result.boards.len(), 3);
        assert_eq!(result.boards[0].address, 0x40); // explicit first
        assert_eq!(result.boards[1].address, 0x20); // then auto
        assert_eq!(result.boards[2].address, 0x21);
    }

    #[test]
    fn vpin_offsets_sequential() {
        let config = sample_config();
        let result = allocate(&config);
        assert!(result.errors.is_empty());
        // Phase 1 (explicit): PCA at vpin 0 (16 pins)
        // Phase 2 (auto): MCP #1 at vpin 16, MCP #2 at vpin 32
        assert_eq!(result.boards[0].vpin_offset, 0); // PCA
        assert_eq!(result.boards[1].vpin_offset, 16); // MCP #1
        assert_eq!(result.boards[2].vpin_offset, 32); // MCP #2
    }

    #[test]
    fn address_conflict_detected() {
        let config = HardwareConfig {
            instance: vec![
                BoardInstance {
                    type_name: "MCP23017_16io".into(),
                    count: 1,
                    address: Some(0x20), // same address!
                },
                BoardInstance {
                    type_name: "MCP23017_16io".into(),
                    count: 1,
                    address: Some(0x20), // same address!
                },
            ],
            ..sample_config()
        };
        let result = allocate(&config);
        // One error about duplicate address
        assert!(!result.errors.is_empty());
    }

    #[test]
    fn not_enough_addresses() {
        let config = HardwareConfig {
            instance: vec![BoardInstance {
                type_name: "MCP23017_16io".into(),
                count: 10, // only 8 addresses available (0x20-0x27)
                address: None,
            }],
            ..sample_config()
        };
        let result = allocate(&config);
        assert!(!result.errors.is_empty());
    }

    /// §4.6b regression: allocating right up to the address-space limit
    /// (256 boards × 255 pins = 65280, just under u16::MAX) must not
    /// spuriously report a VPIN overflow or hand out overlapping
    /// `vpin_offset` ranges. This is the largest allocation reachable
    /// through `HardwareConfig`'s u8-bounded fields — the actual overflow
    /// branch (`next_vpin.checked_add` returning `None`) is defensive code
    /// for a case that can't currently be triggered through valid config
    /// values (256 addresses × 255 pins/board tops out at 65280, which
    /// never crosses 65535) — this test is the closest reachable boundary
    /// check, confirming the `break` fix doesn't false-positive there.
    #[test]
    fn max_realistic_allocation_has_no_overlapping_vpin_ranges() {
        // 128 boards x 255 pins = 32640, just under the real EXRAIL VPIN
        // ceiling of 32767 (VPins are int16_t, per §5.7's fix) — the
        // largest allocation that should succeed cleanly.
        let config = HardwareConfig {
            board: vec![BoardType {
                name: "Big".into(),
                description: None,
                address_range: AddressRange { start: 0x00, end: 0x7F }, // 128 addresses
                pins: PinCapabilities { kind: vec![PinKind::DigitalOut], count: 255 },
            }],
            instance: vec![BoardInstance {
                type_name: "Big".into(),
                count: 128,
                address: None,
            }],
        };
        let result = allocate(&config);
        assert!(result.errors.is_empty(), "unexpected errors: {:?}", result.errors);
        assert_eq!(result.boards.len(), 128);
        assert!(result.next_free_vpin <= 32767, "got {}", result.next_free_vpin);
        // No two boards should claim overlapping VPIN ranges.
        let mut ranges: Vec<(u16, u16)> = result
            .boards
            .iter()
            .map(|b| (b.vpin_offset, b.vpin_offset + b.pins.count as u16))
            .collect();
        ranges.sort();
        for i in 1..ranges.len() {
            assert!(
                ranges[i - 1].1 <= ranges[i].0,
                "overlapping VPIN ranges: {:?} and {:?}",
                ranges[i - 1],
                ranges[i]
            );
        }
    }

    /// §4.6b/§5.7: overflow must now trigger at the real VPIN ceiling
    /// (32767), not the old u16::MAX (65535) — and must not double-
    /// allocate: every board that *was* placed keeps a valid, non-
    /// overlapping range, and no board is placed past the ceiling.
    #[test]
    fn vpin_overflow_triggers_at_32767_not_65535() {
        let config = HardwareConfig {
            board: vec![BoardType {
                name: "Big".into(),
                description: None,
                // 0x00..=0xFE (255 addresses, not the full 256 — avoids
                // the separate, already-tracked §4.6 truncation bug).
                address_range: AddressRange { start: 0x00, end: 0xFE },
                pins: PinCapabilities { kind: vec![PinKind::DigitalOut], count: 255 },
            }],
            instance: vec![BoardInstance {
                type_name: "Big".into(),
                count: 129, // 129 * 255 = 32895 > 32767, well within the 255 available addresses
                address: None,
            }],
        };
        let result = allocate(&config);
        assert!(
            result.errors.iter().any(|e| e.contains("VPIN overflow")),
            "expected a VPIN overflow error, got: {:?}",
            result.errors
        );
        // Every board actually placed must still have a fully in-range,
        // non-overlapping VPIN allocation.
        let mut ranges: Vec<(u16, u16)> = result
            .boards
            .iter()
            .map(|b| (b.vpin_offset, b.vpin_offset + b.pins.count as u16))
            .collect();
        for &(_, end) in &ranges {
            assert!(end <= 32768, "board range end {end} exceeds VPIN ceiling");
        }
        ranges.sort();
        for i in 1..ranges.len() {
            assert!(
                ranges[i - 1].1 <= ranges[i].0,
                "overlapping VPIN ranges: {:?} and {:?}",
                ranges[i - 1],
                ranges[i]
            );
        }
    }
}

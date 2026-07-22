//! HAL declaration lowering — turns allocated boards into `HAL(...)` items.
//!
//! Runs directly off `AllocationResult`, independent of the HIR — a board's
//! HAL declaration doesn't depend on anything in the Rail source beyond the
//! hardware configuration that produced the allocation.

use crate::codegen::hw::allocator::AllocationResult;
use crate::codegen::ir::{ExrailItem, HalDeclaration};

/// Build one `ExrailItem::Hal` per allocated board, in allocation order.
#[must_use]
pub fn lower_hal_declarations(allocation: &AllocationResult) -> Vec<ExrailItem> {
    allocation
        .boards
        .iter()
        .map(|board| {
            ExrailItem::Hal(HalDeclaration {
                driver_macro: board.driver.macro_name().to_string(),
                first_vpin: board.vpin_offset,
                num_pins: board.pins.count,
                i2c_address: board.address,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codegen::hw::allocator::AllocatedBoard;
    use crate::codegen::hw::config::{HalDriver, PinCapabilities, PinKind};

    #[test]
    fn lowers_one_hal_item_per_board() {
        let allocation = AllocationResult {
            boards: vec![
                AllocatedBoard {
                    type_name: "MCP23017_16io".into(),
                    driver: HalDriver::Mcp23017,
                    address: 0x20,
                    pins: PinCapabilities {
                        kind: vec![PinKind::DigitalOut],
                        count: 16,
                    },
                    vpin_offset: 100,
                },
                AllocatedBoard {
                    type_name: "PCA9685_16pwm".into(),
                    driver: HalDriver::Pca9685Servo,
                    address: 0x40,
                    pins: PinCapabilities {
                        kind: vec![PinKind::PWM],
                        count: 16,
                    },
                    vpin_offset: 116,
                },
            ],
            errors: vec![],
            next_free_vpin: 132,
            pins: vec![],
        };

        let items = lower_hal_declarations(&allocation);
        assert_eq!(items.len(), 2);

        match &items[0] {
            ExrailItem::Hal(hal) => {
                assert_eq!(hal.driver_macro, "MCP23017");
                assert_eq!(hal.first_vpin, 100);
                assert_eq!(hal.num_pins, 16);
                assert_eq!(hal.i2c_address, 0x20);
            }
            other => panic!("expected Hal item, got {:?}", other),
        }
        match &items[1] {
            ExrailItem::Hal(hal) => {
                assert_eq!(hal.driver_macro, "Servo_PCA9685");
                assert_eq!(hal.first_vpin, 116);
                assert_eq!(hal.i2c_address, 0x40);
            }
            other => panic!("expected Hal item, got {:?}", other),
        }
    }

    #[test]
    fn no_boards_lowers_no_hal_items() {
        let allocation = AllocationResult {
            boards: vec![],
            errors: vec![],
            next_free_vpin: 0,
            pins: vec![],
        };
        assert!(lower_hal_declarations(&allocation).is_empty());
    }
}

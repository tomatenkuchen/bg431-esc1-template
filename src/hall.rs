//! Hall sensor task for reading the state of three hall sensors asynchronously.
//!
//! The hall sensors are connected to external interrupt pins and are read using the `ExtiInput` interface.
//! The task waits for any edge on the hall sensor pins and logs their states.
//!
//! todo:
//! - [ ] implement rotor state estimator from hall inputs
//! - [ ] detect and react to error states
//!

use defmt_rtt as _;
use embassy_futures::select::select3;
use embassy_stm32::{
    Peri,
    exti::ExtiInput,
    gpio::Pull,
    peripherals::{EXTI6, EXTI7, EXTI8, PB6, PB7, PB8},
};
use panic_probe as _;

#[embassy_executor::task]
pub async fn hall_task(
    pb6: Peri<'static, PB6>,
    pb7: Peri<'static, PB7>,
    pb8: Peri<'static, PB8>,
    exti6: Peri<'static, EXTI6>,
    exti7: Peri<'static, EXTI7>,
    exti8: Peri<'static, EXTI8>,
) {
    let mut hall1 = ExtiInput::new(pb6, exti6, Pull::None, crate::Irqs);
    let mut hall2 = ExtiInput::new(pb7, exti7, Pull::None, crate::Irqs);
    let mut hall3 = ExtiInput::new(pb8, exti8, Pull::None, crate::Irqs);

    loop {
        select3(
            hall1.wait_for_any_edge(),
            hall2.wait_for_any_edge(),
            hall3.wait_for_any_edge(),
        )
        .await;

        // defmt::info!(
        //     "hall sensors: {}, {}, {}",
        //     hall1.is_high(),
        //     hall2.is_high(),
        //     hall3.is_high()
        // );
    }
}

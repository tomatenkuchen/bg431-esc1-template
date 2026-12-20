use defmt::*;
use defmt_rtt as _;
use embassy_stm32::exti::ExtiInput;
use embassy_stm32::mode::Async;
use panic_probe as _;

#[embassy_executor::task]
pub async fn hall_task(
    mut hall1: ExtiInput<'static, Async>,
    mut hall2: ExtiInput<'static, Async>,
    mut hall3: ExtiInput<'static, Async>,
) {
    loop {
        hall1.wait_for_rising_edge().await;
        info!(
            "hall sensors: {}, {}, {}",
            hall1.is_high(),
            hall2.is_high(),
            hall3.is_high()
        );

        hall2.wait_for_rising_edge().await;
        info!(
            "hall sensors: {}, {}, {}",
            hall1.is_high(),
            hall2.is_high(),
            hall3.is_high()
        );

        hall3.wait_for_rising_edge().await;
        info!(
            "hall sensors: {}, {}, {}",
            hall1.is_high(),
            hall2.is_high(),
            hall3.is_high()
        );
    }
}

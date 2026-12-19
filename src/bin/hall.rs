#![no_std]
#![no_main]

use defmt::*;
use defmt_rtt as _;
use embassy_executor::Spawner;
use embassy_stm32::bind_interrupts;
use embassy_stm32::exti::{self, ExtiInput};
use embassy_stm32::gpio::{Level, OutputOpenDrain, OutputType, Pull, Speed};
use embassy_stm32::mode::Async;
use embassy_stm32::pac::exti::Exti;
use embassy_stm32::time::khz;
use embassy_stm32::timer::Channel;
use embassy_stm32::timer::complementary_pwm::{ComplementaryPwm, ComplementaryPwmPin};
use embassy_stm32::timer::low_level::CountingMode;
use embassy_stm32::timer::simple_pwm::PwmPin;
use embassy_time::Timer;
use panic_probe as _;

#[embassy_executor::task]
async fn hall_task(
    hall1: ExtiInput<'static, Async>,
    hall2: ExtiInput<'static, Async>,
    hall3: ExtiInput<'static, Async>,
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

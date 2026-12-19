#![no_std]
#![no_main]

use defmt::*;
use defmt_rtt as _;
use embassy_executor::Spawner;
use embassy_stm32::bind_interrupts;
use embassy_stm32::exti::{self, ExtiInput};
use embassy_stm32::gpio::{Level, OutputOpenDrain, OutputType, Pull, Speed};
use embassy_stm32::time::khz;
use embassy_stm32::timer::Channel;
use embassy_stm32::timer::complementary_pwm::{ComplementaryPwm, ComplementaryPwmPin};
use embassy_stm32::timer::low_level::CountingMode;
use embassy_stm32::timer::simple_pwm::PwmPin;
use embassy_time::Timer;
use panic_probe as _;

#[embassy_executor::task]
async fn pwm_task(mut pwm: ComplementaryPwm) {
    let max_duty = pwm.get_max_duty();
    let mut initial_duty = max_duty / 2;

    loop {
        // pwm
        Timer::after_millis(1000).await;

        initial_duty = (initial_duty + 100) % max_duty;

        info!("Duty cycle: {}", initial_duty);

        pwm.set_duty(Channel::Ch1, initial_duty);
        pwm.set_duty(Channel::Ch2, initial_duty);
        pwm.set_duty(Channel::Ch3, initial_duty);
    }
}

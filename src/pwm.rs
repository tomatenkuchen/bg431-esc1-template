//! PWM task for controlling complementary PWM signals asynchronously.
//!
//! this module controls complementary PWM signals for motor control.
//! currently it generates a complementary signal on TIM1 channels Ch1, Ch2, and Ch3, and Ch1n, Ch2n, and Ch3n.
//!
//! this is the pinout
//!
//! | Timer | Channel | Pin |
//! |-------|---------|-----|
//! | TIM1  | Ch1     | PA8 |
//! | TIM1  | Ch2     | PA9 |
//! | TIM1  | Ch3     | PA10 |
//! | TIM1  | Ch1n    | PC13 |
//! | TIM1  | Ch2n    | PA12 |
//! | TIM1  | Ch3n    | PB15 |

use defmt::*;
use defmt_rtt as _;
use embassy_stm32::peripherals;
use embassy_stm32::timer::Channel;
use embassy_stm32::timer::complementary_pwm::ComplementaryPwm;
use embassy_time::Timer;
use panic_probe as _;

#[embassy_executor::task]
pub async fn pwm_task(mut pwm: ComplementaryPwm<'static, peripherals::TIM1>) {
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

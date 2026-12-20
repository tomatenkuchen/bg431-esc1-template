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

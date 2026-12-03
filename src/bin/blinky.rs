#![no_std]
#![no_main]

use defmt::*;
use defmt_rtt as _;
use embassy_executor::Spawner;
use embassy_stm32::gpio::{Input, Level, OutputOpenDrain, OutputType, Pull, Speed};
use embassy_stm32::time::khz;
use embassy_stm32::timer::simple_pwm::{PwmPin, SimplePwm};
use embassy_time::Timer;
use panic_probe as _;

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    let p = embassy_stm32::init(Default::default());
    info!("Hello World!");

    let mut grid = OutputOpenDrain::new(p.PA15, Level::High, Speed::Low);

    let mut hall1 = Input::new(p.PB6, Pull::Down);
    let mut hall2 = Input::new(p.PB7, Pull::Down);
    let mut hall3 = Input::new(p.PB8, Pull::Down);

    let pwmpin1 = PwmPin::new(p.PA8, OutputType::PushPull);
    let pwmpin2 = PwmPin::new(p.PA9, OutputType::PushPull);
    let pwmpin3 = PwmPin::new(p.PA10, OutputType::PushPull);
    let pwmpin1n = PwmPin::new(p.PC13, OutputType::PushPull);
    let pwmpin2n = PwmPin::new(p.PA12, OutputType::PushPull);
    let pwmpin3n = PwmPin::new(p.PB15, OutputType::PushPull);

    let mut pwm = SimplePwm::new(
        p.TIM1,
        Some(pwmpin1),
        Some(pwmpin2),
        Some(pwmpin3),
        None,
        khz(10),
        Default::default(),
    );
    let mut ch1 = pwm.ch1();
    ch1.enable();

    info!("PWM initialized");
    info!("PWM max duty {}", ch1.max_duty_cycle());

    info!("grid on!");
    grid.set_high();

    loop {
        // pwm
        ch1.set_duty_cycle_fully_off();
        Timer::after_millis(300).await;
        ch1.set_duty_cycle_fraction(1, 4);
        Timer::after_millis(300).await;
        ch1.set_duty_cycle_fraction(1, 2);
        Timer::after_millis(300).await;
        ch1.set_duty_cycle(ch1.max_duty_cycle() - 1);
        Timer::after_millis(300).await;
    }
}

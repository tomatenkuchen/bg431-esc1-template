#![no_std]
#![no_main]

use defmt::*;
use defmt_rtt as _;
use embassy_executor::Spawner;
use embassy_stm32::exti::{self, ExtiInput};
use embassy_stm32::bind_interrupts;
use embassy_stm32::gpio::{ Level, OutputOpenDrain, OutputType, Pull, Speed};
use embassy_stm32::time::khz;
use embassy_stm32::timer::Channel;
use embassy_stm32::timer::complementary_pwm::{ComplementaryPwm, ComplementaryPwmPin};
use embassy_stm32::timer::low_level::CountingMode;
use embassy_stm32::timer::simple_pwm::PwmPin;
use embassy_time::Timer;
use panic_probe as _;

mod clock;

bind_interrupts!(
    pub struct Irqs{
        EXTI9_5 => exti::InterruptHandler<embassy_stm32::interrupt::typelevel::EXTI9_5>;
});

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    let p = crate::clock::init_periphs();

    info!("Hello World!");

    let mut grid = OutputOpenDrain::new(p.PA15, Level::High, Speed::Low);

    let mut hall1 = ExtiInput::new(p.PB6, p.EXTI6, Pull::Down, Irqs);
    let mut hall2 = ExtiInput::new(p.PB7, p.EXTI7, Pull::Down, Irqs);
    let mut hall3 = ExtiInput::new(p.PB8, p.EXTI8, Pull::Down, Irqs);

    let pwmpin1 = PwmPin::new(p.PA8, OutputType::PushPull);
    let pwmpin2 = PwmPin::new(p.PA9, OutputType::PushPull);
    let pwmpin3 = PwmPin::new(p.PA10, OutputType::PushPull);
    let pwmpin1n = ComplementaryPwmPin::new(p.PC13, OutputType::PushPull);
    let pwmpin2n = ComplementaryPwmPin::new(p.PA12, OutputType::PushPull);
    let pwmpin3n = ComplementaryPwmPin::new(p.PB15, OutputType::PushPull);

    let mut pwm = ComplementaryPwm::new(
        p.TIM1,
        Some(pwmpin1),
        Some(pwmpin1n),
        Some(pwmpin2),
        Some(pwmpin2n),
        Some(pwmpin3),
        Some(pwmpin3n),
        None,
        None,
        khz(10),
        CountingMode::EdgeAlignedUp,
    );

    pwm.set_dead_time(100);
    // 4. Retrieve max duty cycle and set initial 50% duty across all three phases
    let max_duty = pwm.get_max_duty();
    let mut initial_duty = max_duty / 2;

    info!("Max duty cycle: {}", max_duty);

    pwm.set_duty(Channel::Ch1, initial_duty);
    pwm.set_duty(Channel::Ch2, initial_duty);
    pwm.set_duty(Channel::Ch3, initial_duty);

    // 5. Enable the channels
    pwm.enable(Channel::Ch1);
    pwm.enable(Channel::Ch2);
    pwm.enable(Channel::Ch3);

    info!("grid on!");
    grid.set_low();

    loop {
        // pwm
        Timer::after_millis(1000).await;

        initial_duty = (initial_duty + 100) % max_duty;

        info!("Duty cycle: {}", initial_duty);

        pwm.set_duty(Channel::Ch1, initial_duty);
        pwm.set_duty(Channel::Ch2, initial_duty);
        pwm.set_duty(Channel::Ch3, initial_duty);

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

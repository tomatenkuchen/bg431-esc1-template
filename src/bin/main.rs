#![no_std]
#![no_main]

use defmt::*;
use defmt_rtt as _;
use embassy_executor::Spawner;
use embassy_stm32::adc::Adc;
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

mod adc;
mod clock;
mod hall;
mod pwm;

bind_interrupts!(
    pub struct Irqs{
        EXTI9_5 => exti::InterruptHandler<embassy_stm32::interrupt::typelevel::EXTI9_5>;
});

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let p = crate::clock::init_periphs();

    info!("Hello World!");

    let pwmpin1 = PwmPin::new(p.PA8, OutputType::PushPull);
    let pwmpin2 = PwmPin::new(p.PA9, OutputType::PushPull);
    let pwmpin3 = PwmPin::new(p.PA10, OutputType::PushPull);
    let pwmpin1n = ComplementaryPwmPin::new(p.PC13, OutputType::PushPull);
    let pwmpin2n = ComplementaryPwmPin::new(p.PA12, OutputType::PushPull);
    let pwmpin3n = ComplementaryPwmPin::new(p.PB15, OutputType::PushPull);

    let mut inverter = ComplementaryPwm::new(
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

    inverter.set_dead_time(100);
    // 4. Retrieve max duty cycle and set initial 50% duty across all three phases
    let max_duty = inverter.get_max_duty();
    let mut initial_duty = max_duty / 2;

    info!("Max duty cycle: {}", max_duty);

    inverter.set_duty(Channel::Ch1, initial_duty);
    inverter.set_duty(Channel::Ch2, initial_duty);
    inverter.set_duty(Channel::Ch3, initial_duty);

    // 5. Enable the channels
    inverter.enable(Channel::Ch1);
    inverter.enable(Channel::Ch2);
    inverter.enable(Channel::Ch3);

    spawner.spawn(pwm::pwm_task(inverter)).unwrap();

    let mut hall1 = ExtiInput::new(p.PB6, p.EXTI6, Pull::Down, Irqs);
    let mut hall2 = ExtiInput::new(p.PB7, p.EXTI7, Pull::Down, Irqs);
    let mut hall3 = ExtiInput::new(p.PB8, p.EXTI8, Pull::Down, Irqs);

    spawner.spawn(hall::hall_task(hall1, hall2, hall3)).unwrap();

    let mut adc1 = Adc::new(p.ADC1, Default::default());
    let mut adc2 = Adc::new(p.ADC2, Default::default());

    spawner.spawn(adc::adc_task(adc1, adc2)).unwrap();
}

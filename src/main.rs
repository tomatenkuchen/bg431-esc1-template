//! # BG431 ESC1 Template
//!
//! Template project for the BG431 ESC1 motor controller. It should make
//! working with motor control easier, at least using this board.
//!
//! on the lower level there are the following modules:
//! - ADC for reading analog inputs
//! - PWM for controlling complementary PWM signals
//! - Hall for reading hall sensor inputs
//! - Clock for initializing system clocks
//!
//! higher level (not yet implemented, todo) I plan on implementing the following modules:
//! - Inverter
//!   - 3 phase voltage output
//!   - 3 phase current feedback
//! - motor state estimation
//!   - hall sensor read
//!   - observer for estimating rotor position and speed
//! - control
//!   - pid controller for speed and torque control
//!   - reference speed input
//! - com
//!   - can interface for speed input and power display
//!   - poti input

#![no_std]
#![no_main]

use defmt::*;
use defmt_rtt as _;
use embassy_executor::Spawner;
use embassy_stm32::adc::Adc;
use embassy_stm32::bind_interrupts;
use embassy_stm32::exti::{self, ExtiInput};
use embassy_stm32::gpio::{OutputType, Pull};
use embassy_stm32::time::khz;
use embassy_stm32::timer::Channel;
use embassy_stm32::timer::complementary_pwm::{ComplementaryPwm, ComplementaryPwmPin};
use embassy_stm32::timer::low_level::CountingMode;
use embassy_stm32::timer::simple_pwm::PwmPin;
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
        khz(100),
        CountingMode::EdgeAlignedUp,
    );

    inverter.set_dead_time(50);
    // 4. Retrieve max duty cycle and set initial 50% duty across all three phases
    let max_duty = inverter.get_max_duty();
    let initial_duty = max_duty / 2;

    info!("Max duty cycle: {}", max_duty);

    inverter.set_duty(Channel::Ch1, initial_duty);
    inverter.set_duty(Channel::Ch2, initial_duty);
    inverter.set_duty(Channel::Ch3, initial_duty);

    // 5. Enable the channels
    inverter.enable(Channel::Ch1);
    inverter.enable(Channel::Ch2);
    inverter.enable(Channel::Ch3);

    spawner.spawn(pwm::pwm_task(inverter).unwrap());

    let hall1 = ExtiInput::new(p.PB6, p.EXTI6, Pull::Down, Irqs);
    let hall2 = ExtiInput::new(p.PB7, p.EXTI7, Pull::Down, Irqs);
    let hall3 = ExtiInput::new(p.PB8, p.EXTI8, Pull::Down, Irqs);

    spawner.spawn(hall::hall_task(hall1, hall2, hall3).unwrap());

    let adc1 = Adc::new(p.ADC1, Default::default());
    let adc2 = Adc::new(p.ADC2, Default::default());

    let adc_vbus = p.PA0;
    let adc_bemf1 = p.PA4;
    let adc_bemf2 = p.PC4;
    let adc_bemf3 = p.PB11;
    let adc_poti = p.PB12;
    let adc_ntc = p.PB14;
    spawner.spawn(
        adc::adc_task(
            adc1, adc2, adc_vbus, adc_bemf1, adc_bemf2, adc_bemf3, adc_poti, adc_ntc,
        )
        .unwrap(),
    );
}

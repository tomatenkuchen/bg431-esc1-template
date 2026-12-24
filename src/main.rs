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
use embassy_stm32::{
    Peri,
    adc::Adc,
    bind_interrupts,
    dma::{self},
    exti::{self, ExtiInput},
    gpio::{OutputType, Pull},
    opamp::{OpAmp, OpAmpGain, OpAmpSpeed},
    peripherals::{
        ADC1, ADC2, DMA1, DMA1_CH1, DMA1_CH2, EXTI6, EXTI7, EXTI8, OPAMP1, OPAMP2, OPAMP3, PA0,
        PA1, PA3, PA4, PA5, PA7, PA8, PA9, PA10, PA12, PB0, PB2, PB6, PB7, PB8, PB11, PB12, PB14,
        PB15, PC4, PC13, TIM1,
    },
    time::khz,
    timer::{
        Channel,
        complementary_pwm::{ComplementaryPwm, ComplementaryPwmPin},
        low_level::CountingMode,
        simple_pwm::PwmPin,
    },
    triggers,
};
use panic_probe as _;

mod adc;
mod clock;
mod hall;
mod pwm;

bind_interrupts!(
    pub struct Irqs{
        EXTI9_5 => exti::InterruptHandler<embassy_stm32::interrupt::typelevel::EXTI9_5>;
        DMA1_CHANNEL1 => dma::InterruptHandler<DMA1_CH1>;
        DMA1_CHANNEL2 => dma::InterruptHandler<DMA1_CH2>;
});

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let p = crate::clock::init_periphs();

    info!("Hello World!");

    start_hall(p.PB6, p.PB7, p.PB8, p.EXTI6, p.EXTI7, p.EXTI8, &spawner);
    start_adc(
        p.ADC1,
        p.ADC2,
        p.PA0,
        p.PA4.into(),
        p.PC4,
        p.PB11,
        p.PB12,
        p.PB14,
        p.PA1,
        p.PA3,
        p.PA7,
        p.PA5,
        p.PB0,
        p.PB2,
        p.OPAMP1,
        p.OPAMP2,
        p.OPAMP3,
        p.DMA1,
        p.DMA1_CH1,
        p.DMA1_CH2,
        &spawner,
    );
    start_pwm(
        p.TIM1, p.PA8, p.PA9, p.PA10, p.PC13, p.PA12, p.PB15, &spawner,
    );
}

fn start_hall(
    pb6: Peri<'static, PB6>,
    pb7: Peri<'static, PB7>,
    pb8: Peri<'static, PB8>,
    exti6: Peri<'static, EXTI6>,
    exti7: Peri<'static, EXTI7>,
    exti8: Peri<'static, EXTI8>,
    s: &Spawner,
) {
    let hall1 = ExtiInput::new(pb6, exti6, Pull::Down, Irqs);
    let hall2 = ExtiInput::new(pb7, exti7, Pull::Down, Irqs);
    let hall3 = ExtiInput::new(pb8, exti8, Pull::Down, Irqs);

    s.spawn(hall::hall_task(hall1, hall2, hall3).unwrap());
}

fn start_pwm(
    tim1: Peri<'static, TIM1>,
    pa8: Peri<'static, PA8>,
    pa9: Peri<'static, PA9>,
    pa10: Peri<'static, PA10>,
    pc13: Peri<'static, PC13>,
    pa12: Peri<'static, PA12>,
    pb15: Peri<'static, PB15>,
    s: &Spawner,
) {
    // Initialize and spawn the PWM task here, similar to how it's done in main
    let pwmpin1 = PwmPin::new(pa8, OutputType::PushPull);
    let pwmpin2 = PwmPin::new(pa9, OutputType::PushPull);
    let pwmpin3 = PwmPin::new(pa10, OutputType::PushPull);
    let pwmpin1n = ComplementaryPwmPin::new(pc13, OutputType::PushPull);
    let pwmpin2n = ComplementaryPwmPin::new(pa12, OutputType::PushPull);
    let pwmpin3n = ComplementaryPwmPin::new(pb15, OutputType::PushPull);

    let mut inverter = ComplementaryPwm::new(
        tim1,
        Some(pwmpin1),
        Some(pwmpin1n),
        Some(pwmpin2),
        Some(pwmpin2n),
        Some(pwmpin3),
        Some(pwmpin3n),
        None,
        None,
        khz(50),
        CountingMode::EdgeAlignedUp,
    );

    inverter.set_dead_time(50);
    // Retrieve max duty cycle and set initial 50% duty across all three phases
    let max_duty = inverter.get_max_duty();
    let initial_duty = max_duty / 2;

    info!("Max duty cycle: {}", max_duty);

    inverter.set_duty(Channel::Ch1, initial_duty);
    inverter.set_duty(Channel::Ch2, initial_duty);
    inverter.set_duty(Channel::Ch3, initial_duty);

    // Enable the channels
    inverter.enable(Channel::Ch1);
    inverter.enable(Channel::Ch2);
    inverter.enable(Channel::Ch3);

    // Route each TIM1 update event to TRGO.
    embassy_stm32::pac::TIM1.cr2().modify(|w| {
        w.set_mms(embassy_stm32::pac::timer::vals::Mms::UPDATE);
    });

    s.spawn(pwm::pwm_task(inverter).unwrap());
}

fn start_adc(
    adc1_peri: Peri<'static, ADC1>,
    adc2_peri: Peri<'static, ADC2>,
    adc_vbus: Peri<'static, PA0>,
    adc_bemf1: Peri<'static, PA4>,
    adc_bemf2: Peri<'static, PC4>,
    adc_bemf3: Peri<'static, PB11>,
    adc_poti: Peri<'static, PB12>,
    adc_ntc: Peri<'static, PB14>,
    opamp1p: Peri<'static, PA1>,
    opamp1m: Peri<'static, PA3>,
    opamp2p: Peri<'static, PA7>,
    opamp2m: Peri<'static, PA5>,
    opamp3p: Peri<'static, PB0>,
    opamp3m: Peri<'static, PB2>,
    opamp1_peri: Peri<'static, OPAMP1>,
    opamp2_peri: Peri<'static, OPAMP2>,
    opamp3_peri: Peri<'static, OPAMP3>,
    dma1: Peri<'static, DMA1>,
    dma1_ch1: Peri<'static, DMA1_CH1>,
    dma1_ch2: Peri<'static, DMA1_CH2>,
    s: &Spawner,
) {
    let adc1 = Adc::new(adc1_peri, Default::default());
    let adc2 = Adc::new(adc2_peri, Default::default());

    let mut opamp1 = OpAmp::new(opamp1_peri, OpAmpSpeed::HighSpeed);
    let mut opamp2 = OpAmp::new(opamp2_peri, OpAmpSpeed::HighSpeed);
    let mut opamp3 = OpAmp::new(opamp3_peri, OpAmpSpeed::HighSpeed);

    let opamp1out = opamp1.pga_biased_int(opamp1p, opamp1m, OpAmpGain::Mul64);
    let opamp2out = opamp2.pga_biased_int(opamp2p, opamp2m, OpAmpGain::Mul64);
    let opamp3out = opamp3.pga_biased_int(opamp3p, opamp3m, OpAmpGain::Mul64);

    s.spawn(
        adc::adc_task(
            adc1, adc2, adc_vbus, adc_bemf1, adc_bemf2, adc_bemf3, adc_poti, adc_ntc, opamp1out,
            opamp2out, opamp3out, dma1, dma1_ch1, dma1_ch2,
        )
        .unwrap(),
    );
}

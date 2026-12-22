//! ADC task for reading various analog inputs asynchronously.
//! the following signals are read by ADC:
//!
//! | ADC | Signal | Pin  | ADC Channel | Comment |
//! |-----|--------|------|-------------|---------|
//! | ADC1 | V-bus | PA0  | IN1  | Divider 18:187 |
//! | ADC2 | BEMF1 | PA4  | IN17 | Divider 22:122 |
//! | ADC2 | BEMF2 | PC4  | IN5  | Divider 22:122 |
//! | ADC2 | BEMF3 | PB11 | IN14 | Divider 22:122 |
//! | ADC1 | POTI  | PB12 | IN11 | 0 - 3.3V       |
//! | ADC1 | NTC   | PB14 | IN5  | 47:100 25°C    |
//! | ADC1 | I1    |  -   | VOPAMP1 | variable    |
//! | ADC2 | I2    |  -   | VOPAMP2 | variable    |
//! | ADC2 | I3    |  -   | VOPAMP3 | variable    |
//!
//! current sensing is dependant on opamp amplification. since shunts run on 3mOhm
//! there ample room for amplification variance for stronger and weaker motor currents.
//!

use defmt::*;
use defmt_rtt as _;
use embassy_stm32::{
    Peri,
    adc::{Adc, SampleTime},
    peripherals::{ADC1, ADC2, PA7},
};
use embassy_time::Timer;
use panic_probe as _;

#[embassy_executor::task]
pub async fn adc_task(
    mut adc1: Adc<'static, ADC1>,
    mut adc2: Adc<'static, ADC2>,
    mut pin: Peri<'static, PA7>,
) {
    let mut temperature = adc1.enable_temperature();

    loop {
        let measured = adc2.blocking_read(&mut pin, SampleTime::CYCLES24_5);
        let temp_raw = adc1.blocking_read(&mut temperature, SampleTime::CYCLES24_5);

        info!("measured: {}, temperature raw: {}", measured, temp_raw);
        Timer::after_millis(500).await;
    }
}

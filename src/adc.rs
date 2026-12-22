//! ADC task for reading various analog inputs asynchronously.
//! the following signals are read by ADC:
//! - ADC1
//!   - V-bus (divider 18:187)
//!   -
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

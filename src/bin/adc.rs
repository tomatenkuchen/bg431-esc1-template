#![no_std]
#![no_main]

use defmt::*;
use defmt_rtt as _;
use embassy_executor::Spawner;
use embassy_stm32::Config;
use embassy_stm32::adc::{Adc, AdcChannel, SampleTime};
use embassy_time::Timer;
use panic_probe as _;

#[embassy_executor::task]
async fn adc_task(
    adc1: Adc<'static, embassy_stm32::peripherals::ADC1>,
    adc2: Adc<'static, embassy_stm32::peripherals::ADC2>,
) {
    let mut temperature = adc_temp.enable_temperature();

    loop {
        let measured = adc.blocking_read(p.PA7.reborrow(), SampleTime::CYCLES24_5);
        let temperature = adc_temp.blocking_read(temperature.reborrow(), SampleTime::CYCLES24_5);
        info!("measured: {}", measured);
        info!("temperature: {}", temperature);
        Timer::after_millis(500).await;
    }
}

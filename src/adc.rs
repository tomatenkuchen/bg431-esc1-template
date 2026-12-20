use defmt::*;
use defmt_rtt as _;
use embassy_stm32::adc::{Adc, SampleTime};
use embassy_stm32::gpio::Pin;
use embassy_time::Timer;
use panic_probe as _;

#[embassy_executor::task]
pub async fn adc_task(
    adc1: Adc<'static, embassy_stm32::peripherals::ADC1>,
    adc2: Adc<'static, embassy_stm32::peripherals::ADC2>,
    pin: Pin<'static, embassy_stm32::peripherals::PA7>,
) {
    let mut temperature = adc2.enable_temperature();

    loop {
        let measured = adc1.blocking_read(pin, SampleTime::CYCLES24_5);
        let temperature = adc2.blocking_read(temperature.borrow(), SampleTime::CYCLES24_5);
        info!("measured: {}", measured);
        info!("temperature: {}", temperature);
        Timer::after_millis(500).await;
    }
}

//! ADC task for reading various analog inputs asynchronously.
//! the following signals are read by ADC:
//!
//! | ADC | Signal | Pin  | ADC Channel | Comment |
//! |-----|--------|------|-------------|---------|
//! | ADC1 | I1    |  -   | VOPAMP1 | variable    |
//! | ADC1 | NTC   | PB14 | IN5  | 47:147 25°C    |
//! | ADC1 | POTI  | PB12 | IN11 | 0 - 3.3V       |
//! | ADC1 | V-bus | PA0  | IN1  | Divider 18:187 |
//! | ADC2 | BEMF1 | PA4  | IN17 | Divider 22:122 |
//! | ADC2 | BEMF2 | PC4  | IN5  | Divider 22:122 |
//! | ADC2 | BEMF3 | PB11 | IN14 | Divider 22:122 |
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
    peripherals::{ADC1, ADC2, PA0, PA4, PB11, PB12, PB14, PC4},
};
use embassy_time::Timer;
use panic_probe as _;

#[embassy_executor::task]
pub async fn adc_task(
    mut adc1: Adc<'static, ADC1>,
    mut adc2: Adc<'static, ADC2>,
    mut pin_vbus: Peri<'static, PA0>,
    mut pin_bemf1: Peri<'static, PA4>,
    mut pin_bemf2: Peri<'static, PC4>,
    mut pin_bemf3: Peri<'static, PB11>,
    mut pin_poti: Peri<'static, PB12>,
    mut pin_ntc: Peri<'static, PB14>,
) {
    let mut temperature = adc1.enable_temperature();

    loop {
        let vbus_adc = adc1.blocking_read(&mut pin_vbus, SampleTime::CYCLES24_5);
        let bemf1_adc = adc2.blocking_read(&mut pin_bemf1, SampleTime::CYCLES24_5);
        let bemf2_adc = adc2.blocking_read(&mut pin_bemf2, SampleTime::CYCLES24_5);
        let bemf3_adc = adc2.blocking_read(&mut pin_bemf3, SampleTime::CYCLES24_5);
        let poti_adc = adc1.blocking_read(&mut pin_poti, SampleTime::CYCLES24_5);
        let ntc_adc = adc1.blocking_read(&mut pin_ntc, SampleTime::CYCLES24_5);
        let temp_raw = adc1.blocking_read(&mut temperature, SampleTime::CYCLES24_5);

        info!(
            "vbus: {}, bemf1: {}, bemf2: {}, bemf3: {}, poti: {}, ntc: {}, temperature raw: {}",
            vbus_adc, bemf1_adc, bemf2_adc, bemf3_adc, poti_adc, ntc_adc, temp_raw
        );

        Timer::after_millis(1000).await;
    }
}

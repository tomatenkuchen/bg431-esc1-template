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
//! todo:
//! - [ ] connect adc input with opamp outputs
//! - [ ] configure adc seqeuence for dma powered reading
//! - [ ] trigger adc measurement with every PWM cycle

extern crate uom;

use defmt::*;
use defmt_rtt as _;
use embassy_stm32::{
    Peri,
    adc::{Adc, SampleTime},
    peripherals::{ADC1, ADC2, PA0, PA4, PB11, PB12, PB14, PC4},
};
use embassy_time::Timer;
use micromath::F32Ext;
use panic_probe as _;
use uom::si::{
    electric_potential::volt,
    electrical_resistance::kiloohm,
    f32::{ElectricPotential, ElectricalResistance, ThermodynamicTemperature},
    ratio::ratio,
    thermodynamic_temperature::{degree_celsius, kelvin},
};

const ADC_MAX: f32 = 4095.0;
const VREF_VOLT: f32 = 3.3;
const BEMF_R2_KOHM: f32 = 22.0;
const BEMF_R1_KOHM: f32 = 100.0;
const VBUS_R2_KOHM: f32 = 18.0;
const VBUS_R1_KOHM: f32 = 169.0;
const R_NTC_25C_KOHM: f32 = 10.0;
const R_DIV_KOHM: f32 = 4.7;
const T_NTC_NORMAL_C: f32 = 25.0;
const NTC_BETA_K: f32 = 3950.0; // Assumed; replace with the thermistor's datasheet value.
// const R_SHUNT_OHM: f32 = 0.003;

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
    loop {
        let vbus_adc = adc1.blocking_read(&mut pin_vbus, SampleTime::CYCLES24_5) as f32;
        let bemf1_adc = adc2.blocking_read(&mut pin_bemf1, SampleTime::CYCLES24_5) as f32;
        let bemf2_adc = adc2.blocking_read(&mut pin_bemf2, SampleTime::CYCLES24_5) as f32;
        let bemf3_adc = adc2.blocking_read(&mut pin_bemf3, SampleTime::CYCLES24_5) as f32;
        let poti_adc = adc1.blocking_read(&mut pin_poti, SampleTime::CYCLES24_5) as f32;
        let ntc_adc = adc1.blocking_read(&mut pin_ntc, SampleTime::CYCLES24_5) as f32;

        let vref = ElectricPotential::new::<volt>(VREF_VOLT);
        let bemf_r1 = ElectricalResistance::new::<kiloohm>(BEMF_R1_KOHM);
        let bemf_r2 = ElectricalResistance::new::<kiloohm>(BEMF_R2_KOHM);
        let vbus_r1 = ElectricalResistance::new::<kiloohm>(VBUS_R1_KOHM);
        let vbus_r2 = ElectricalResistance::new::<kiloohm>(VBUS_R2_KOHM);

        let vbus = vbus_adc * vref / ADC_MAX * (vbus_r1 + vbus_r2) / vbus_r2;
        let bemf1 = bemf1_adc * vref / ADC_MAX * (bemf_r1 + bemf_r2) / bemf_r2;
        let bemf2 = bemf2_adc * vref / ADC_MAX * (bemf_r1 + bemf_r2) / bemf_r2;
        let bemf3 = bemf3_adc * vref / ADC_MAX * (bemf_r1 + bemf_r2) / bemf_r2;
        let poti = poti_adc * vref / ADC_MAX;
        let ntc = temperature_from_adc(ntc_adc, &vref);

        info!(
            "vbus: {} V, bemf1: {} V, bemf2: {} V, bemf3: {} V, poti: {} V, ntc: {} °C",
            vbus.get::<volt>(),
            bemf1.get::<volt>(),
            bemf2.get::<volt>(),
            bemf3.get::<volt>(),
            poti.get::<volt>(),
            ntc.get::<degree_celsius>()
        );

        Timer::after_millis(1000).await;
    }
}

/// calculate the temperature from the ADC reading of the NTC thermistor
///
/// # Arguments
/// * `temp_raw` - The raw ADC value from the NTC thermistor
/// * `vref` - The reference voltage used for the ADC
///
/// # Returns
/// The calculated temperature as a `ThermodynamicTemperature`
fn temperature_from_adc(temp_raw: f32, vref: &ElectricPotential) -> ThermodynamicTemperature {
    let r_div = ElectricalResistance::new::<kiloohm>(R_DIV_KOHM);
    let r_ntc_25c = ElectricalResistance::new::<kiloohm>(R_NTC_25C_KOHM);
    let t_ntc_normal = ThermodynamicTemperature::new::<degree_celsius>(T_NTC_NORMAL_C);

    let v_ntc = temp_raw * *vref / ADC_MAX;

    let r_ntc = *vref * (r_div / v_ntc - r_div / *vref);

    let inverse_t =
        1.0 / t_ntc_normal.get::<kelvin>() + (r_ntc / r_ntc_25c).get::<ratio>().ln() / NTC_BETA_K;
    ThermodynamicTemperature::new::<kelvin>(1.0 / inverse_t)
}

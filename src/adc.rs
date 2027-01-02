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
//! - [x] connect adc input with opamp outputs
//! - [x] configure adc seqeuence for dma powered reading
//! - [x] trigger adc measurement with every PWM cycle
//! - [x] transfer current, temperature and voltage data back to pwm

extern crate uom;

use defmt_rtt as _;
use embassy_futures::join::join;
use embassy_stm32::{
    Peri,
    adc::{Adc, AdcChannel, Exten, SampleTime},
    opamp::{OpAmp, OpAmpGain, OpAmpSpeed},
    pac,
    peripherals::{
        ADC1, ADC2, DMA1_CH1, DMA1_CH2, OPAMP1, OPAMP2, OPAMP3, PA0, PA1, PA3, PA4, PA5, PA7, PB0,
        PB2, PB11, PB12, PB14, PC4,
    },
    triggers,
};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use micromath::F32Ext;
use panic_probe as _;
use uom::si::{
    electric_current::ampere,
    electric_potential::volt,
    electrical_resistance::{kiloohm, milliohm},
    f32::{
        ElectricCurrent, ElectricPotential, ElectricalResistance, Ratio, ThermodynamicTemperature,
    },
    ratio::{percent, ratio},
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
// input ofset and x16 Opamp gain assumed for 0A current sensing
const V_AMP_0A: f32 = 2.05;
const R_EQUIVALENT_MILLIOHM: f32 = 18.728;

#[derive(Clone, Copy)]
pub struct AdcSample {
    pub vbus: ElectricPotential,
    pub bemf: [ElectricPotential; 3],
    pub i_phase: [ElectricCurrent; 3],
    pub poti: Ratio,
    pub ntc: ThermodynamicTemperature,
}

pub static ADC_SAMPLE: Signal<CriticalSectionRawMutex, AdcSample> = Signal::new();

#[embassy_executor::task]
pub async fn adc_task(
    adc1_peri: Peri<'static, ADC1>,
    adc2_peri: Peri<'static, ADC2>,

    signal_pins: (
        Peri<'static, PA0>,
        Peri<'static, PA4>,
        Peri<'static, PC4>,
        Peri<'static, PB11>,
        Peri<'static, PB12>,
        Peri<'static, PB14>,
    ),
    opamp_pins: (
        Peri<'static, PA1>,
        Peri<'static, PA3>,
        Peri<'static, PA7>,
        Peri<'static, PA5>,
        Peri<'static, PB0>,
        Peri<'static, PB2>,
    ),

    opamp1_peri: Peri<'static, OPAMP1>,
    opamp2_peri: Peri<'static, OPAMP2>,
    opamp3_peri: Peri<'static, OPAMP3>,
    // dma1: Peri<'static, DMA1>,
    dma1_ch1: Peri<'static, DMA1_CH1>,
    dma1_ch2: Peri<'static, DMA1_CH2>,
) {
    let vref = ElectricPotential::new::<volt>(VREF_VOLT);
    let bemf_r1 = ElectricalResistance::new::<kiloohm>(BEMF_R1_KOHM);
    let bemf_r2 = ElectricalResistance::new::<kiloohm>(BEMF_R2_KOHM);
    let vbus_r1 = ElectricalResistance::new::<kiloohm>(VBUS_R1_KOHM);
    let vbus_r2 = ElectricalResistance::new::<kiloohm>(VBUS_R2_KOHM);
    let v_amp_0a = ElectricPotential::new::<volt>(V_AMP_0A);
    let r_equivalent = ElectricalResistance::new::<milliohm>(R_EQUIVALENT_MILLIOHM);

    let adc1 = Adc::new(adc1_peri, Default::default());
    let adc2 = Adc::new(adc2_peri, Default::default());

    let mut opamp1 = OpAmp::new(opamp1_peri, OpAmpSpeed::HighSpeed);
    let mut opamp2 = OpAmp::new(opamp2_peri, OpAmpSpeed::HighSpeed);
    let mut opamp3 = OpAmp::new(opamp3_peri, OpAmpSpeed::HighSpeed);

    let (opamp1p, opamp1m, opamp2p, opamp2m, opamp3p, opamp3m) = opamp_pins;

    let opamp1out = opamp1.pga_biased_int(opamp1p, opamp1m, OpAmpGain::Mul16);
    let opamp2out = opamp2.pga_biased_int(opamp2p, opamp2m, OpAmpGain::Mul16);
    let opamp3out = opamp3.pga_biased_int(opamp3p, opamp3m, OpAmpGain::Mul16);

    // configure a sequence of adc conversions using ADC1 and DMA1CH1 and ADC2 with DMA1CH2
    let (pin_vbus, pin_bemf1, pin_bemf2, pin_bemf3, pin_poti, pin_ntc) = signal_pins;
    let mut dma1buf: [u16; 8] = [0u16; 8]; // Example buffer size, adjust as needed
    let sequence = [
        (pin_vbus.degrade_adc(), SampleTime::CYCLES24_5),
        (pin_poti.degrade_adc(), SampleTime::CYCLES24_5),
        (pin_ntc.degrade_adc(), SampleTime::CYCLES24_5),
        (opamp1out.degrade_adc(), SampleTime::CYCLES24_5),
    ];

    let mut dma2buf: [u16; 10] = [0u16; 10]; // Example buffer size, adjust as needed
    let sequence2 = [
        (pin_bemf1.degrade_adc(), SampleTime::CYCLES24_5),
        (pin_bemf2.degrade_adc(), SampleTime::CYCLES24_5),
        (pin_bemf3.degrade_adc(), SampleTime::CYCLES24_5),
        (opamp2out.degrade_adc(), SampleTime::CYCLES24_5),
        (opamp3out.degrade_adc(), SampleTime::CYCLES24_5),
    ];

    // degrade_adc() dropped the opamp output handles, which cleared OPAMPEN. here we re-enable them
    for opamp in [pac::OPAMP1, pac::OPAMP2, pac::OPAMP3] {
        opamp.csr().modify(|w| w.set_opampen(true));
    }

    let mut adc1seq = adc1.into_ring_buffered(
        dma1_ch1,
        &mut dma1buf,
        crate::Irqs,
        sequence.into_iter(),
        triggers::TIM1_TRGO,
        Exten::RISING_EDGE,
    );

    let mut adc2seq = adc2.into_ring_buffered(
        dma1_ch2,
        &mut dma2buf,
        crate::Irqs,
        sequence2.into_iter(),
        triggers::TIM1_TRGO,
        Exten::RISING_EDGE,
    );

    adc1seq.start();
    adc2seq.start();

    let mut cnt = 0;

    loop {
        let mut adc1_samples = [0u16; 4]; // Adjust the size based on the number of ADC channels in the sequence
        let mut adc2_samples = [0u16; 5]; // Adjust the size based on the number of ADC channels in the sequence
        let _resses = join(
            adc1seq.read(&mut adc1_samples),
            adc2seq.read(&mut adc2_samples),
        )
        .await;

        let vbus = adc1_samples[0] as f32 * vref / ADC_MAX * (vbus_r1 + vbus_r2) / vbus_r2;
        let bemf1 = adc2_samples[0] as f32 * vref / ADC_MAX * (bemf_r1 + bemf_r2) / bemf_r2;
        let bemf2 = adc2_samples[1] as f32 * vref / ADC_MAX * (bemf_r1 + bemf_r2) / bemf_r2;
        let bemf3 = adc2_samples[2] as f32 * vref / ADC_MAX * (bemf_r1 + bemf_r2) / bemf_r2;
        let poti = Ratio::new::<ratio>(adc1_samples[1] as f32 / ADC_MAX);
        let ntc = temperature_from_adc(adc1_samples[2] as f32, &vref);

        let v_i1 = adc1_samples[3] as f32 * vref / ADC_MAX - v_amp_0a;
        let v_i2 = adc2_samples[3] as f32 * vref / ADC_MAX - v_amp_0a;
        let v_i3 = adc2_samples[4] as f32 * vref / ADC_MAX - v_amp_0a;

        let i1 = v_i1 / r_equivalent;
        let i2 = v_i2 / r_equivalent;
        let i3 = v_i3 / r_equivalent;

        ADC_SAMPLE.signal(AdcSample {
            vbus,
            bemf: [bemf1, bemf2, bemf3],
            i_phase: [i1, i2, i3],
            poti,
            ntc,
        });

        cnt += 1;
        if cnt % 16000 == 0 {
            // avoid printing it all. it overstuffs logging

            // defmt::info!(
            //     "VBUS: {}V,\tBEMF: {}V, {}V, {}V,\tI1: {}A, {}A, {}A,\tPOTI: {}%,\tNTC: {}°C",
            //     vbus.get::<volt>(),
            //     bemf1.get::<volt>(),
            //     bemf2.get::<volt>(),
            //     bemf3.get::<volt>(),
            //     i1.get::<ampere>(),
            //     i2.get::<ampere>(),
            //     i3.get::<ampere>(),
            //     poti.get::<percent>(),
            //     ntc.get::<degree_celsius>()
            // );
        }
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

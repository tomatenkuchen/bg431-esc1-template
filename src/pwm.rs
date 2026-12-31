//! PWM task for controlling complementary PWM signals asynchronously.
//!
//! this module controls complementary PWM signals for motor control.
//! currently it generates a complementary signal on TIM1 channels Ch1, Ch2, and Ch3, and Ch1n, Ch2n, and Ch3n.
//!
//! this is the pinout
//!
//! | Timer | Channel | Pin |
//! |-------|---------|-----|
//! | TIM1  | Ch1     | PA8 |
//! | TIM1  | Ch2     | PA9 |
//! | TIM1  | Ch3     | PA10 |
//! | TIM1  | Ch1n    | PC13 |
//! | TIM1  | Ch2n    | PA12 |
//! | TIM1  | Ch3n    | PB15 |

extern crate uom;

use defmt_rtt as _;
use embassy_stm32::{
    Peri,
    gpio::OutputType,
    peripherals,
    peripherals::{PA8, PA9, PA10, PA12, PB15, PC13, TIM1},
    time::khz,
    timer::{
        Channel,
        complementary_pwm::{ComplementaryPwm, ComplementaryPwmPin},
        low_level::CountingMode,
        simple_pwm::PwmPin,
    },
};
use micromath::F32Ext;
use panic_probe as _;
use uom::si::{
    angle::radian,
    angular_acceleration::radian_per_second_squared,
    angular_velocity::radian_per_second,
    electric_potential::volt,
    f32::{Angle, AngularAcceleration, AngularVelocity, ElectricPotential, Frequency, Time},
    frequency::{hertz, kilohertz},
    ratio::ratio,
};

const SQRT_3: f32 = 1.7320508075688772;

/// symmetric clarke transformation from alpha-beta to abc
/// transforming a 2 dimensional plane back to a 3 phase system.
fn ab2abc(alpha: f32, beta: f32) -> (f32, f32, f32) {
    let a: f32 = alpha;
    let b: f32 = -0.5 * alpha + SQRT_3 / 2. * beta;
    let c: f32 = -0.5 * alpha - SQRT_3 / 2. * beta;
    (a, b, c)
}

/// symmetric park transformation from alpha-beta to d-q. this is a rotation of the alpha-beta plane by theta.
fn ab2dq(alpha: f32, beta: f32, theta: Angle) -> (f32, f32) {
    let (theta_sin, theta_cos) = <f32 as F32Ext>::sin_cos(theta.get::<uom::si::angle::radian>());

    let d: f32 = alpha * theta_cos + beta * theta_sin;
    let q: f32 = -alpha * theta_sin + beta * theta_cos;
    (d, q)
}

/// symmetric park transformation from d-q to alpha-beta. this is the inverse of the ab2dq transformation.
fn dq2ab(d: f32, q: f32, theta: Angle) -> (f32, f32) {
    // don't reinvent the wheel
    ab2dq(d, q, -theta)
}

/// find minimal voltage in a voltage array. helper function for others
fn min_voltage(voltages: [ElectricPotential; 3]) -> ElectricPotential {
    let mut min = voltages[0];
    for v in &voltages[1..] {
        if *v < min {
            min = *v;
        }
    }
    min
}

/// flat120 modulates sets the dominant potential to 0V (for comparison, center's dominant
/// potential is V_bus / 2). this is advantageous for 2 reasons:
/// - one of the 3 half bridges your b6 inverter consists of does not have switching losses
/// - you do not need to feed V_bus back because the dominat voltage is a constant (0V)
/// - your motor phase voltages can be 2/3 of V_bus (instead of V_bus / 2 with center)
/// example
///
/// ```rust
/// use uom::si::f32::ElectricPotential;
/// use uom::si::electric_potential::volt;
/// use libpower::modulation::*;
///
/// fn compute_b6()
/// {
///    let vmot = [ElectricPotential::new::<volt>(1.), ElectricPotential::new::<volt>(-5.), ElectricPotential::new::<volt>(3.)];
///  
///    let res = modulation::flat120(vmot);
///
///    // res should contain voltages between 0V and 12V - as they are accepted by a b6 inverter.
///    //
///    // feed it to your inverter
///    // inverter.set_output(res);
///    
/// }
/// ```
fn flat120(v_phases: [ElectricPotential; 3]) -> [ElectricPotential; 3] {
    // find minimum voltage in motor phases
    let v_min = min_voltage(v_phases);

    [
        v_phases[0] - v_min,
        v_phases[1] - v_min,
        v_phases[2] - v_min,
    ]
}

fn set_voltage(
    pwm: &mut ComplementaryPwm<'static, peripherals::TIM1>,
    v_phases: [ElectricPotential; 3],
    vbus: &ElectricPotential,
) {
    let max_duty = pwm.get_max_duty();
    let duties = v_phases.map(|v| {
        let r = (v / *vbus).get::<ratio>();
        let d = r * max_duty as f32;
        let du32 = d as u32;
        let du32lim = if du32 > max_duty { max_duty } else { du32 };
        du32lim
    });

    pwm.set_duty(Channel::Ch1, duties[0]);
    pwm.set_duty(Channel::Ch2, duties[1]);
    pwm.set_duty(Channel::Ch3, duties[2]);
}

#[embassy_executor::task]
pub async fn pwm_task(
    tim1: Peri<'static, TIM1>,
    pa8: Peri<'static, PA8>,
    pa9: Peri<'static, PA9>,
    pa10: Peri<'static, PA10>,
    pc13: Peri<'static, PC13>,
    pa12: Peri<'static, PA12>,
    pb15: Peri<'static, PB15>,
) {
    // Initialize and spawn the PWM task here, similar to how it's done in main
    let pwmpin1 = PwmPin::new(pa8, OutputType::PushPull);
    let pwmpin2 = PwmPin::new(pa9, OutputType::PushPull);
    let pwmpin3 = PwmPin::new(pa10, OutputType::PushPull);
    let pwmpin1n = ComplementaryPwmPin::new(pc13, OutputType::PushPull);
    let pwmpin2n = ComplementaryPwmPin::new(pa12, OutputType::PushPull);
    let pwmpin3n = ComplementaryPwmPin::new(pb15, OutputType::PushPull);

    let f_pwm = uom::si::frequency::Frequency::new::<uom::si::frequency::kilohertz>(16.);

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
        khz(f_pwm.get::<kilohertz>() as u32),
        CountingMode::EdgeAlignedUp,
    );

    inverter.set_dead_time(50);
    // Retrieve max duty cycle and set initial 50% duty across all three phases
    let max_duty = inverter.get_max_duty();
    let initial_duty = max_duty / 2;

    defmt::info!("Max duty cycle: {}", max_duty);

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

    let v_d = ElectricPotential::new::<volt>(2.5);

    let mut angle = Angle::new::<radian>(0.);
    let mut v = AngularVelocity::new::<radian_per_second>(0.);
    let acceleration = AngularAcceleration::new::<radian_per_second_squared>(1. * 3.1416);

    loop {
        let v_d_new = increase_voltage(&v_d, &v);
        // pwm
        let sample = crate::adc::ADC_SAMPLE.wait().await;

        let ab = dq2ab(v_d_new.get::<volt>(), 0., angle);
        let abc = ab2abc(ab.0, ab.1);
        let abc_v = [
            ElectricPotential::new::<volt>(abc.0),
            ElectricPotential::new::<volt>(abc.1),
            ElectricPotential::new::<volt>(abc.2),
        ];
        let v_modulated = flat120(abc_v);

        set_voltage(&mut inverter, v_modulated, &sample.vbus);

        increase_speed(&mut v, &acceleration, &f_pwm);

        angle += (v / f_pwm).into();
    }
}

fn increase_speed(v: &mut AngularVelocity, a: &AngularAcceleration, f_pwm: &Frequency) {
    let v_max = AngularVelocity::new::<radian_per_second>(50. * 3.1415);

    if *v > v_max {
        // do nothing. already fast enough
        return;
    }

    // integrate acceleration over time
    *v += (*a / *f_pwm).into();
}

fn increase_voltage(voltage: &ElectricPotential, v: &AngularVelocity) -> ElectricPotential {
    let vf_factor =
        ElectricPotential::new::<volt>(0.03) / AngularVelocity::new::<radian_per_second>(1.);
    *voltage + vf_factor * *v
}

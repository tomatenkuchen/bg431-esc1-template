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

use defmt::*;
use defmt_rtt as _;
use embassy_stm32::{
    peripherals,
    timer::{Channel, complementary_pwm::ComplementaryPwm},
};
use embassy_time::Timer;
use micromath::F32Ext;
use panic_probe as _;
use uom::si::{
    electric_potential::volt,
    f32::{Angle, ElectricPotential},
    ratio::ratio,
};

const SQRT_3: f32 = 1.7320508075688772;

/// symmetric clarke transformation from abc to alpha-beta
/// transforming a 3 phase system to a 2 dimensional plane.
fn abc2ab(a: f32, b: f32, _c: f32) -> (f32, f32) {
    let alpha: f32 = a;
    let beta: f32 = a / SQRT_3 + 2. * b / SQRT_3;

    (alpha, beta)
}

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
    vbus: ElectricPotential,
) {
    let max_duty = pwm.get_max_duty();
    for (i, v) in v_phases.iter().enumerate() {
        let duty = (*v / vbus).get::<ratio>() * max_duty as f32;
        match i {
            0 => pwm.set_duty(Channel::Ch1, duty as u32),
            1 => pwm.set_duty(Channel::Ch2, duty as u32),
            2 => pwm.set_duty(Channel::Ch3, duty as u32),
            _ => (),
        }
    }
}

#[embassy_executor::task]
pub async fn pwm_task(mut pwm: ComplementaryPwm<'static, peripherals::TIM1>) {
    let vbus = ElectricPotential::new::<volt>(21.);

    let v_d = ElectricPotential::new::<volt>(1.);

    let mut angle = Angle::new::<uom::si::angle::radian>(0.);

    loop {
        // pwm
        Timer::after_millis(10).await;

        let ab = dq2ab(v_d.get::<volt>(), 0., angle);
        let abc = ab2abc(ab.0, ab.1);
        let abc_v = [
            ElectricPotential::new::<volt>(abc.0),
            ElectricPotential::new::<volt>(abc.1),
            ElectricPotential::new::<volt>(abc.2),
        ];
        let v_modulated = flat120(abc_v);

        set_voltage(&mut pwm, v_modulated, vbus);

        info!("angle: {}", angle.get::<uom::si::angle::radian>());
        angle += Angle::new::<uom::si::angle::radian>(0.1);
    }
}

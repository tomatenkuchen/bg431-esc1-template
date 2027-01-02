//! Hall sensor task for reading the state of three hall sensors asynchronously.
//!
//! The hall sensors are connected to external interrupt pins and are read using the `ExtiInput` interface.
//! The task waits for any edge on the hall sensor pins and logs their states.
//!
//! todo:
//! - [ ] implement rotor state estimator from hall inputs
//! - [ ] detect and react to error states
//!
//! testing angle over hall feedback gives the truth table to get hall output to rotor state correlation
//!
//! |hall 1 | hall 2| hall 3| angle (rad)|
//! | false | false | true  | 0.65 |
//! | true  | false | true  | 1.65 |
//! | true  | false | false | 2.75 |
//! | true  | true  | false | 3.75 |
//! | false | true  | false | 4.75 |
//! | false | true  | true  | 5.85 |
//! |
extern crate uom;

use defmt_rtt as _;
use embassy_futures::select::select3;
use embassy_stm32::{
    Peri,
    exti::ExtiInput,
    gpio::Pull,
    peripherals::{EXTI6, EXTI7, EXTI8, PB6, PB7, PB8},
};
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, signal::Signal};
use embassy_time::Instant;
use panic_probe as _;
use uom::si::{
    angle::{degree, radian},
    angular_velocity::radian_per_second,
    f32::{Angle, AngularVelocity, Time},
    time::microsecond,
};

pub struct HallState {
    pub angle: Angle,
    pub speed: AngularVelocity,
}

pub static HALL_STATE: Signal<CriticalSectionRawMutex, HallState> = Signal::new();

#[embassy_executor::task]
pub async fn hall_task(
    pb6: Peri<'static, PB6>,
    pb7: Peri<'static, PB7>,
    pb8: Peri<'static, PB8>,
    exti6: Peri<'static, EXTI6>,
    exti7: Peri<'static, EXTI7>,
    exti8: Peri<'static, EXTI8>,
) {
    let mut hall1 = ExtiInput::new(pb6, exti6, Pull::None, crate::Irqs);
    let mut hall2 = ExtiInput::new(pb7, exti7, Pull::None, crate::Irqs);
    let mut hall3 = ExtiInput::new(pb8, exti8, Pull::None, crate::Irqs);

    let mut current_sector = hall_to_sector((hall1.is_high(), hall2.is_high(), hall3.is_high()));

    let mut timestamp = Instant::now();

    let mut angle = sector_to_angle(current_sector, (current_sector + 1) % 5);

    loop {
        select3(
            hall1.wait_for_any_edge(),
            hall2.wait_for_any_edge(),
            hall3.wait_for_any_edge(),
        )
        .await;

        let elapsed = timestamp.elapsed();
        timestamp = Instant::now(); // restart timestamp for next measurement

        let new_sector = hall_to_sector((hall1.is_high(), hall2.is_high(), hall3.is_high()));

        // convert sector change to rotor angle
        angle = sector_to_angle(current_sector, new_sector);
        current_sector = new_sector;

        // calculate rotor speed from angle change and elapsed time. every sector change is a 60 degree rotation
        let speed: AngularVelocity = (Angle::new::<degree>(60.0)
            / Time::new::<microsecond>(elapsed.as_micros() as f32))
        .into();

        HALL_STATE.signal(HallState { angle, speed });

        // defmt::info!(
        //     "hall sensors: {}, {}, {}",
        //     hall1.is_high(),
        //     hall2.is_high(),
        //     hall3.is_high()
        // );
    }
}

fn hall_to_sector(state: (bool, bool, bool)) -> i8 {
    match state {
        (false, false, true) => 0,
        (true, false, true) => 1,
        (true, false, false) => 2,
        (true, true, false) => 3,
        (false, true, false) => 4,
        (false, true, true) => 5,
        _ => {
            defmt::error!(
                "Invalid hall sensor state: {}, {}, {}",
                state.0,
                state.1,
                state.2
            );
            -1 // Invalid state
        }
    }
}

fn sector_to_angle(current_sector: i8, new_sector: i8) -> Angle {
    match (current_sector, new_sector) {
        // cw
        (0, 1) => Angle::new::<radian>(1.65),
        (1, 2) => Angle::new::<radian>(2.75),
        (2, 3) => Angle::new::<radian>(3.75),
        (3, 4) => Angle::new::<radian>(4.75),
        (4, 5) => Angle::new::<radian>(5.85),
        (5, 0) => Angle::new::<radian>(0.65),
        // ccw
        (1, 0) => Angle::new::<radian>(2.75),
        (2, 1) => Angle::new::<radian>(3.75),
        (3, 2) => Angle::new::<radian>(4.75),
        (4, 3) => Angle::new::<radian>(5.85),
        (5, 4) => Angle::new::<radian>(0.65),
        (0, 5) => Angle::new::<radian>(1.65),
        _ => {
            defmt::error!(
                "Invalid hall sensor transition: {} -> {}",
                current_sector,
                new_sector
            );
            Angle::new::<radian>(-1.0) // Invalid state
        }
    }
}

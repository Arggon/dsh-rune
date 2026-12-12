//! The spring a floating panel follows back inside the viewport after a
//! release past an edge (port of `engine/spring.ts`). Pure and clock-free:
//! the caller supplies each frame's elapsed time.
//!
//! Included because it is small, pure, and pinned by `spring.client.spec.ts`;
//! `planner`/`geometry` do not depend on it, but the animation unit that
//! follows will. (See the unit report.)

/// One axis of a spring: position and velocity, px and px/s.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringAxis {
    pub position: f64,
    pub velocity: f64,
}

const RESPONSE: f64 = 0.32;
const DAMPING_RATIO: f64 = 0.72;
const OMEGA: f64 = 2.0 * std::f64::consts::PI / RESPONSE;
const SUBSTEP: f64 = 1.0 / 480.0;
const REST_DISTANCE: f64 = 1.0;
const REST_SPEED: f64 = 60.0;

/// Fastest release velocity a return starts with, in pixels per second.
pub const SPRING_MAX_VELOCITY: f64 = 1500.0;
/// A return ends at its target after this long even if still moving.
pub const SPRING_DEADLINE_MS: f64 = 900.0;
/// A frame longer than this is clamped.
pub const SPRING_MAX_FRAME_MS: f64 = 64.0;
/// A gap longer than this ends the return at its target.
pub const SPRING_STALL_MS: f64 = 250.0;

/// Advance one axis by elapsed time, in equal substeps (semi-implicit Euler).
pub fn step_spring(axis: &SpringAxis, target: f64, dt_seconds: f64) -> SpringAxis {
    let steps = ((dt_seconds / SUBSTEP).ceil()).max(1.0) as usize;
    let h = dt_seconds / steps as f64;
    let mut position = axis.position;
    let mut velocity = axis.velocity;
    for _ in 0..steps {
        velocity +=
            (-OMEGA * OMEGA * (position - target) - 2.0 * DAMPING_RATIO * OMEGA * velocity) * h;
        position += velocity * h;
    }
    SpringAxis { position, velocity }
}

/// The velocity an axis starts its return with.
pub fn launch_velocity(position: f64, target: f64, velocity: f64, reach: f64) -> f64 {
    let offset = position - target;
    if offset == 0.0 {
        return 0.0;
    }
    if velocity.signum() != offset.signum() {
        return velocity;
    }
    offset.signum() * velocity.abs().min(OMEGA * (reach - offset.abs()).max(0.0))
}

/// Whether an axis has come to rest at its target.
pub fn spring_settled(axis: &SpringAxis, target: f64) -> bool {
    (axis.position - target).abs() <= REST_DISTANCE && axis.velocity.abs() <= REST_SPEED
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_steps_toward_target_and_settles() {
        let axis = SpringAxis {
            position: 100.0,
            velocity: 0.0,
        };
        let mut current = axis;
        for _ in 0..60 {
            current = step_spring(&current, 0.0, 1.0 / 60.0);
        }
        assert!(current.position.abs() < 5.0, "{current:?}");
        assert!(spring_settled(
            &SpringAxis {
                position: 0.5,
                velocity: 10.0
            },
            0.0
        ));
        assert!(!spring_settled(
            &SpringAxis {
                position: 5.0,
                velocity: 0.0
            },
            0.0
        ));
        assert!(!spring_settled(
            &SpringAxis {
                position: 0.0,
                velocity: 200.0
            },
            0.0
        ));
    }

    #[test]
    fn launch_velocity_caps_outward_speed() {
        assert_eq!(launch_velocity(10.0, 10.0, 500.0, 100.0), 0.0);
        assert_eq!(launch_velocity(110.0, 10.0, -500.0, 200.0), -500.0);
        let capped = launch_velocity(110.0, 10.0, 5000.0, 150.0);
        assert!(
            capped > 0.0 && capped <= SPRING_MAX_VELOCITY * 4.0,
            "{capped}"
        );
        // A zero dt step still returns the axis unchanged-ish (1 substep min)
        let stepped = step_spring(
            &SpringAxis {
                position: 3.0,
                velocity: 0.0,
            },
            3.0,
            0.0,
        );
        assert_eq!(stepped.position, 3.0);
    }
}

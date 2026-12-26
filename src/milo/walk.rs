//! How Milo gets around: he strolls, trots, runs and jumps along his stage.

use std::time::{Duration, Instant};

use super::mood::random;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Gait {
    #[default]
    Stroll,
    Trot,
    Run,
}

impl Gait {
    /// Points a second.
    fn speed(self) -> f32 {
        match self {
            Gait::Stroll => 60.0,
            Gait::Trot => 125.0,
            Gait::Run => 250.0,
        }
    }

    /// How far he gets with each picture of his legs.
    fn stride(self) -> f32 {
        if self == Gait::Stroll { 6.0 } else { 13.0 }
    }
}

/// What he feels like doing when nothing goes on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Whim {
    Go(f32, Gait),
    Jump(u8),
    /// One of his little acts, such as reading or dancing.
    Act,
    Rest,
}

const GRAVITY: f32 = 980.0;
/// Speeds to jump off with. A leap goes about 33 points high.
pub const LEAP: f32 = 255.0;
pub const HOP: f32 = 120.0;
/// High enough to get onto the dock.
pub const VAULT: f32 = 345.0;

pub struct Walk {
    /// From 0 (left) to 1 (right). Empty until he first shows up.
    pub at: Option<f32>,
    goal: f32,
    gait: Gait,
    pub moving: bool,
    pub leftwards: bool,
    /// Distance covered, for his legs.
    gone: f32,
    /// Height above the ground, and how fast he rises.
    high: f32,
    rising: f32,
    /// How high the ground is where he is.
    floor: Option<f32>,
    /// Leaps still to come.
    more: u8,
    next_whim: Instant,
}

impl Walk {
    pub fn new(now: Instant) -> Self {
        Self {
            at: None,
            goal: 0.5,
            gait: Gait::Stroll,
            moving: false,
            leftwards: false,
            gone: 0.0,
            high: 0.0,
            rising: 0.0,
            floor: None,
            more: 0,
            next_whim: now + Duration::from_secs(4),
        }
    }

    pub fn head_for(&mut self, goal: f32, gait: Gait) {
        (self.goal, self.gait) = (goal.clamp(0.0, 1.0), gait);
    }

    pub fn stay(&mut self) {
        self.goal = self.at.unwrap_or(self.goal);
    }

    pub fn airborne(&self) -> bool {
        self.high > 0.0 || self.rising > 0.0
    }

    /// Jumps, unless he is in the air already.
    pub fn jump(&mut self, speed: f32) {
        if !self.airborne() {
            self.rising = speed;
        }
    }

    /// Several leaps in a row.
    pub fn leap(&mut self, times: u8) {
        self.jump(LEAP);
        self.more = times.saturating_sub(1);
    }

    /// Which picture of his legs to show.
    pub fn frame(&self) -> usize {
        (self.gone / self.gait.stride()) as usize
    }

    pub fn running(&self) -> bool {
        self.gait != Gait::Stroll
    }

    /// Something new to do, every few seconds. He stays left of `end`.
    pub fn whim(&mut self, now: Instant, end: f32) -> Option<Whim> {
        if self.moving || self.airborne() {
            self.next_whim = self.next_whim.max(now + Duration::from_millis(900));
            return None;
        }
        if now < self.next_whim {
            return None;
        }
        let luck = random();
        self.next_whim = now + Duration::from_millis(900 + luck % 2600);
        let at = self.at.unwrap_or(0.5);
        // Somewhere else, and not just a step away.
        let far = 0.12 + ((luck >> 8) % 1000) as f32 / 1000.0 * 0.4;
        let left = if at + far > end { true } else { at - far > 0.02 && (luck >> 20).is_multiple_of(2) };
        let goal = (if left { at - far } else { at + far }).clamp(0.0, end);
        Some(match (luck >> 32) % 12 {
            0..=4 => Whim::Go(goal, Gait::Stroll),
            5 | 6 => Whim::Go(goal, Gait::Run),
            7 | 8 => Whim::Jump(1 + (luck >> 40) as u8 % 2),
            9 | 10 => Whim::Act,
            _ => Whim::Rest,
        })
    }

    /// Someone else needs him first.
    pub fn put_off(&mut self, now: Instant) {
        self.next_whim = self.next_whim.max(now + Duration::from_millis(1200));
    }

    /// How far ahead he has to look for a step, to jump up in time. Negative to
    /// the left, and nothing while he stands or flies.
    pub fn ahead(&self) -> Option<f32> {
        let way = self.goal - self.at?;
        (self.moving && !self.airborne()).then(|| self.gait.speed() * 0.17 * way.signum())
    }

    /// Moves on. `floor` is how high the ground is where he is. Returns his
    /// height above it.
    pub fn step(&mut self, width: f32, seconds: f32, still: bool, floor: f32) -> f32 {
        // Where the ground drops away he falls, and where it rises it lifts him.
        let rise = floor - self.floor.replace(floor).unwrap_or(floor);
        self.high = (self.high - rise).max(0.0);
        let at = self.at.get_or_insert(self.goal);
        let left = (self.goal - *at) * width;
        if still {
            *at = self.goal;
            (self.moving, self.high, self.rising, self.more) = (false, 0.0, 0.0, 0);
            return 0.0;
        }
        self.moving = left.abs() >= 2.0;
        if self.moving {
            let step = (self.gait.speed() * seconds).min(left.abs());
            *at += step * left.signum() / width.max(1.0);
            self.gone += step;
            self.leftwards = left < 0.0;
        }
        if self.airborne() {
            self.high += self.rising * seconds;
            self.rising -= GRAVITY * seconds;
            if self.high <= 0.0 {
                (self.high, self.rising) = (0.0, 0.0);
                if self.more > 0 {
                    self.more -= 1;
                    self.rising = LEAP;
                }
            }
        }
        self.high.max(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn he_gets_to_his_goal() {
        let mut walk = Walk::new(Instant::now());
        walk.head_for(0.9, Gait::Run);
        walk.step(800.0, 0.016, false, 0.0);
        walk.head_for(0.1, Gait::Trot);
        for _ in 0..600 {
            walk.step(800.0, 0.016, false, 0.0);
        }
        assert!(!walk.moving && walk.leftwards);
        assert!((walk.at.unwrap() - 0.1).abs() < 0.01);
    }

    #[test]
    fn he_lands_after_each_leap() {
        let mut walk = Walk::new(Instant::now());
        walk.leap(3);
        let (mut highest, mut landings, mut up) = (0.0_f32, 0, false);
        for _ in 0..200 {
            let high = walk.step(800.0, 0.016, false, 0.0);
            highest = highest.max(high);
            landings += (up && high == 0.0) as i32;
            up = high > 0.0;
        }
        assert!((25.0..40.0).contains(&highest), "{highest}");
        assert_eq!(landings, 3);
        assert!(!walk.airborne());
    }

    #[test]
    fn he_gets_onto_the_dock_and_off_again() {
        let mut walk = Walk::new(Instant::now());
        walk.at = Some(0.0);
        for gait in [Gait::Stroll, Gait::Trot, Gait::Run] {
            for goal in [1.0, 0.0] {
                walk.head_for(goal, gait);
                let ground = |x: f32| if (300.0..500.0).contains(&x) { 52.0 } else { 9.0 };
                let mut before = 9.0;
                for _ in 0..1200 {
                    let x = walk.at.unwrap() * 800.0;
                    if walk.ahead().is_some_and(|far| ground(x + far + 16.0 * far.signum()) > ground(x) + 6.0) {
                        walk.jump(VAULT);
                    }
                    let height = ground(x) + walk.step(800.0, 0.016, false, ground(x));
                    // Never pushed up by the step itself.
                    assert!(height - before < 7.0, "{gait:?} {x}: {before} to {height}");
                    before = height;
                }
                assert!(!walk.moving && !walk.airborne());
            }
        }
    }

    #[test]
    fn whims_stay_on_the_stage() {
        let start = Instant::now();
        let mut walk = Walk::new(start);
        for i in 0..500 {
            if let Some(Whim::Go(goal, _)) = walk.whim(start + Duration::from_secs(10 * i), 0.7) {
                assert!((0.0..=0.7).contains(&goal));
                walk.at = Some(goal);
            }
        }
    }
}

//! Pushing the pointer against the corner of the screen, as opposed to merely passing by.
use std::collections::VecDeque;
use std::time::{Duration, Instant};

const WITHIN: Duration = Duration::from_millis(1000);

#[derive(Default)]
pub struct Corner {
    steps: VecDeque<(Instant, f32)>,
    done: bool,
}
impl Corner {
    /// The mouse moved by this much while the pointer was in the corner. Is that a push? Says so only once until `left`.
    pub fn push(&mut self, now: Instant, dx: f32, dy: f32, needs: f32) -> bool {
        self.steps.push_back((now, (-dx).max(-dy).max(0.0)));
        while self.steps.front().is_some_and(|s| now - s.0 > WITHIN) {
            self.steps.pop_front();
        }
        let hard = !self.done && self.steps.iter().map(|s| s.1).sum::<f32>() >= needs;
        self.done |= hard;
        hard
    }
    /// The pointer is somewhere else.
    pub fn left(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Push;

    /// `n` steps of the same length, `ms` apart. Which of them opened?
    fn steps(c: &mut Corner, start: Instant, n: u32, ms: u64, by: (f32, f32), needs: f32) -> Vec<u32> {
        (1..=n).filter(|i| c.push(start + Duration::from_millis(*i as u64 * ms), by.0, by.1, needs)).collect()
    }

    #[test]
    fn a_push_opens_once() {
        let (mut c, t) = (Corner::default(), Instant::now());
        assert_eq!(steps(&mut c, t, 40, 20, (-10.0, 0.0), 100.0), [10]);
        c.left();
        assert_eq!(steps(&mut c, t + Duration::from_secs(1), 10, 20, (0.0, -10.0), 100.0), [10]);
    }
    #[test]
    fn a_slow_one_or_a_wrong_one_does_not() {
        let t = Instant::now();
        assert!(steps(&mut Corner::default(), t, 10, 200, (-10.0, 0.0), 100.0).is_empty());
        assert!(steps(&mut Corner::default(), t, 99, 5, (10.0, 10.0), 100.0).is_empty());
        assert!(steps(&mut Corner::default(), t, 99, 5, (0.0, 0.0), 100.0).is_empty());
    }
    #[test]
    fn how_hard() {
        let t = Instant::now();
        for (push, at) in [(Push::Light, 5), (Push::Normal, 10), (Push::Firm, 20)] {
            assert_eq!(steps(&mut Corner::default(), t, 40, 10, (-10.0, -3.0), push.needs()), [at]);
        }
    }
}

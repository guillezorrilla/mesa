//! One thing done to many at the same time, for what waits on another computer or program.

use std::sync::{Condvar, Mutex, PoisonError};

/// `each` of `all`, each on a thread of its own.
pub fn at_once<T: Send, R: Send>(
    all: impl Iterator<Item = T>,
    each: impl Fn(T) -> R + Sync,
) -> Vec<R> {
    std::thread::scope(|scope| {
        let each = &each;
        let asked: Vec<_> = all.map(|one| scope.spawn(move || each(one))).collect();
        let got = asked.into_iter();
        got.filter_map(|one| one.join().ok()).collect()
    })
}

/// `at_once` that begins the next one only when fewer than `most` run, in the order they are in.
pub fn at_most<T: Send, R: Send>(
    most: usize,
    all: impl Iterator<Item = T> + Send,
    each: impl Fn(T) -> R + Sync,
) -> Vec<R> {
    let left = Mutex::new(all.enumerate());
    let next = || left.lock().unwrap_or_else(PoisonError::into_inner).next();
    let work = |_| {
        let mine = std::iter::from_fn(next);
        mine.map(|(at, one)| (at, each(one))).collect::<Vec<_>>()
    };
    let mut done: Vec<(usize, R)> = at_once(0..most, work).into_iter().flatten().collect();
    done.sort_by_key(|(at, _)| *at);
    done.into_iter().map(|(_, one)| one).collect()
}

/// How many may do one thing at a time, whoever asks in this process.
pub struct Turns {
    left: Mutex<usize>,
    freed: Condvar,
}

/// One turn, given back when it drops.
pub struct Turn<'a>(&'a Turns);

impl Turns {
    pub const fn new(most: usize) -> Turns {
        Turns {
            left: Mutex::new(most),
            freed: Condvar::new(),
        }
    }

    /// Waits for a turn.
    pub fn take(&self) -> Turn<'_> {
        let left = self.left.lock().unwrap_or_else(PoisonError::into_inner);
        let left = self.freed.wait_while(left, |left| *left == 0);
        *left.unwrap_or_else(PoisonError::into_inner) -= 1;
        Turn(self)
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        *self.0.left.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        self.0.freed.notify_one();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use super::*;

    #[test]
    fn no_more_than_the_limit_run_and_the_order_stays() {
        let (now, peak) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let turns = Turns::new(2);
        let busy = |n: usize| {
            peak.fetch_max(now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(5));
            now.fetch_sub(1, Ordering::SeqCst);
            n
        };
        assert_eq!(at_most(3, 0..10, busy), (0..10).collect::<Vec<_>>());
        assert!(peak.swap(0, Ordering::SeqCst) <= 3);
        let turn = |n| {
            let _turn = turns.take();
            busy(n)
        };
        assert_eq!(at_once(0..6, turn).len(), 6);
        assert!(peak.load(Ordering::SeqCst) <= 2);
    }
}

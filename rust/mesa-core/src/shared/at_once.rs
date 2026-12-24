//! One thing done to many at the same time, for what waits on another computer or program.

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

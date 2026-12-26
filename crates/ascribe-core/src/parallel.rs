//! Work split over the machine's cores, with its results in the order of
//! what was asked: a large project's thousands of pages are parsed and read
//! a few at a time by each core, and come out as one thread would give
//! them.

use std::num::NonZero;
use std::sync::atomic::{AtomicUsize, Ordering};

/// `work` done on each of `items`, by as many threads as there are cores,
/// `each` items at a time: the results in `items`' order. Each thread takes
/// the next `each` items when it's done with the ones before, so a slow
/// part holds up no other. With one core, or `each` items or fewer, it's
/// done on this thread.
///
/// `work` takes a run of up to `each` items and gives a result for each, in
/// order, so a run can share what its items have in common.
pub fn map_runs<T, R>(
    items: &[T],
    each: usize,
    work: impl Fn(&[T]) -> Vec<R> + Sync,
) -> Vec<R>
where
    T: Sync,
    R: Send,
{
    let runs: Vec<&[T]> = items.chunks(each.max(1)).collect();
    let threads = std::thread::available_parallelism()
        .map_or(1, NonZero::get)
        .min(runs.len());
    if threads <= 1 {
        return runs.into_iter().flat_map(&work).collect();
    }
    let next = AtomicUsize::new(0);
    let mut done: Vec<(usize, Vec<R>)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let n = next.fetch_add(1, Ordering::Relaxed);
                        let Some(run) = runs.get(n) else {
                            break done;
                        };
                        done.push((n, work(run)));
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| {
                // A panic in `work` is this thread's, as it would be
                // without threads.
                worker
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            })
            .collect()
    });
    done.sort_unstable_by_key(|(n, _)| *n);
    done.into_iter().flat_map(|(_, results)| results).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_results_are_in_the_order_of_the_items() {
        let items: Vec<usize> = (0..1000).collect();
        let doubled = map_runs(&items, 7, |run| run.iter().map(|n| n * 2).collect());
        let expected: Vec<usize> = items.iter().map(|n| n * 2).collect();
        assert_eq!(doubled, expected);
    }

    #[test]
    fn no_items_give_no_results() {
        let none: Vec<u8> = map_runs(&[] as &[u8], 4, |run| run.to_vec());
        assert!(none.is_empty());
    }
}

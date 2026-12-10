//! Cuts a failing list of actions down to a short one that still fails.

/// The most replays one shrink may cost: each replay runs the program.
const MOST_TRIES: usize = 300;

/// A shorter list than `items` for which `fails` still holds, if one is
/// found within [`MOST_TRIES`] tries of `fails`. First it drops halves,
/// then quarters, and so on down to single items, as long as any drop
/// keeps the failure.
pub fn shrink<T: Clone>(items: Vec<T>, mut fails: impl FnMut(&[T]) -> bool) -> Vec<T> {
    let mut items = items;
    let mut tries = 0;
    let mut chunk = items.len().div_ceil(2).max(1);
    loop {
        let mut dropped = false;
        let mut start = 0;
        while start < items.len() && tries < MOST_TRIES {
            let end = (start + chunk).min(items.len());
            let candidate: Vec<T> = items[..start].iter().chain(&items[end..]).cloned().collect();
            tries += 1;
            if fails(&candidate) {
                items = candidate;
                dropped = true;
            } else {
                start = end;
            }
        }
        if tries >= MOST_TRIES || (chunk == 1 && !dropped) {
            return items;
        }
        if !dropped {
            chunk = chunk.div_ceil(2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrinking_keeps_only_what_the_failure_needs() {
        let items: Vec<u32> = (0..100).collect();
        let short = shrink(items, |list| list.contains(&17) && list.contains(&80));
        assert_eq!(short, [17, 80]);
    }

    #[test]
    fn a_failure_that_needs_an_order_keeps_it() {
        let items: Vec<u32> = (0..40).collect();
        let needs = |list: &[u32]| {
            let first = list.iter().position(|item| *item == 3);
            let then = list.iter().position(|item| *item == 30);
            matches!((first, then), (Some(a), Some(b)) if a < b)
        };
        assert_eq!(shrink(items, needs), [3, 30]);
    }
}

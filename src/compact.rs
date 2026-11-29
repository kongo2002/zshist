use std::collections::HashMap;

use crate::store::Entry;

const DAY: i64 = 86_400;
const WEEK: i64 = 7 * DAY;
const MONTH: i64 = 30 * DAY;

/// Bucket width for an entry of the given age; `None` means keep every entry.
fn bucket_width(age: i64) -> Option<i64> {
    if age < DAY {
        None
    } else if age < WEEK {
        Some(DAY)
    } else if age < MONTH {
        Some(WEEK)
    } else {
        Some(MONTH)
    }
}

/// Thins out repeated `(command, dir)` pairs: one survivor per time bucket,
/// with buckets growing coarser with age. Survivors are the newest entry of
/// their bucket and absorb the dropped entries' counts. Input order is kept.
pub fn compact(entries: &[Entry], now: i64) -> Vec<Entry> {
    let mut survivors: HashMap<(&str, &str, i64, i64), usize> = HashMap::new();
    let mut kept: Vec<Option<Entry>> = vec![None; entries.len()];
    for (i, e) in entries.iter().enumerate().rev() {
        let Some(width) = bucket_width(now - e.t) else {
            kept[i] = Some(e.clone());
            continue;
        };
        // Absolute buckets (not age-relative) keep repeated runs stable.
        let key = (e.c.as_str(), e.d.as_str(), width, e.t.div_euclid(width));
        match survivors.get(&key) {
            Some(&j) => {
                if let Some(s) = kept[j].as_mut() {
                    s.n += e.n;
                }
            }
            None => {
                survivors.insert(key, i);
                kept[i] = Some(e.clone());
            }
        }
    }
    kept.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_000 * DAY;

    fn entry(t: i64, d: &str, c: &str) -> Entry {
        Entry {
            t,
            d: d.to_string(),
            x: 0,
            c: c.to_string(),
            m: 0,
            n: 1,
        }
    }

    #[test]
    fn keeps_everything_within_last_day() {
        let entries: Vec<_> = (0..5).map(|i| entry(NOW - i * 60, "/a", "ls")).collect();
        assert_eq!(compact(&entries, NOW), entries);
    }

    #[test]
    fn collapses_same_day_keeping_newest_with_count() {
        let day_start = NOW - 3 * DAY;
        let entries = vec![
            entry(day_start + 10, "/a", "ls"),
            entry(day_start + 20, "/a", "ls"),
            entry(day_start + 30, "/a", "ls"),
        ];
        let got = compact(&entries, NOW);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].t, day_start + 30);
        assert_eq!(got[0].n, 3);
    }

    #[test]
    fn buckets_coarsen_with_age() {
        let entries = vec![
            entry(NOW - 200 * DAY, "/a", "ls"),
            entry(NOW - 199 * DAY, "/a", "ls"),
            entry(NOW - 20 * DAY, "/a", "ls"),
            entry(NOW - 19 * DAY, "/a", "ls"),
        ];
        let got = compact(&entries, NOW);
        assert_eq!(got.len(), 2);
        assert_eq!(got.iter().map(|e| e.n).sum::<u64>(), 4);
    }

    #[test]
    fn distinct_dirs_and_commands_are_separate() {
        let t = NOW - 3 * DAY;
        let entries = vec![
            entry(t, "/a", "ls"),
            entry(t + 1, "/b", "ls"),
            entry(t + 2, "/a", "pwd"),
        ];
        assert_eq!(compact(&entries, NOW), entries);
    }

    #[test]
    fn preserves_order_and_is_idempotent() {
        let entries = vec![
            entry(NOW - 40 * DAY, "/a", "ls"),
            entry(NOW - 40 * DAY + 5, "/a", "pwd"),
            entry(NOW - 40 * DAY + 10, "/a", "ls"),
            entry(NOW - 10, "/a", "ls"),
        ];
        let once = compact(&entries, NOW);
        assert_eq!(
            once.iter().map(|e| e.c.as_str()).collect::<Vec<_>>(),
            vec!["pwd", "ls", "ls"]
        );
        assert_eq!(compact(&once, NOW), once);
    }
}

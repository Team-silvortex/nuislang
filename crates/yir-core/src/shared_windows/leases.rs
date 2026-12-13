//! Split non-overlapping regions once. A region crossing a write boundary
//! stays with the worker receipt until its Data export has committed.
use super::*;

#[derive(Default)]
pub struct WindowPool<'a> {
    pending: BTreeMap<&'a str, Slot>,
    available: BTreeMap<usize, &'a mut [i64]>,
    frozen: BTreeMap<usize, &'a [i64]>,
}

struct Slot {
    base: usize,
    range: Range<usize>,
    write: bool,
}

pub struct WindowLease<'a> {
    slot: Slot,
    region: Region<'a>,
}

enum Region<'a> {
    Exclusive(&'a mut [i64]),
    Frozen(&'a [i64]),
}

impl OrderedWindows {
    pub fn partition(&mut self) -> WindowPool<'_> {
        let mut pool = WindowPool::default();
        let mut ordered: Vec<_> = self.0.routes.iter().collect();
        ordered.sort_unstable_by_key(|(_, r)| r.start);
        let mut rest = self.0.buffer.elements.as_mut_slice();
        let mut offset = 0;
        let mut routes = ordered.into_iter().peekable();
        while let Some((_, first)) = routes.peek() {
            let base = first.start;
            let mut end = first.end;
            while let Some((family, range)) = routes.next_if(|(_, r)| r.start < end) {
                end = end.max(range.end);
                pool.pending.insert(
                    family.as_str(),
                    Slot {
                        base,
                        range: range.start - base..range.end - base,
                        write: !self.0.readers.contains(family),
                    },
                );
            }
            let (_, tail) = rest.split_at_mut(base - offset);
            let (region, tail) = tail.split_at_mut(end - base);
            pool.available.insert(base, region);
            rest = tail;
            offset = end;
        }
        pool
    }
}

impl<'a> WindowPool<'a> {
    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    /// A future writer can connect otherwise independent ready readers.
    /// Wait for the region, not for every worker in the graph.
    pub fn blocked(&self, family: &str) -> bool {
        self.pending.get(family).is_some_and(|slot| {
            !self.available.contains_key(&slot.base) && !self.frozen.contains_key(&slot.base)
        })
    }

    pub fn take(&mut self, family: &str) -> Result<WindowLease<'a>, String> {
        if self.blocked(family) {
            return Err("GLM: window still in flight".into());
        }
        let slot = self
            .pending
            .remove(family)
            .ok_or("GLM: missing or reused window")?;
        let base = slot.base;
        // Once there are no future writers, all remaining readers can share
        // the committed region, including overlapping read-only intervals.
        let region = if let Some(words) = self.frozen.get(&base) {
            Region::Frozen(words)
        } else {
            let words = self
                .available
                .remove(&base)
                .ok_or("GLM: window still in flight")?;
            if slot.write || self.pending.values().any(|s| s.base == base && s.write) {
                Region::Exclusive(words)
            } else {
                self.frozen.insert(base, words);
                Region::Frozen(words)
            }
        };
        Ok(WindowLease { slot, region })
    }

    pub fn committed(&mut self, lease: WindowLease<'a>) {
        if let Region::Exclusive(words) = lease.region {
            self.available.insert(lease.slot.base, words);
        }
    }
}

impl WindowLease<'_> {
    pub fn start(&self) -> usize {
        self.slot.base + self.slot.range.start
    }

    pub fn words(&self) -> &[i64] {
        let region: &[i64] = match &self.region {
            Region::Frozen(words) => words,
            Region::Exclusive(words) => words,
        };
        &region[self.slot.range.clone()]
    }

    pub fn output(&mut self) -> Option<&mut [i64]> {
        match &mut self.region {
            Region::Exclusive(words) if self.slot.write => {
                Some(&mut words[self.slot.range.clone()])
            }
            _ => None,
        }
    }
}

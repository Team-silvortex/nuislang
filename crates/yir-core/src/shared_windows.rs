//! The frame owns the routing table. A worker gets only its bounded lease.
use crate::HeapBuffer;
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
    sync::Arc,
};
mod leases;
pub use leases::WindowLease;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedWindows {
    buffer: Arc<HeapBuffer>,
    routes: Arc<BTreeMap<String, Range<usize>>>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ReadWindow {
    buffer: Arc<HeapBuffer>,
    range: Range<usize>,
}

/// Unlike a Data value this owner is neither cloneable nor stored in the
/// execution state. The coordinator lends the partitions to scoped workers.
pub struct WriteWindows {
    buffer: HeapBuffer,
    routes: BTreeMap<String, Range<usize>>,
    readers: BTreeSet<String>,
}

/// Only windows checked against the caller's clock may enter the executor.
pub struct OrderedWindows(WriteWindows);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowAccess {
    Read,
    Write,
}

fn checked_routes<S: Into<String>>(
    len: usize,
    windows: impl IntoIterator<Item = (S, Range<usize>)>,
) -> Result<BTreeMap<String, Range<usize>>, String> {
    let mut routes = BTreeMap::new();
    for (family, range) in windows {
        let family = family.into();
        if family.is_empty() || range.is_empty() || range.end > len {
            return Err(format!("invalid Buffer window for {family}: {range:?}"));
        }
        if routes.insert(family.clone(), range).is_some() {
            return Err(format!("duplicate Buffer window for {family}"));
        }
    }
    if routes.len() < 2 {
        return Err("Buffer windows require at least two consumers".into());
    }
    Ok(routes)
}

impl WriteWindows {
    pub fn buffer<S: Into<String>>(
        owner: HeapBuffer,
        windows: impl IntoIterator<Item = (S, Range<usize>)>,
    ) -> Result<Self, String> {
        Self::build(
            owner,
            windows
                .into_iter()
                .map(|(name, range)| (name, WindowAccess::Write, range)),
        )
    }

    pub fn mixed<S: Into<String>>(
        owner: HeapBuffer,
        windows: impl IntoIterator<Item = (S, WindowAccess, Range<usize>)>,
    ) -> Result<Self, String> {
        let result = Self::build(owner, windows)?;
        if result.readers.is_empty() || result.readers.len() == result.routes.len() {
            return Err("mixed Buffer requires both read and write windows".into());
        }
        Ok(result)
    }

    fn build<S: Into<String>>(
        owner: HeapBuffer,
        windows: impl IntoIterator<Item = (S, WindowAccess, Range<usize>)>,
    ) -> Result<Self, String> {
        let mut readers = BTreeSet::new();
        let routes = checked_routes(
            owner.elements.len(),
            windows.into_iter().map(|(family, access, range)| {
                let family = family.into();
                if access == WindowAccess::Read {
                    readers.insert(family.clone());
                }
                (family, range)
            }),
        )?;
        let mut ordered: Vec<_> = routes
            .iter()
            .filter(|(name, _)| !readers.contains(*name))
            .map(|(_, range)| range)
            .collect();
        ordered.sort_unstable_by_key(|r| r.start);
        if ordered.windows(2).any(|pair| pair[0].end > pair[1].start) {
            return Err("GLM: overlapping Buffer write windows".into());
        }
        Ok(Self {
            buffer: owner,
            routes,
            readers,
        })
    }

    pub fn consumers(&self) -> impl Iterator<Item = &str> {
        self.routes.keys().map(String::as_str)
    }

    pub fn writes(&self, name: &str) -> bool {
        self.routes.contains_key(name) && !self.readers.contains(name)
    }

    /// Layout order is not a happens-before witness.
    pub fn validate_order(
        self,
        precedes: impl Fn(&str, &str) -> bool,
    ) -> Result<OrderedWindows, String> {
        for reader in &self.readers {
            let read = &self.routes[reader];
            for (writer, write) in &self.routes {
                if self.writes(writer)
                    && read.start < write.end
                    && write.start < read.end
                    && !precedes(writer, reader)
                    && !precedes(reader, writer)
                {
                    return Err(format!(
                        "GLM: unordered Buffer read/write overlap: {reader}, {writer}"
                    ));
                }
            }
        }
        Ok(OrderedWindows(self))
    }
}

impl OrderedWindows {
    pub fn into_buffer(self) -> HeapBuffer {
        self.0.buffer
    }
}

impl SharedWindows {
    /// Ranges are nonempty half-open word intervals; overlap is intentional.
    pub fn buffer<S: Into<String>>(
        owner: HeapBuffer,
        windows: impl IntoIterator<Item = (S, Range<usize>)>,
    ) -> Result<Self, String> {
        let routes = checked_routes(owner.elements.len(), windows)?;
        Ok(Self {
            buffer: Arc::new(owner),
            routes: Arc::new(routes),
        })
    }

    pub fn readers(&self) -> impl Iterator<Item = &str> {
        self.routes.keys().map(String::as_str)
    }

    pub fn for_reader(&self, family: &str) -> Result<ReadWindow, String> {
        let range = self
            .routes
            .get(family)
            .ok_or_else(|| format!("missing Buffer window for {family}"))?;
        Ok(ReadWindow {
            buffer: self.buffer.clone(),
            range: range.clone(),
        })
    }

    pub fn release(self) -> Result<(), String> {
        let buffer =
            Arc::try_unwrap(self.buffer).map_err(|_| "shared Buffer still has live windows")?;
        drop(buffer);
        Ok(())
    }
}

impl ReadWindow {
    pub fn start(&self) -> usize {
        self.range.start
    }

    pub fn words(&self) -> &[i64] {
        &self.buffer.elements[self.range.clone()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn buffer() -> HeapBuffer {
        HeapBuffer {
            elements: vec![5, -4, 7, 9],
        }
    }

    #[test]
    fn overlapping_leases_pin_the_same_storage_until_the_last_exit() {
        let owner = SharedWindows::buffer(buffer(), [("a", 0..3), ("b", 2..4)]).unwrap();
        let witness = Arc::downgrade(&owner.buffer);
        let first = owner.for_reader("a").unwrap();
        let last = owner.for_reader("b").unwrap();
        assert!(owner.for_reader("c").is_err());
        assert_eq!(first.words(), [5, -4, 7]);
        assert!(std::ptr::eq(&first.words()[2], &last.words()[0]));
        drop(first);
        assert_eq!(witness.strong_count(), 2);
        assert_eq!(last.words(), [7, 9]);
        drop(last);
        owner.release().unwrap();
        assert!(witness.upgrade().is_none());
    }

    #[test]
    fn writers_are_disjoint_even_when_route_order_differs_from_range_order() {
        for right in [0..2, 1..3, 0..4, 1..2] {
            assert!(WriteWindows::buffer(buffer(), [("z", 0..2), ("a", right)]).is_err());
        }
        let mut owner = WriteWindows::buffer(buffer(), [("z", 0..1), ("a", 2..3), ("b", 3..4)])
            .unwrap()
            .validate_order(|_, _| false)
            .unwrap();
        let mut windows = owner.partition();
        for (name, value) in [("b", 20), ("a", 10), ("z", 30)] {
            windows.take(name).unwrap().output().unwrap().fill(value);
        }
        drop(windows);
        assert_eq!(owner.into_buffer().elements, [30, -4, 10, 20]);
    }

    #[test]
    fn handoffs_require_each_conflict_to_be_ordered_but_not_unrelated_routes() {
        use WindowAccess::*;
        let routes = || {
            WriteWindows::mixed(
                buffer(),
                [
                    ("first", Read, 0..2),
                    ("second", Read, 1..3),
                    ("writer", Write, 1..2),
                    ("independent", Write, 3..4),
                ],
            )
            .unwrap()
        };
        assert!(routes()
            .validate_order(|a, b| (a, b) == ("first", "writer"))
            .is_err());
        let mut owner = routes().validate_order(|_, b| b == "writer").unwrap();
        let mut windows = owner.partition();
        let mut first = windows.take("first").unwrap();
        assert!(first.output().is_none());
        assert!(windows.blocked("second"));
        assert!(windows.take("second").is_err());
        assert!(!windows.blocked("independent"));
        let mut other = windows.take("independent").unwrap();
        windows.committed(first);
        let second = windows.take("second").unwrap();
        assert_eq!(second.words(), [-4, 7]);
        assert!(windows.blocked("writer"));
        windows.committed(second);
        let mut writer = windows.take("writer").unwrap();
        writer.output().unwrap().fill(11);
        other.output().unwrap().fill(22);
        windows.committed(other);
        windows.committed(writer);
        assert!(windows.is_empty());
        assert_eq!(owner.into_buffer().elements, [5, 11, 7, 22]);
    }

    #[test]
    fn committed_writer_can_fan_out_to_concurrent_readers() {
        use WindowAccess::*;
        let mut owner = WriteWindows::mixed(
            buffer(),
            [
                ("writer", Write, 1..3),
                ("a", Read, 0..3),
                ("b", Read, 2..4),
            ],
        )
        .unwrap()
        .validate_order(|a, _| a == "writer")
        .unwrap();
        let mut windows = owner.partition();
        let mut writer = windows.take("writer").unwrap();
        writer.output().unwrap().fill(42);
        assert!(windows.blocked("a"));
        windows.committed(writer);
        let mut a = windows.take("a").unwrap();
        let mut b = windows.take("b").unwrap();
        assert!(a.output().is_none() && b.output().is_none());
        assert_eq!(a.words(), [5, 42, 42]);
        assert_eq!(b.words(), [42, 9]);
        assert!(std::ptr::eq(&a.words()[2], &b.words()[0]));
    }

    #[test]
    fn invalid_routes_never_create_an_input() {
        for end in [0, 1, 5, usize::MAX] {
            assert!(SharedWindows::buffer(buffer(), [("a", 1..end), ("b", 0..2)]).is_err());
        }
        assert!(SharedWindows::buffer(buffer(), [("a", 0..1)]).is_err());
        assert!(SharedWindows::buffer(buffer(), [("a", 0..1), ("a", 1..2)]).is_err());
    }
}

//! An optional, immutable byte snapshot scoped to one synchronous session run.
use std::cell::RefCell;

mod source_rows;
pub use source_rows::export_selected;

pub const MAX_BYTES: usize = 1024 * 1024;
thread_local! {
    static INPUT: RefCell<Option<Box<[u8]>>> = const { RefCell::new(None) };
}

pub fn at(index: i64) -> i64 {
    INPUT.with_borrow(|input| {
        usize::try_from(index)
            .ok()
            .and_then(|i| input.as_ref()?.get(i))
            .map_or(-1, |&b| i64::from(b))
    })
}

struct Restore {
    previous: Option<Box<[u8]>>,
    keep_current: bool,
}

impl Drop for Restore {
    fn drop(&mut self) {
        if !self.keep_current {
            INPUT.set(self.previous.take());
        }
    }
}

fn install(bytes: Option<Box<[u8]>>) -> Result<Restore, String> {
    if bytes.as_ref().is_some_and(|b| b.len() > MAX_BYTES) {
        return Err("session input exceeds its byte limit".into());
    }
    Ok(Restore {
        previous: INPUT.replace(bytes),
        keep_current: false,
    })
}

pub fn scoped<R>(bytes: Option<Box<[u8]>>, run: impl FnOnce() -> R) -> Result<R, String> {
    let _restore = install(bytes)?;
    Ok(run())
}

pub fn attached() -> bool {
    INPUT.with_borrow(Option::is_some)
}

/// Retain the candidate inside the existing session only after the caller commits.
pub fn try_replacement<E: From<String>>(
    bytes: Box<[u8]>,
    deliver: impl FnOnce() -> Result<bool, E>,
) -> Result<(), E> {
    if !attached() {
        return Err(String::from("input replacement requires an attached session").into());
    }
    let mut guard = install(Some(bytes))?;
    guard.keep_current = deliver()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_committed_replacements_survive_the_event() {
        let attempt = |value: u8, result: Result<bool, String>| {
            try_replacement(Box::new([value]), || {
                assert_eq!(at(0), i64::from(value));
                result
            })
        };
        assert!(attempt(2, Ok(true)).is_err());
        scoped(Some(Box::new([1])), || {
            attempt(2, Ok(true)).unwrap();
            attempt(3, Ok(false)).unwrap();
            assert_eq!(at(0), 2);
            assert!(attempt(4, Err("delivery failed".into())).is_err());
            assert_eq!(at(0), 2);
        })
        .unwrap();
        assert!(!attached());
    }
    #[test]
    fn reads_are_bounded_and_nested_scopes_do_not_leak() {
        scoped(Some(Box::new([0, 255])), || {
            assert_eq!([at(-1), at(0), at(1), at(2)], [-1, 0, 255, -1]);
            scoped(None, || assert_eq!(at(1), -1)).unwrap();
            assert_eq!(std::thread::spawn(|| at(1)).join().unwrap(), -1);
            let _ = std::panic::catch_unwind(|| scoped(Some(Box::new([7])), || panic!()));
            assert_eq!(at(1), 255);
        })
        .unwrap();
        assert_eq!(at(1), -1);
    }
}

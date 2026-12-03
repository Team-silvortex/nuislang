//! An optional, immutable byte snapshot scoped to one synchronous session run.
use std::cell::RefCell;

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

pub fn scoped<R>(bytes: Option<Box<[u8]>>, run: impl FnOnce() -> R) -> Result<R, String> {
    if bytes.as_ref().is_some_and(|b| b.len() > MAX_BYTES) {
        return Err("session input exceeds its byte limit".into());
    }
    struct Restore(Option<Box<[u8]>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            INPUT.set(self.0.take());
        }
    }
    let _restore = Restore(INPUT.replace(bytes));
    Ok(run())
}

#[cfg(test)]
mod tests {
    use super::*;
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

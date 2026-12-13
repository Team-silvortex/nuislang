//! Bounded, stream-local storage. Adapters keep the ticket private alongside
//! the owned payload, exposing only a borrow to their consumer.
use std::{
    sync::mpsc::{self, Receiver, SyncSender, TryRecvError},
    time::Duration,
};

pub struct BufferPool<T> {
    available: Receiver<T>,
    origin: SyncSender<T>,
}

/// Dropping this capability retires the slot. No implicit refund on errors.
#[must_use]
pub struct ReturnTicket<T>(SyncSender<T>);

impl<T> ReturnTicket<T> {
    pub fn release(self, value: T) -> Result<(), String> {
        self.0.try_send(value).map_err(|error| match error {
            mpsc::TrySendError::Disconnected(_) => "frame buffer pool closed".into(),
            mpsc::TrySendError::Full(_) => "unexpected full frame buffer pool".into(),
        })
    }
}

impl<T> BufferPool<T> {
    pub fn new(
        slots: usize,
        mut allocate: impl FnMut() -> Result<T, String>,
    ) -> Result<Self, String> {
        if slots == 0 {
            return Err("empty frame buffer pool".into());
        }
        let (origin, available) = mpsc::sync_channel(slots);
        for _ in 0..slots {
            origin
                .send(allocate()?)
                .map_err(|_| "frame buffer pool closed")?;
        }
        Ok(Self { origin, available })
    }

    /// None means poll only. A caller with live worker receipts to drain
    /// must not block waiting for a consumer return.
    pub fn acquire(&self, wait: Option<Duration>) -> Result<Option<(T, ReturnTicket<T>)>, String> {
        let value = match self.available.try_recv() {
            Ok(value) => value,
            Err(TryRecvError::Empty) => match wait {
                None => return Ok(None),
                Some(t) if t.is_zero() => {
                    return Err("frame buffer pool exhausted: explicit return required".into())
                }
                Some(t) => self
                    .available
                    .recv_timeout(t)
                    .map_err(|_| "frame buffer return timed out")?,
            },
            Err(TryRecvError::Disconnected) => return Err("frame buffer pool closed".into()),
        };
        Ok(Some((value, ReturnTicket(self.origin.clone()))))
    }
}

//! Fixed storage for one stream. The return channel is also the pool identity:
//! an old consumer cannot inject a slot into another run of the same NSB.
use super::*;
use std::{ops::Range, time::Duration};
use yir_core::buffer_pool::{BufferPool, ReturnTicket};

pub struct FrameBufferPool {
    slots: usize,
    storage: BufferPool<HeapBuffer>,
    windows: Vec<(String, WindowAccess, Range<usize>)>,
    timeout: Duration,
}

/// The consumer owns this allocation, not just a slot number. Dropping the
/// frame discards it; only `return_buffer` restores capacity to the stream.
#[must_use = "explicitly return the buffer to reuse it"]
pub struct PooledFrame {
    call: DeviceCall,
    ticket: ReturnTicket<HeapBuffer>,
}

impl PooledFrame {
    pub fn call(&self) -> &DeviceCall {
        &self.call
    }

    pub fn words(&self) -> &[i64] {
        &self.call.buffer.as_ref().expect("pooled output").elements
    }

    /// Move the original Buffer back exactly once. No foreign allocation,
    /// generation number or mutable view can be supplied by a caller.
    pub fn return_buffer(self) -> Result<(), String> {
        let buffer = self.call.buffer.ok_or("missing pooled output")?;
        self.ticket.release(buffer)
    }
}

impl FrameBufferPool {
    /// Allocate fixed-size i64 word buffers up front. The slot count also
    /// bounds outstanding frames, including results retained by consumers.
    pub fn new<S: Into<String>>(
        slots: usize,
        words: usize,
        windows: impl IntoIterator<Item = (S, WindowAccess, Range<usize>)>,
    ) -> Result<Self, String> {
        if !(1..=MAX_FRAMES_IN_FLIGHT).contains(&slots) || words == 0 {
            return Err(format!(
                "expected 1..={MAX_FRAMES_IN_FLIGHT} nonempty frame buffers"
            ));
        }
        words
            .checked_mul(size_of::<i64>())
            .and_then(|bytes| bytes.checked_mul(slots))
            .ok_or("frame buffer pool size overflow")?;
        let windows: Vec<_> = windows
            .into_iter()
            .map(|(name, mode, range)| (name.into(), mode, range))
            .collect();
        if !windows
            .iter()
            .any(|(_, mode, _)| *mode == WindowAccess::Write)
        {
            return Err("pooled frames require a Buffer writer".into());
        }
        let storage = BufferPool::new(slots, || {
            let mut elements = Vec::new();
            elements
                .try_reserve_exact(words)
                .map_err(|_| "cannot allocate frame buffer")?;
            elements.resize(words, 0);
            Ok(HeapBuffer { elements })
        })?;
        Ok(Self {
            slots,
            storage,
            windows,
            timeout: Duration::ZERO,
        })
    }

    /// By default exhaustion fails rather than hanging a synchronous consumer.
    /// An asynchronous consumer can opt into a bounded wait when no other
    /// outstanding frame can still be delivered.
    pub fn with_return_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    fn input(&self, buffer: HeapBuffer) -> Result<DeviceInput, String> {
        if self
            .windows
            .iter()
            .any(|(_, access, _)| *access == WindowAccess::Read)
        {
            DeviceInput::buffer_mixed(buffer, self.windows.iter().cloned())
        } else {
            DeviceInput::buffer_writes(
                buffer,
                self.windows
                    .iter()
                    .map(|(name, _, range)| (name.clone(), range.clone())),
            )
        }
    }
}

impl DeviceImage {
    /// A successful callback does not imply return. The recipient may hold
    /// the result across deliveries or send it to a separate consumer.
    pub fn run_pooled_frames(
        self,
        pool: FrameBufferPool,
        count: usize,
        mut prepare: impl FnMut(usize, &mut [i64]) -> Result<(), String>,
        mut deliver: impl FnMut(usize, PooledFrame) -> Result<(), String>,
    ) -> Result<(), String> {
        self.pipeline(
            pool.slots,
            None,
            |index, idle| {
                if index == count {
                    return Ok(None);
                }
                let Some((mut buffer, ticket)) =
                    pool.storage.acquire(idle.then_some(pool.timeout))?
                else {
                    return Ok(None);
                };
                // A producer may fill only part of the frame, including gaps
                // outside every device window. Never expose the previous image.
                buffer.elements.fill(0);
                prepare(index, &mut buffer.elements)?;
                pool.input(buffer).map(|input| Some((input, ticket)))
            },
            |index, call, ticket| {
                if call.buffer.is_none() {
                    return Err("device did not return its pooled Buffer".into());
                }
                deliver(index, PooledFrame { call, ticket })
            },
        )
    }
}

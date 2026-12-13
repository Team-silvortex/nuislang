//! Bounded frame admission. A completed frame owns its delivery slot until
//! the entire preceding prefix has been delivered, including stalled frames.
use super::*;
use std::{collections::BTreeMap, panic::AssertUnwindSafe, sync::mpsc, thread};

pub const MAX_FRAMES_IN_FLIGHT: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameEvent<'a> {
    Device(DeviceEvent<'a>),
    /// The coordinator received this frame. It may still be waiting for its turn.
    Ready,
    Failed,
}

pub(super) type FrameObserver = Arc<dyn Fn(usize, FrameEvent<'_>) + Send + Sync>;

impl DeviceImage {
    /// Run independent inputs from a single admitted image. Delivery consumes
    /// the original output in input order, on the calling thread. A failed
    /// frame or sink stops delivery at that index and drains admitted work.
    pub fn run_frames(
        self,
        inputs: impl IntoIterator<Item = DeviceInput>,
        depth: usize,
        mut deliver: impl FnMut(usize, DeviceCall) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut inputs = inputs.into_iter().fuse();
        self.pipeline(
            depth,
            None,
            |_, _| Ok(inputs.next().map(|v| (v, ()))),
            |i, call, ()| deliver(i, call),
        )
    }

    /// Ordinals are zero-based and local to this invocation. Device events
    /// execute inline; Ready and Failed run on the delivery thread.
    pub fn run_frames_observed(
        self,
        inputs: impl IntoIterator<Item = DeviceInput>,
        depth: usize,
        observe: impl Fn(usize, FrameEvent<'_>) + Send + Sync + 'static,
        mut deliver: impl FnMut(usize, DeviceCall) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut inputs = inputs.into_iter().fuse();
        self.pipeline(
            depth,
            Some(Arc::new(observe)),
            |_, _| Ok(inputs.next().map(|v| (v, ()))),
            |i, call, ()| deliver(i, call),
        )
    }

    fn execute_frame(
        &self,
        index: usize,
        input: DeviceInput,
        observe: Option<FrameObserver>,
    ) -> Result<DeviceCall, String> {
        let observer = observe.map(|f| {
            Arc::new(move |event: DeviceEvent<'_>| f(index, FrameEvent::Device(event))) as Observer
        });
        let frame = self.session(observer);
        let mut session = yir_exec::FunctionSession::new(frame.graph, &frame.registry)?;
        frame.invoke(&mut session, input)
    }

    // An empty admission while work is active asks us to drain a receipt
    // before polling again. Only an idle coordinator may wait for a buffer.
    pub(super) fn pipeline<T: Send>(
        &self,
        depth: usize,
        observe: Option<FrameObserver>,
        mut admit: impl FnMut(usize, bool) -> Result<Option<(DeviceInput, T)>, String>,
        mut deliver: impl FnMut(usize, DeviceCall, T) -> Result<(), String>,
    ) -> Result<(), String> {
        if !(1..=MAX_FRAMES_IN_FLIGHT).contains(&depth) {
            return Err(format!(
                "frames in flight must be in 1..={MAX_FRAMES_IN_FLIGHT}"
            ));
        }
        thread::scope(|scope| {
            let (tx, rx) = mpsc::channel();
            let mut pending = BTreeMap::new();
            let (mut submitted, mut next, mut active) = (0usize, 0usize, 0usize);
            let mut stopped = false;
            let mut failure = None;
            loop {
                while !stopped && submitted - next < depth {
                    let index = submitted;
                    let (input, ticket) = match admit(index, active == 0) {
                        Ok(Some(input)) => input,
                        Ok(None) => break,
                        Err(error) => {
                            // Keep already admitted earlier frames deliverable.
                            stopped = true;
                            tx.send((index, Err(error)))
                                .map_err(|_| "lost frame coordinator")?;
                            active += 1;
                            break;
                        }
                    };
                    let sender = tx.clone();
                    let observer = observe.clone();
                    let task = thread::Builder::new().spawn_scoped(scope, move || {
                        // Always send a terminal receipt: the coordinator also
                        // holds a sender while it can admit the next input.
                        let result = std::panic::catch_unwind(AssertUnwindSafe(|| {
                            self.execute_frame(index, input, observer)
                        }))
                        .unwrap_or_else(|_| Err("frame worker panicked".into()));
                        let _ = sender.send((index, result.map(|call| (call, ticket))));
                    });
                    if let Err(error) = task {
                        stopped = true;
                        tx.send((index, Err(format!("start frame worker: {error}"))))
                            .map_err(|_| "lost frame coordinator")?;
                    }
                    submitted += 1;
                    active += 1;
                }
                if active == 0 {
                    return failure.map_or(Ok(()), Err);
                }
                let (index, result) = rx.recv().map_err(|_| "lost frame completion")?;
                active -= 1;
                stopped |= result.is_err();
                if let Some(f) = &observe {
                    f(
                        index,
                        if result.is_ok() {
                            FrameEvent::Ready
                        } else {
                            FrameEvent::Failed
                        },
                    );
                }
                if failure.is_some() {
                    continue;
                }
                pending.insert(index, result);
                while let Some(result) = pending.remove(&next) {
                    if let Err(error) =
                        result.and_then(|(call, ticket)| deliver(next, call, ticket))
                    {
                        failure = Some(format!("frame {next}: {error}"));
                        stopped = true;
                        pending.clear();
                        break;
                    }
                    next += 1;
                }
            }
        })
    }
}

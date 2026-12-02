//! Synchronous observation of native Data effects. Only owned words and a
//! bounded site identity cross the callback; the bound YIR supplies the schema.
use std::{cell::RefCell, collections::BTreeMap};
use yir_core::{
    native_scalar_session::{MAX_PIPE_SITE_BYTES, MAX_SCALAR_SLOTS},
    DataPipe, DataPipeDirection, DataWindow, Node, StructValue, Value, YirModule,
};
use yir_exec::ExecutionTrace;

pub(super) enum Event {
    Pipe(String, Vec<i64>),
    #[cfg(unix)]
    Site {
        site: String,
        message: String,
        presented: Option<yir_core::FrameSurface>,
    },
}
#[cfg(unix)]
pub(super) fn can_record_draw() -> bool {
    ACTIVE.with_borrow(|batch| {
        batch
            .as_ref()
            .is_some_and(|b| !b.overflow && b.events.len() < 4096)
    })
}
#[cfg(unix)]
pub(super) fn record_draw(site: &str, message: String) {
    ACTIVE.with_borrow_mut(|batch| {
        batch
            .as_mut()
            .expect("active strict callback")
            .events
            .push(Event::Site {
                site: site.to_owned(),
                message,
                presented: None,
            })
    });
}
#[derive(Default)]
struct Batch {
    events: Vec<Event>,
    overflow: bool,
    #[cfg(unix)]
    frame: super::frame_downlink::Slot,
}
#[cfg(unix)]
pub(super) fn hold_frame(
    route: std::rc::Rc<super::frame_downlink::Route>,
    token: i64,
    frame: yir_core::FrameSurface,
) -> Result<(), String> {
    ACTIVE.with_borrow_mut(|batch| {
        let batch = batch.as_mut().ok_or("no active frame callback")?;
        batch.frame.hold(route, token, frame)
    })
}
#[cfg(unix)]
pub(super) fn step_frame(site: &str, token: i64, choice: Option<bool>) -> Result<(), String> {
    ACTIVE.with_borrow_mut(|batch| {
        let batch = batch.as_mut().ok_or("no active frame callback")?;
        let Some(event) = batch.frame.step(site, token, choice)? else {
            return Ok(());
        };
        if batch.overflow || batch.events.len() >= 4096 {
            batch.overflow = true;
            return Err("strict frame event limit exceeded".into());
        }
        batch.events.push(event);
        Ok(())
    })
}
thread_local! { static ACTIVE: RefCell<Option<Batch>> = const { RefCell::new(None) }; }

pub(super) fn capture<T>(f: impl FnOnce() -> T) -> Result<(T, Vec<Event>), String> {
    struct Restore(Option<Batch>);
    impl Drop for Restore {
        fn drop(&mut self) {
            ACTIVE.replace(self.0.take());
        }
    }
    let _scope = Restore(ACTIVE.replace(Some(Batch::default())));
    let value = f();
    let batch = ACTIVE.take().expect("active native callback");
    #[cfg(unix)]
    batch.frame.finish()?;
    if batch.overflow {
        return Err("native Data pipe event limit exceeded".into());
    }
    Ok((value, batch.events))
}

/// # Safety
/// The static producer supplies readable, nonoverlapping UTF-8 name bytes and
/// aligned i64 words for the stated lengths. Neither pointer is retained.
#[no_mangle]
pub unsafe extern "C" fn nuis_native_data_pipe_event_v1(
    site: *const u8,
    len: u64,
    words: *const i64,
    count: u64,
) -> i32 {
    if site.is_null()
        || words.is_null()
        || !(1..=MAX_PIPE_SITE_BYTES as u64).contains(&len)
        || !(1..=MAX_SCALAR_SLOTS as u64).contains(&count)
    {
        return 1;
    }
    ACTIVE.with_borrow_mut(|active| {
        let Some(batch) = active else {
            return 1;
        };
        if batch.events.len() >= 4096 {
            batch.overflow = true;
            return 0;
        }
        let Ok(name) =
            std::str::from_utf8(unsafe { std::slice::from_raw_parts(site, len as usize) })
        else {
            return 1;
        };
        batch.events.push(Event::Pipe(
            name.to_owned(),
            unsafe { std::slice::from_raw_parts(words, count as usize) }.to_vec(),
        ));
        0
    })
}

pub(super) struct SiteIndex<'a> {
    module: &'a YirModule,
    nodes: BTreeMap<&'a str, &'a Node>,
}

impl<'a> SiteIndex<'a> {
    pub fn new(module: &'a YirModule) -> Self {
        Self {
            module,
            nodes: module.nodes.iter().map(|n| (n.name.as_str(), n)).collect(),
        }
    }

    fn source(&self, n: &Node, op: &str) -> Result<&Node, String> {
        n.op.args
            .first()
            .and_then(|name| self.nodes.get(name.as_str()))
            .copied()
            .filter(|p| p.op.full_name() == op)
            .ok_or_else(|| format!("native pipe site `{}` requires a {op} producer", n.name))
    }

    pub fn append(&self, events: Vec<Event>, trace: &mut ExecutionTrace) -> Result<(), String> {
        let mut text_bytes = 0usize;
        for event in events {
            let (name, words) = match event {
                Event::Pipe(name, words) => (name, words),
                #[cfg(unix)]
                Event::Site {
                    site,
                    message,
                    presented,
                } => {
                    text_bytes += message.len();
                    if text_bytes > 4 * 1024 * 1024 {
                        return Err("native callback trace byte limit exceeded".into());
                    }
                    let node = self
                        .nodes
                        .get(site.as_str())
                        .ok_or("unknown native draw site")?;
                    let lane = self
                        .module
                        .node_lanes
                        .get(&site)
                        .ok_or("missing native draw lane")?;
                    trace
                        .lane_events
                        .entry(format!("{}@{lane}", node.resource))
                        .or_default()
                        .push(message.clone());
                    trace.events.push(message);
                    if let Some(frame) = presented {
                        trace.presented_frames.push(frame);
                    }
                    continue;
                }
            };
            let site = self
                .nodes
                .get(name.as_str())
                .ok_or("unknown native pipe site")?;
            let output = match site.op.full_name().as_str() {
                "data.output_pipe" => true,
                "data.input_pipe" => false,
                _ => return Err("not a native Data pipe site".into()),
            };
            let out = if output {
                *site
            } else {
                self.source(site, "data.output_pipe")?
            };
            let packet = self.source(self.source(out, "data.immutable_window")?, "cpu.struct")?;
            let (ty, fields) = packet
                .op
                .args
                .split_first()
                .ok_or("native Data pipe packet has no type")?;
            if fields.len() != words.len() {
                return Err("native Data pipe packet width mismatch".into());
            }
            let fields = fields
                .iter()
                .zip(words)
                .map(|(binding, word)| {
                    let (field, _) = binding
                        .split_once('=')
                        .ok_or("invalid native Data pipe field")?;
                    Ok((field.trim().to_owned(), Value::Int(word)))
                })
                .collect::<Result<_, String>>()?;
            let window = Value::DataWindow(DataWindow {
                base: Box::new(Value::Struct(StructValue {
                    type_name: ty.clone(),
                    fields,
                })),
                offset: 0,
                len: 1,
                immutable: true,
            });
            let value = if output {
                Value::DataPipe(DataPipe {
                    direction: DataPipeDirection::Output,
                    payload: Box::new(window),
                })
            } else {
                window
            };
            let resource = self
                .module
                .resources
                .iter()
                .find(|r| r.name == site.resource)
                .ok_or("missing native Data pipe resource")?;
            let lane = self
                .module
                .node_lanes
                .get(&name)
                .ok_or("missing native Data pipe lane")?;
            let event = yir_core::data_pipe_event(resource, output, &value);
            text_bytes += event.len();
            if text_bytes > 4 * 1024 * 1024 {
                return Err("native Data pipe trace byte limit exceeded".into());
            }
            trace
                .lane_events
                .entry(format!("{}@{lane}", resource.name))
                .or_default()
                .push(event.clone());
            trace.events.push(event);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn emit(name: &str, words: &[i64]) -> i32 {
        unsafe {
            nuis_native_data_pipe_event_v1(
                name.as_ptr(),
                name.len() as u64,
                words.as_ptr(),
                words.len() as u64,
            )
        }
    }

    #[test]
    fn captures_only_live_calls_in_order_and_isolates_scopes() {
        assert_ne!(emit("output", &[1]), 0);
        let (_, outer) = capture(|| {
            let mut packet = [-7, 0, 42];
            assert_eq!(emit("output", &packet), 0);
            let (_, inner) = capture(|| assert_eq!(emit("inner", &[17]), 0)).unwrap();
            assert!(matches!(&inner[..], [Event::Pipe(name,_)] if name == "inner"));
            assert_eq!(emit("input", &packet), 0);
            packet.fill(9);
        })
        .unwrap();
        assert_eq!(outer.len(), 2);
        assert!(
            matches!(&outer[..], [Event::Pipe(a,x),Event::Pipe(b,y)] if a=="output" && b=="input" && x==&[-7,0,42] && x==y)
        );
        assert_ne!(emit("input", &[1]), 0);
    }
}

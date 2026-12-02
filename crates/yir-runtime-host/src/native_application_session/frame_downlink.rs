//! Callback-scoped move of the validated provider payload. Each static site
//! consumes the previous stage; the token indexes no process-wide frame cache.
#[cfg(unix)]
use {
    super::pipe_events::Event,
    std::{collections::BTreeMap, rc::Rc},
    yir_core::{
        native_scalar_session::{FrameDownlink, FramePresentation},
        DataPipe, DataPipeDirection, DataWindow, FrameSurface, Node, Resource, Value, YirModule,
    },
};

#[cfg(unix)]
pub(super) struct Route {
    sites: [(String, Resource); 3],
    conditional: bool,
}

#[cfg(unix)]
impl Route {
    pub fn for_draw(module: &YirModule, draw: &Node) -> Result<Option<Rc<Self>>, String> {
        let nodes = module
            .nodes
            .iter()
            .map(|n| (n.name.as_str(), n))
            .collect::<BTreeMap<_, _>>();
        let mut routes = module
            .nodes
            .iter()
            .filter(|n| module.node_lanes.get(&n.name) == module.node_lanes.get(&draw.name))
            .filter_map(|p| FrameDownlink::from_present(p, &nodes))
            .filter(|r| r.draw.name == draw.name);
        let Some(route) = routes.next() else {
            return Ok(None);
        };
        if routes.next().is_some() {
            return Err("ambiguous strict frame downlink".into());
        }
        let site = |n: &Node| {
            module
                .resources
                .iter()
                .find(|r| r.name == n.resource)
                .map(|r| (n.name.clone(), r.clone()))
                .ok_or("unknown strict frame resource")
        };
        Ok(Some(Rc::new(Self {
            conditional: FramePresentation::parse(route.present).is_some_and(|p| p.guard.is_some()),
            sites: [
                site(route.output)?,
                site(route.input)?,
                site(route.present)?,
            ],
        })))
    }
}

#[cfg(unix)]
pub(super) struct Delivery {
    route: Rc<Route>,
    token: i64,
    stage: usize,
    value: Value,
}

#[cfg(unix)]
#[derive(Default)]
pub(super) enum Slot {
    #[default]
    Empty,
    Active(Delivery),
    Done,
    Fault,
}

#[cfg(unix)]
impl Slot {
    pub fn hold(
        &mut self,
        route: Rc<Route>,
        token: i64,
        frame: FrameSurface,
    ) -> Result<(), String> {
        if !matches!(self, Self::Empty) {
            *self = Self::Fault;
            return Err("multiple strict frame deliveries in one callback".into());
        }
        *self = Self::Active(Delivery::new(route, token, frame));
        Ok(())
    }
    pub fn step(
        &mut self,
        site: &str,
        token: i64,
        choice: Option<bool>,
    ) -> Result<Option<Event>, String> {
        let Self::Active(current) = std::mem::replace(self, Self::Fault) else {
            return Err("no pending strict frame".into());
        };
        let (next, event) = current.step(site, token, choice)?;
        *self = next.map_or(Self::Done, Self::Active);
        Ok(event)
    }
    pub fn finish(self) -> Result<(), String> {
        match self {
            Self::Empty | Self::Done => Ok(()),
            _ => Err("incomplete or rejected native frame delivery".into()),
        }
    }
}
#[cfg(unix)]
impl Delivery {
    pub fn new(route: Rc<Route>, token: i64, frame: FrameSurface) -> Self {
        Self {
            route,
            token,
            stage: 0,
            value: Value::Frame(frame),
        }
    }
    fn step(
        mut self,
        site: &str,
        token: i64,
        choice: Option<bool>,
    ) -> Result<(Option<Self>, Option<Event>), String> {
        let (name, resource) = &self.route.sites[self.stage];
        if token != self.token || name != site {
            return Err("wrong strict frame receipt or site".into());
        }
        if choice.is_some() != (self.stage == 2 && self.route.conditional) {
            return Err("frame choice must consume the registered conditional sink".into());
        }
        let mut presented = None;
        let message = match (self.stage, std::mem::replace(&mut self.value, Value::Unit)) {
            (0, frame @ Value::Frame(_)) => {
                let window = DataWindow {
                    base: Box::new(frame),
                    offset: 0,
                    len: 1,
                    immutable: true,
                };
                self.value = Value::DataPipe(DataPipe {
                    direction: DataPipeDirection::Output,
                    payload: Box::new(Value::DataWindow(window)),
                });
                yir_core::data_pipe_event(resource, true, &self.value)
            }
            (1, Value::DataPipe(pipe)) => {
                self.value = *pipe.payload;
                yir_core::data_pipe_event(resource, false, &self.value)
            }
            (2, Value::DataWindow(window)) => {
                let Value::Frame(frame) = *window.base else {
                    return Err("missing strict frame".into());
                };
                if choice == Some(false) {
                    // Consume the received frame without publishing a presentation event.
                    return Ok((None, None));
                }
                let msg = format!(
                    "effect cpu.present_frame @{} [{}]: {frame}",
                    resource.name, resource.kind.raw
                );
                presented = Some(frame);
                msg
            }
            _ => return Err("invalid strict frame transfer".into()),
        };
        self.stage += 1;
        Ok((
            (self.stage < 3).then_some(self),
            Some(Event::Site {
                site: site.to_owned(),
                message,
                presented,
            }),
        ))
    }
}

/// # Safety
/// The statically linked callback supplies the readable UTF-8 site bytes. No
/// pixel address is accepted or returned, and a receipt alone grants no access.
#[no_mangle]
pub unsafe extern "C" fn nuis_native_frame_step_v1(site: *const u8, len: u64, token: i64) -> i32 {
    unsafe { frame_step(site, len, token, None) }
}

/// # Safety
/// The site is supplied by the statically linked callback as in `nuis_native_frame_step_v1`.
#[no_mangle]
pub unsafe extern "C" fn nuis_native_frame_choose_v1(
    site: *const u8,
    len: u64,
    token: i64,
    choice: i32,
) -> i32 {
    if !(0..=1).contains(&choice) {
        return 1;
    }
    unsafe { frame_step(site, len, token, Some(choice == 1)) }
}

unsafe fn frame_step(site: *const u8, len: u64, token: i64, choice: Option<bool>) -> i32 {
    #[cfg(not(unix))]
    {
        let _ = (site, len, token, choice);
        1
    }
    #[cfg(unix)]
    {
        if site.is_null()
            || !(1..=yir_core::native_scalar_session::MAX_PIPE_SITE_BYTES as u64).contains(&len)
        {
            return 1;
        }
        let Ok(name) =
            std::str::from_utf8(unsafe { std::slice::from_raw_parts(site, len as usize) })
        else {
            return 1;
        };
        match std::panic::catch_unwind(|| super::pipe_events::step_frame(name, token, choice)) {
            Ok(Ok(())) => 0,
            _ => 1,
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::native_application_session::pipe_events::{capture, hold_frame, step_frame};

    fn route(conditional: bool) -> Rc<Route> {
        Rc::new(Route {
            conditional,
            sites: [("out", "data"), ("in", "data"), ("present", "cpu")].map(|(n, family)| {
                (
                    n.into(),
                    Resource {
                        name: family.into(),
                        kind: yir_core::ResourceKind::parse(family),
                    },
                )
            }),
        })
    }
    fn frame() -> FrameSurface {
        FrameSurface::from_rgba8(1, 1, vec![17, 41, 99, 255]).unwrap()
    }
    #[test]
    fn one_scoped_delivery_moves_the_original_allocation() {
        let surface = frame();
        let allocation = surface.rgba8.as_ref().unwrap().as_ptr();
        let (_, mut events) = capture(|| {
            hold_frame(route(false), 7, surface).unwrap();
            for name in ["out", "in", "present"] {
                step_frame(name, 7, None).unwrap();
            }
        })
        .unwrap();
        assert_eq!(events.len(), 3);
        let Event::Site {
            presented: Some(f), ..
        } = events.pop().unwrap()
        else {
            panic!("no frame delivered")
        };
        let payload = f.rgba8.unwrap();
        assert_eq!(payload.as_ptr(), allocation);
        assert_eq!(payload, [17, 41, 99, 255]);
        assert!(
            capture(|| step_frame("present", 7, None)).is_err(),
            "previous callback cannot supply pixels"
        );
    }
    #[test]
    fn stale_partial_reordered_and_repeated_deliveries_do_not_publish() {
        for steps in [
            vec![],
            vec![("out", 3)],
            vec![("in", 3)],
            vec![("out", 2)],
            vec![("out", 3), ("out", 3)],
            vec![("out", 3), ("in", 3), ("present", 3), ("present", 3)],
        ] {
            assert!(capture(|| {
                hold_frame(route(false), 3, frame()).unwrap();
                for (site, token) in steps {
                    let _ = step_frame(site, token, None);
                }
            })
            .is_err());
        }
        assert!(capture(|| {
            hold_frame(route(false), 1, frame()).unwrap();
            assert!(hold_frame(route(false), 2, frame()).is_err());
        })
        .is_err());
    }

    #[test]
    fn release_consumes_only_the_current_conditional_window_once() {
        let received = |conditional, token| {
            hold_frame(route(conditional), token, frame()).unwrap();
            step_frame("out", token, None).unwrap();
            step_frame("in", token, None).unwrap();
        };
        let (_, events) = capture(|| {
            received(true, 7);
            step_frame("present", 7, Some(false)).unwrap();
        })
        .unwrap();
        assert_eq!(events.len(), 2);
        assert!(events.iter().all(|e| matches!(
            e,
            Event::Site {
                presented: None,
                ..
            }
        )));
        for (conditional, choice) in [(true, None), (false, Some(false))] {
            assert!(capture(|| {
                received(conditional, 8);
                let _ = step_frame("present", 8, choice);
            })
            .is_err());
        }
        assert!(capture(|| {
            received(true, 8);
            let _ = step_frame("present", 7, Some(true));
        })
        .is_err());
        for choice in [false, true] {
            assert!(capture(|| {
                received(true, 9);
                step_frame("present", 9, Some(false)).unwrap();
                let _ = step_frame("present", 9, Some(choice));
            })
            .is_err());
        }
    }
}

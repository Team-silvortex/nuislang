use super::input::{EventInput, Script, ScriptEvent};
use crate::{frame_export, native_event_wire::admit_frame};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};
use yir_core::FrameSurface;
use yir_exec::ExecutionTrace;

pub(super) fn prepare(script: &Script, draw: bool) -> Result<bool, String> {
    let EventInput::Script { events, .. } = &script.input else {
        return Ok(false);
    };
    let mut paths = BTreeSet::new();
    let mut check = |path: &Path| -> Result<(), String> {
        frame_export::require_new_frame_path(path)?;
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let dir = parent
            .canonicalize()
            .map_err(|e| format!("invalid document output directory: {e}"))?;
        if !dir.is_dir()
            || !paths.insert(dir.join(path.file_name().ok_or("invalid document output name")?))
        {
            return Err("document outputs need distinct paths in existing directories".into());
        }
        Ok(())
    };
    if let Some(path) = &script.presented_output {
        if !draw {
            return Err("--presented-frame-output requires a native draw registration".into());
        }
        check(path)?;
    }
    let mut replacements = false;
    for event in events {
        match event {
            ScriptEvent::Replace { output, .. } | ScriptEvent::Capture { output, .. } => {
                if !draw {
                    return Err("document outputs require a native draw registration".into());
                }
                replacements |= matches!(event, ScriptEvent::Replace { .. });
                check(output)?;
            }
            ScriptEvent::ExportSource(path) => check(path)?,
            ScriptEvent::Call(_) => {}
        }
    }
    Ok(replacements)
}

enum Pending {
    Frame(FrameSurface),
    Source(Vec<u8>),
}

#[derive(Default)]
pub(super) struct Deliveries {
    outputs: Vec<(PathBuf, Pending)>,
    bytes: usize,
    refused: Vec<PathBuf>,
    unselected: Vec<PathBuf>,
}

impl Deliveries {
    pub fn observe(&mut self, path: PathBuf, mut trace: ExecutionTrace) -> Result<bool, String> {
        match trace.presented_frames.len() {
            0 => {
                self.refused.push(path);
                Ok(false)
            }
            1 => {
                let frame = trace.presented_frames.pop().unwrap();
                let bytes = frame
                    .rgba8
                    .as_ref()
                    .ok_or("document frame has no RGBA8 payload")?;
                self.bytes = admit_frame(
                    frame.width,
                    frame.height,
                    bytes.len(),
                    self.outputs.len(),
                    self.bytes,
                )
                .map_err(|e| e.to_string())?;
                self.outputs.push((path, Pending::Frame(frame)));
                Ok(true)
            }
            _ => Err("document event must present at most one frame".into()),
        }
    }

    pub fn source(&mut self, path: PathBuf, bytes: Vec<u8>) -> Result<(), String> {
        if bytes.is_empty() {
            self.unselected.push(path);
            return Ok(());
        }
        self.bytes = self
            .bytes
            .checked_add(bytes.len())
            .filter(|&n| n <= yir_core::provider_runtime_ipc::MAX_REPLAY_BYTES)
            .ok_or("pending source and frame bytes exceed the session output budget")?;
        self.outputs.push((path, Pending::Source(bytes)));
        Ok(())
    }

    pub fn status(&self) -> Result<(), String> {
        let mut failures = Vec::new();
        if let Some(first) = self.unselected.first() {
            failures.push(format!(
                "{} source export(s) had no selection; first missing output: {}",
                self.unselected.len(),
                first.display()
            ));
        }
        if let Some(first) = self.refused.first() {
            failures.push(format!(
                "{} document event(s) did not present a frame; first missing output: {}",
                self.refused.len(),
                first.display()
            ));
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(failures.join("; "))
        }
    }

    // Publish in script order only after close and the provider's Finish.
    pub fn publish(self) -> Result<(), String> {
        for (path, payload) in self.outputs {
            match payload {
                Pending::Frame(frame) => frame_export::write_presented_rgba8_ppm(
                    &path,
                    frame.width,
                    frame.height,
                    frame
                        .rgba8
                        .as_deref()
                        .ok_or("document frame has no RGBA8 payload")?,
                )?,
                Pending::Source(bytes) => frame_export::write_new_frame(&path, || Ok(bytes))?,
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn trace(values: &[u8]) -> ExecutionTrace {
        ExecutionTrace {
            presented_frames: values
                .iter()
                .map(|&v| FrameSurface::from_rgba8(1, 1, vec![v; 4]).unwrap())
                .collect(),
            ..Default::default()
        }
    }

    #[test]
    fn event_capture_needs_draw_authority_but_no_replacement_snapshot() {
        let dir = std::env::temp_dir().join(format!("nuis-event-capture-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let script = Script {
            open: vec![],
            file: None,
            presented_output: None,
            input: EventInput::Script {
                events: vec![ScriptEvent::Capture {
                    args: vec![],
                    output: dir.join("frame.ppm"),
                }],
                close: vec![],
            },
        };
        assert!(prepare(&script, false).is_err());
        assert_eq!(prepare(&script, true), Ok(false));
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn missing_delivery_never_inherits_a_frame_and_only_finish_publishes() {
        let dir =
            std::env::temp_dir().join(format!("nuis-document-deliveries-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let (a, b, bad) = (dir.join("a"), dir.join("b"), dir.join("bad"));
        let mut pending = Deliveries::default();
        assert!(pending.observe(a.clone(), trace(&[1])).unwrap());
        drop(pending); // Session failed before Finish.
        assert!(!a.exists());
        let mut pending = Deliveries::default();
        assert!(pending.observe(a.clone(), trace(&[2])).unwrap());
        assert!(!pending.observe(bad.clone(), trace(&[])).unwrap());
        assert!(pending.observe(b.clone(), trace(&[3])).unwrap());
        assert!(!a.exists() && !b.exists() && !bad.exists());
        assert!(pending.status().unwrap_err().contains("1 document event"));
        pending.publish().unwrap();
        assert_eq!(std::fs::read(a).unwrap(), b"P6\n1 1\n255\n\x02\x02\x02");
        assert_eq!(std::fs::read(b).unwrap(), b"P6\n1 1\n255\n\x03\x03\x03");
        assert!(!bad.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn source_bytes_are_owned_until_finish_and_missing_selection_is_not_an_empty_file() {
        let dir = std::env::temp_dir().join(format!("nuis-source-delivery-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let raw = dir.join("raw");
        let absent = dir.join("absent");
        let mut pending = Deliveries::default();
        pending.source(raw.clone(), vec![1]).unwrap();
        drop(pending);
        assert!(!raw.exists());
        let mut pending = Deliveries::default();
        pending.source(raw.clone(), vec![0, 10, 255]).unwrap();
        pending.source(absent.clone(), vec![]).unwrap();
        assert!(pending
            .status()
            .unwrap_err()
            .contains("1 source export(s) had no selection"));
        assert!(!raw.exists() && !absent.exists());
        pending.publish().unwrap();
        assert_eq!(std::fs::read(raw).unwrap(), [0, 10, 255]);
        assert!(!absent.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn source_and_presented_destinations_cannot_alias_or_clobber() {
        let dir = std::env::temp_dir().join(format!("nuis-source-path-{}", std::process::id()));
        let child = dir.join("child");
        std::fs::create_dir_all(&child).unwrap();
        let path = dir.join("out");
        let script = Script {
            open: vec![],
            file: None,
            presented_output: Some(path.clone()),
            input: EventInput::Script {
                events: vec![ScriptEvent::ExportSource(child.join("../out"))],
                close: vec![],
            },
        };
        assert!(prepare(&script, true).is_err());
        let script = Script {
            presented_output: None,
            ..script
        };
        assert_eq!(prepare(&script, false), Ok(false));
        std::fs::write(&path, b"old").unwrap();
        assert!(prepare(&script, false).is_err());
        assert_eq!(std::fs::read(path).unwrap(), b"old");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn ambiguous_delivery_and_over_budget_pixels_are_rejected() {
        let mut pending = Deliveries::default();
        assert!(pending.observe("out".into(), trace(&[1, 2])).is_err());
        pending.bytes = yir_core::provider_runtime_ipc::MAX_REPLAY_BYTES - 3;
        assert!(pending.observe("out".into(), trace(&[3])).is_err());
        assert!(pending.source("raw".into(), vec![4; 4]).is_err());
        assert!(pending.outputs.is_empty());
    }
}

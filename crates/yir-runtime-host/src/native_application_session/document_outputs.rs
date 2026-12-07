use super::input::{EventInput, Script};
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
    for (_, path) in events.iter().filter_map(|e| e.document.as_ref()) {
        if !draw {
            return Err("document outputs require a native draw registration".into());
        }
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
    }
    Ok(!paths.is_empty())
}

#[derive(Default)]
pub(super) struct Deliveries {
    frames: Vec<(PathBuf, FrameSurface)>,
    bytes: usize,
    refused: Vec<PathBuf>,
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
                    self.frames.len(),
                    self.bytes,
                )
                .map_err(|e| e.to_string())?;
                self.frames.push((path, frame));
                Ok(true)
            }
            _ => Err("document event must present at most one frame".into()),
        }
    }

    // Publish only after the session closes and its provider acknowledges Finish.
    pub fn publish(self) -> Result<(), String> {
        for (path, frame) in self.frames {
            frame_export::write_presented_rgba8_ppm(
                &path,
                frame.width,
                frame.height,
                frame
                    .rgba8
                    .as_deref()
                    .ok_or("document frame has no RGBA8 payload")?,
            )?;
        }
        if let Some(first) = self.refused.first() {
            return Err(format!(
                "{} document event(s) did not present a frame; first missing output: {}",
                self.refused.len(),
                first.display()
            ));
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
        assert!(pending.publish().unwrap_err().contains("1 document event"));
        assert_eq!(std::fs::read(a).unwrap(), b"P6\n1 1\n255\n\x02\x02\x02");
        assert_eq!(std::fs::read(b).unwrap(), b"P6\n1 1\n255\n\x03\x03\x03");
        assert!(!bad.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn ambiguous_delivery_and_over_budget_pixels_are_rejected() {
        let mut pending = Deliveries::default();
        assert!(pending.observe("out".into(), trace(&[1, 2])).is_err());
        pending.bytes = yir_core::provider_runtime_ipc::MAX_REPLAY_BYTES - 3;
        assert!(pending.observe("out".into(), trace(&[3])).is_err());
        assert!(pending.frames.is_empty());
    }
}

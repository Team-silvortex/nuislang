//! The worker close receipt and process exit are separate observations.
use super::{UnixWorkerProcessTransport, WorkerState};
use std::{
    process::{Child, ExitStatus},
    time::{Duration, Instant},
};

const RETIRE_TIMEOUT: Duration = Duration::from_secs(2);
const KILL_GRACE: Duration = Duration::from_millis(250);

fn wait_for_exit(child: &mut Child, deadline: Instant) -> Result<ExitStatus, String> {
    loop {
        if let Some(status) = child
            .try_wait()
            .map_err(|e| format!("failed to wait for worker exit: {e}"))?
        {
            return Ok(status);
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err("timed out waiting for worker exit".into());
        }
        std::thread::sleep(remaining.min(Duration::from_millis(2)));
    }
}

impl UnixWorkerProcessTransport {
    // A terminal error datagram precedes host_provider_worker_close. It
    // does not by itself establish process exit or descriptor release.
    pub(super) fn retire_failed_worker(
        &mut self,
        stage: &str,
        status: i32,
        deadline: Instant,
    ) -> String {
        self.state = WorkerState::Failing;
        let error = format!("provider worker reported {stage}\t{status}");
        let child = self.child.as_mut().expect("active worker");
        match wait_for_exit(child, deadline.min(Instant::now() + RETIRE_TIMEOUT)) {
            Ok(exit) => {
                self.state = WorkerState::Reaped;
                #[cfg(feature = "carrier-probes")]
                crate::provider_carrier_channel_unix::watch::record_worker_exit(
                    stage, status, exit, child,
                );
                format!("{error}; worker exited with status {exit}")
            }
            Err(e) => format!("{error}; {e}"),
        }
    }

    pub(crate) fn finish_lease(mut self) -> Result<(), String> {
        match self.state {
            WorkerState::Running => self.close().map(|_| ()),
            // Dispatch has already reported its failure. Do not request a
            // second receipt or synthesize a successful session close.
            WorkerState::Reaped => Ok(()),
            WorkerState::Failing => Err("failed worker requires forced cleanup".to_owned()),
        }
    }

    pub(crate) fn close(&mut self) -> Result<u32, String> {
        self.close_by(Instant::now() + RETIRE_TIMEOUT)
    }

    pub(super) fn close_by(&mut self, deadline: Instant) -> Result<u32, String> {
        if !matches!(self.state, WorkerState::Running) {
            return Err("Unix provider worker is closed".into());
        }
        // Closing is terminal. A full socket must not spend the normal draw
        // timeout on send, or block again after poll reports readability.
        let receipt = self
            .socket
            .set_nonblocking(true)
            .map_err(|e| format!("failed to prepare worker close: {e}"))
            .and_then(|()| self.request_until("__close__", &[], &[], deadline));
        if !matches!(self.state, WorkerState::Running) {
            return receipt.map(|reply| reply.worker_pid);
        }
        self.state = WorkerState::Failing;
        match wait_for_exit(self.child.as_mut().expect("closing worker"), deadline) {
            Ok(exit) => {
                self.state = WorkerState::Reaped;
                #[cfg(feature = "carrier-probes")]
                crate::provider_carrier_channel_unix::watch::record_close_exit(
                    exit,
                    receipt.is_ok(),
                );
                let reply = receipt?;
                if !exit.success() {
                    return Err(format!("Unix provider worker exited with status {exit}"));
                }
                Ok(reply.worker_pid)
            }
            Err(exit_error) => {
                self.force_cleanup();
                Err(match receipt {
                    Err(error) => format!("{error}; {exit_error}"),
                    Ok(_) => exit_error,
                })
            }
        }
    }

    fn force_cleanup(&mut self) {
        let Some(child) = self.child.as_mut() else {
            return;
        };
        let _ = child.kill();
        if wait_for_exit(child, Instant::now() + KILL_GRACE).is_ok() {
            self.state = WorkerState::Reaped;
            return;
        }
        // A stuck OS process must not block the client. Transfer sole
        // ownership of the wait without claiming that the child was reaped.
        let mut child = self.child.take().expect("unreaped child");
        let _ = std::thread::Builder::new()
            .name("nsdb-worker-reaper".into())
            .spawn(move || {
                let _ = child.wait();
            });
    }
}

impl Drop for UnixWorkerProcessTransport {
    fn drop(&mut self) {
        if !matches!(self.state, WorkerState::Reaped) {
            self.force_cleanup();
        }
    }
}

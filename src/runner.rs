//! Runs `arm` in the background and streams its output.
//!
//! stdout and stderr are read on their own threads and merged into one
//! channel. A forwarding thread batches the lines (so a big library doesn't
//! flood the UI with one update per line) and hands them to callbacks, which
//! the bridge uses to queue updates onto the Qt thread.

use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Child, Stdio};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const BATCH_INTERVAL: Duration = Duration::from_millis(60);

/// Handle to a running process, used to cancel it.
#[derive(Clone)]
pub struct RunHandle {
    child: Arc<Mutex<Option<Child>>>,
    cancelled: Arc<std::sync::atomic::AtomicBool>,
}

impl RunHandle {
    pub fn cancel(&self) {
        self.cancelled
            .store(true, std::sync::atomic::Ordering::SeqCst);
        if let Some(child) = self.child.lock().unwrap().as_mut() {
            let _ = child.kill();
        }
    }
}

/// How a run ended.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Exited(i32),
    /// Killed by the user.
    Cancelled,
    /// Ended by a signal, or the exit code was unavailable.
    Abnormal,
    /// Could not be started at all.
    StartFailed(String),
}

fn reader_thread<R: Read + Send + 'static>(r: R, tx: mpsc::Sender<String>) {
    std::thread::spawn(move || {
        let mut reader = BufReader::new(r);
        let mut buf = Vec::new();
        loop {
            buf.clear();
            match reader.read_until(b'\n', &mut buf) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    let s = String::from_utf8_lossy(&buf).replace("\r\n", "\n");
                    if tx.send(s).is_err() {
                        break;
                    }
                }
            }
        }
    });
}

/// Start `program args…`. `on_output` gets batches of text (whole lines,
/// including newlines); `on_finish` is called once with the full output and
/// the outcome. Both are called from a background thread.
pub fn spawn<O, F>(program: &Path, args: &[String], on_output: O, on_finish: F) -> RunHandle
where
    O: Fn(String) + Send + 'static,
    F: FnOnce(String, Outcome) + Send + 'static,
{
    let handle = RunHandle {
        child: Arc::new(Mutex::new(None)),
        cancelled: Arc::new(std::sync::atomic::AtomicBool::new(false)),
    };

    let mut cmd = crate::locator::command(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            let msg = format!("Could not start {}: {e}", program.display());
            std::thread::spawn(move || on_finish(String::new(), Outcome::StartFailed(msg)));
            return handle;
        }
    };

    let (tx, rx) = mpsc::channel::<String>();
    if let Some(out) = child.stdout.take() {
        reader_thread(out, tx.clone());
    }
    if let Some(err) = child.stderr.take() {
        reader_thread(err, tx.clone());
    }
    drop(tx);
    *handle.child.lock().unwrap() = Some(child);

    let h = handle.clone();
    std::thread::spawn(move || {
        let mut all = String::new();
        let mut pending = String::new();
        let mut last = Instant::now();
        loop {
            match rx.recv_timeout(BATCH_INTERVAL) {
                Ok(s) => pending.push_str(&s),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
            if !pending.is_empty() && last.elapsed() >= BATCH_INTERVAL {
                all.push_str(&pending);
                on_output(std::mem::take(&mut pending));
                last = Instant::now();
            }
        }
        if !pending.is_empty() {
            all.push_str(&pending);
            on_output(pending);
        }
        // Both pipes are closed; reap the process.
        let status = h.child.lock().unwrap().take().map(|mut c| c.wait());
        let outcome = if h.cancelled.load(std::sync::atomic::Ordering::SeqCst) {
            Outcome::Cancelled
        } else {
            match status {
                Some(Ok(s)) => s.code().map_or(Outcome::Abnormal, Outcome::Exited),
                _ => Outcome::Abnormal,
            }
        };
        on_finish(all, outcome);
    });
    handle
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn captures_output_and_exit_code() {
        let (tx, rx) = mpsc::channel();
        let streamed = Arc::new(Mutex::new(String::new()));
        let s2 = streamed.clone();
        spawn(
            &PathBuf::from("/bin/sh"),
            &["-c".into(), "echo one; echo two >&2; exit 3".into()],
            move |t| s2.lock().unwrap().push_str(&t),
            move |all, o| tx.send((all, o)).unwrap(),
        );
        let (all, outcome) = rx.recv_timeout(Duration::from_secs(10)).unwrap();
        assert_eq!(outcome, Outcome::Exited(3));
        assert!(all.contains("one\n") && all.contains("two\n"));
        assert_eq!(*streamed.lock().unwrap(), all);
    }

    #[test]
    fn cancel_kills() {
        let (tx, rx) = mpsc::channel();
        let h = spawn(
            &PathBuf::from("/bin/sh"),
            &["-c".into(), "exec sleep 30".into()],
            |_| {},
            move |_, o| tx.send(o).unwrap(),
        );
        std::thread::sleep(Duration::from_millis(200));
        h.cancel();
        let o = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(o, Outcome::Cancelled);
    }

    #[test]
    fn start_failure() {
        let (tx, rx) = mpsc::channel();
        spawn(&PathBuf::from("/no/such/arm"), &[], |_| {}, move |_, o| tx.send(o).unwrap());
        assert!(matches!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), Outcome::StartFailed(_)));
    }
}

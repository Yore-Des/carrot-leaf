//! Run a child process line by line, killing it as soon as the job is cancelled.

use std::io::{BufRead, BufReader, ErrorKind, Read};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

pub type Cancel = Arc<AtomicBool>;

pub enum RunError {
    Cancelled,
    Spawn(String),
}

pub struct Finished {
    pub status: ExitStatus,
    pub stderr: String,
}

/// Run `cmd`, handing each stdout line to `on_line`. stderr is collected on its own thread
/// so a full pipe never stalls the child.
pub fn run_lines(mut cmd: Command, cancel: &Cancel, mut on_line: impl FnMut(&str)) -> Result<Finished, RunError> {
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| RunError::Spawn(e.to_string()))?;
    let stdout = child.stdout.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let err_thread = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = stderr.read_to_string(&mut s);
        s
    });
    let (tx, rx) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        // yt-dlp ends progress lines with \r or \n; split on both.
        let mut reader = BufReader::new(stdout);
        let mut line = Vec::new();
        loop {
            let chunk = match reader.fill_buf() {
                Ok(c) => c,
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(_) => &[],
            };
            let ended = chunk.is_empty();
            let end = chunk.iter().position(|b| matches!(b, b'\n' | b'\r'));
            line.extend_from_slice(&chunk[..end.unwrap_or(chunk.len())]);
            let used = end.map_or(chunk.len(), |i| i + 1);
            reader.consume(used);
            if (end.is_some() || ended) && !line.is_empty() {
                if tx.send(String::from_utf8_lossy(&line).into_owned()).is_err() {
                    return;
                }
                line.clear();
            }
            if ended {
                return;
            }
        }
    });
    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(RunError::Cancelled);
        }
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(line) => on_line(&line),
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    // Its output has closed, so it's about to exit: look again soon, then ease off.
    let mut pause = Duration::from_millis(1);
    let status = loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(RunError::Cancelled);
        }
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) => {
                std::thread::sleep(pause);
                pause = (pause * 2).min(Duration::from_millis(20));
            }
            Err(e) => return Err(RunError::Spawn(e.to_string())),
        }
    };
    let stderr = err_thread.join().unwrap_or_default();
    Ok(Finished { status, stderr })
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn lines(script: &str) -> Vec<String> {
        let mut cmd = Command::new("/bin/sh");
        cmd.args(["-c", script]);
        let mut out = vec![];
        assert!(run_lines(cmd, &Cancel::default(), |l| out.push(l.to_string())).is_ok());
        out
    }

    #[test]
    fn splits_on_both_line_ends_and_keeps_the_last_line() {
        assert_eq!(lines(r"printf 'one\rtwo\r\n\nthree\nlast'"), ["one", "two", "three", "last"]);
        assert!(lines("true").is_empty());
        // Longer than the read buffer, and cut inside a line.
        let long = lines("printf '%20000d\\n%5d' 7 8");
        assert_eq!((long.len(), long[0].len(), long[1].as_str()), (2, 20000, "    8"));
    }
}

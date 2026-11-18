use crossbeam_channel::{bounded, Receiver, Sender};
use std::{
    fs::{File, OpenOptions},
    io::{BufWriter, Write},
    path::PathBuf,
    time::Duration,
};
pub enum Job {
    Start(PathBuf, u64),
    Stop,
    Shutdown,
    Append(String),
    Export(PathBuf, String),
    Settings(crate::settings::Settings),
}
pub struct Logger {
    pub tx: Sender<Job>,
    pub errors: Receiver<String>,
    handle: Option<std::thread::JoinHandle<()>>,
}
impl Logger {
    pub fn new(ctx: eframe::egui::Context) -> Self {
        let (tx, jobs) = bounded(512);
        let (errors_tx, errors) = bounded(32);
        let handle = std::thread::spawn(move || {
            let mut output: Option<(BufWriter<File>, PathBuf, u64, u64)> = None;
            loop {
                let job = jobs.recv_timeout(Duration::from_millis(500));
                let disconnected = matches!(
                    &job,
                    Ok(Job::Shutdown) | Err(crossbeam_channel::RecvTimeoutError::Disconnected)
                );
                let result = (|| -> std::io::Result<()> {
                    match job {
                        Ok(Job::Start(path, limit)) => {
                            if let Some((w, _, _, _)) = &mut output {
                                w.flush()?;
                            }
                            let f = OpenOptions::new().create(true).append(true).open(&path)?;
                            let size = f.metadata()?.len();
                            output = Some((BufWriter::new(f), path, limit, size));
                        }
                        Ok(Job::Stop | Job::Shutdown) => {
                            if let Some((mut w, _, _, _)) = output.take() {
                                w.flush()?;
                            }
                        }
                        Ok(Job::Append(text)) => {
                            if let Some((w, path, limit, size)) = &mut output {
                                if *limit > 0 && *size > 0 && *size + text.len() as u64 > *limit {
                                    w.flush()?;
                                    // Close before renaming on Windows; retain a single rotated backup.
                                    let original = path.clone();
                                    let backup = path.with_extension("log.1");
                                    let replacement = OpenOptions::new()
                                        .create(true)
                                        .append(true)
                                        .open(&original)?;
                                    let old = std::mem::replace(w, BufWriter::new(replacement));
                                    drop(old);
                                    // Copy/truncate avoids renaming an open Windows handle.
                                    std::fs::copy(&original, backup)?;
                                    w.get_ref().set_len(0)?;
                                    *size = 0;
                                }
                                w.write_all(text.as_bytes())?;
                                *size += text.len() as u64;
                            }
                        }
                        Ok(Job::Export(path, text)) => {
                            let mut f = File::create(path)?;
                            f.write_all(text.as_bytes())?;
                            f.sync_all()?;
                        }
                        Ok(Job::Settings(settings)) => {
                            crate::settings::save(&settings).map_err(std::io::Error::other)?
                        }
                        Err(crossbeam_channel::RecvTimeoutError::Timeout) => {
                            if let Some((w, _, _, _)) = &mut output {
                                w.flush()?;
                            }
                        }
                        Err(crossbeam_channel::RecvTimeoutError::Disconnected) => {
                            if let Some((w, _, _, _)) = &mut output {
                                w.flush()?;
                            }
                            return Ok(());
                        }
                    }
                    Ok(())
                })();
                if let Err(e) = result {
                    output = None;
                    let _ = errors_tx.try_send(e.to_string());
                    ctx.request_repaint();
                }
                if disconnected {
                    break;
                }
            }
        });
        Self {
            tx,
            errors,
            handle: Some(handle),
        }
    }
}
impl Drop for Logger {
    fn drop(&mut self) {
        // Shutdown drains earlier jobs and flushes before the process exits.
        let _ = self.tx.send(Job::Shutdown);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

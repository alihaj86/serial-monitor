use crate::{line_buffer::LineBuffer, settings::Settings};
use crossbeam_channel::{bounded, Receiver, Sender};
use std::{
    io::{Read, Write},
    time::{Duration, Instant},
};

pub enum Command {
    Write(Vec<u8>),
    Dtr(bool),
    Rts(bool),
    Close,
}
pub enum Event {
    Connected,
    Lines(Vec<Vec<u8>>, usize),
    Sent(usize),
    Error(String),
    Disconnected,
}
pub struct Worker {
    pub tx: Sender<Command>,
    pub rx: Receiver<Event>,
}
impl Worker {
    pub fn start(s: Settings, ctx: eframe::egui::Context) -> Self {
        let (tx, commands) = bounded(256);
        let (events, rx) = bounded(256);
        std::thread::spawn(move || {
            let emit = |e| {
                let ok = events.send_timeout(e, Duration::from_millis(100)).is_ok();
                ctx.request_repaint();
                ok
            };
            let result = (|| -> Result<(), String> {
                let mut port = serialport::new(&s.port, s.baud)
                    .data_bits(match s.bits {
                        5 => serialport::DataBits::Five,
                        6 => serialport::DataBits::Six,
                        7 => serialport::DataBits::Seven,
                        _ => serialport::DataBits::Eight,
                    })
                    .parity(match s.parity {
                        1 => serialport::Parity::Odd,
                        2 => serialport::Parity::Even,
                        _ => serialport::Parity::None,
                    })
                    .stop_bits(if s.stops == 2 {
                        serialport::StopBits::Two
                    } else {
                        serialport::StopBits::One
                    })
                    .flow_control(match s.flow {
                        1 => serialport::FlowControl::Software,
                        2 => serialport::FlowControl::Hardware,
                        _ => serialport::FlowControl::None,
                    })
                    .timeout(Duration::from_millis(30))
                    .open()
                    .map_err(|e| e.to_string())?;
                if !emit(Event::Connected) {
                    return Ok(());
                }
                let mut parser = LineBuffer::default();
                let mut buf = [0; 8192];
                let mut pending = Vec::new();
                let mut received = 0;
                let mut last = Instant::now();
                loop {
                    loop {
                        let command = match commands.try_recv() {
                            Ok(command) => command,
                            Err(crossbeam_channel::TryRecvError::Empty) => break,
                            Err(crossbeam_channel::TryRecvError::Disconnected) => return Ok(()),
                        };
                        match command {
                            Command::Close => {
                                if let Some(line) = parser.flush(true) {
                                    pending.push(line);
                                }
                                emit(Event::Lines(pending, received));
                                return Ok(());
                            }
                            Command::Write(bytes) => {
                                port.write_all(&bytes).map_err(|e| e.to_string())?;
                                emit(Event::Sent(bytes.len()));
                            }
                            Command::Dtr(v) => port
                                .write_data_terminal_ready(v)
                                .map_err(|e| e.to_string())?,
                            Command::Rts(v) => {
                                port.write_request_to_send(v).map_err(|e| e.to_string())?
                            }
                        }
                    }
                    match port.read(&mut buf) {
                        Ok(n) => {
                            received += n;
                            pending.extend(parser.push(&buf[..n]));
                        }
                        Err(e)
                            if matches!(
                                e.kind(),
                                std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
                            ) => {}
                        Err(e) => {
                            if let Some(line) = parser.flush(true) {
                                pending.push(line);
                            }
                            emit(Event::Lines(pending, received));
                            return Err(e.to_string());
                        }
                    }
                    if let Some(line) = parser.flush(false) {
                        pending.push(line);
                    }
                    if last.elapsed() >= Duration::from_millis(30)
                        && (received > 0 || !pending.is_empty())
                    {
                        if !emit(Event::Lines(std::mem::take(&mut pending), received)) {
                            return Err("UI cannot keep up with serial input; connection closed to prevent silent data loss".into());
                        }
                        received = 0;
                        last = Instant::now();
                    }
                    if events.is_full() {
                        ctx.request_repaint();
                    }
                }
            })();
            if let Err(e) = result {
                let _ = events.send(Event::Error(e));
                ctx.request_repaint();
            }
            let _ = events.send(Event::Disconnected);
            ctx.request_repaint();
        });
        Self { tx, rx }
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.tx.try_send(Command::Close);
    }
}

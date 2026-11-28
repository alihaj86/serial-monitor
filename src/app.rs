use crate::file_dialog::{self, Reply, Request};
use crate::{
    filter::{Engine, Filter, Mode},
    logger::{Job, Logger},
    serial_worker::{Command, Event, Worker},
    settings::{self, Settings},
};
use eframe::egui::{self, Color32};
use std::{
    borrow::Cow,
    collections::{BTreeSet, VecDeque},
    fmt::Write as _,
    time::{Duration, Instant},
};
struct Line {
    id: u64,
    bytes: Vec<u8>,
    text: String,
    time: String,
    color: Option<[u8; 3]>,
    visible: bool,
}

fn hex_bytes(bytes: &[u8]) -> String {
    let mut hex = String::with_capacity(bytes.len().saturating_mul(3));
    for (index, byte) in bytes.iter().enumerate() {
        if index != 0 {
            hex.push(' ');
        }
        write!(hex, "{byte:02X}").expect("writing to a String cannot fail");
    }
    hex
}

pub struct Monitor {
    settings: Settings,
    worker: Option<Worker>,
    logger: Logger,
    ports: Vec<(String, String)>,
    port_rx: crossbeam_channel::Receiver<Result<Vec<(String, String)>, String>>,
    port_tx: crossbeam_channel::Sender<Result<Vec<(String, String)>, String>>,
    lines: VecDeque<Line>,
    engine: Engine,
    counts: Vec<usize>,
    visible: Vec<usize>,
    dirty: bool,
    status: String,
    error: String,
    connected: bool,
    desired: bool,
    last_attempt: Instant,
    start: Option<Instant>,
    rx: u64,
    tx: u64,
    rate: f64,
    rate_bytes: u64,
    rate_time: Instant,
    next_id: u64,
    buffer_bytes: usize,
    paused: bool,
    pause_cutoff: u64,
    auto: bool,
    hex: bool,
    ansi: bool,
    latin: bool,
    selected: BTreeSet<u64>,
    send: String,
    hex_send: bool,
    ending: usize,
    history: Vec<String>,
    history_pos: usize,
    search: String,
    search_match: Option<u64>,
    logging: bool,
    log_filtered: bool,
    log_time: bool,
    rotation: u64,
    dtr: bool,
    rts: bool,
    dialog_tx: crossbeam_channel::Sender<Reply>,
    dialog_rx: crossbeam_channel::Receiver<Reply>,
    context: egui::Context,
    dialog_pending: bool,
}
impl Monitor {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let loaded = settings::load();
        let error = loaded.as_ref().err().cloned().unwrap_or_default();
        let mut settings = loaded.unwrap_or_default();
        settings.limit = settings.limit.clamp(100, 200000);
        settings.font = settings.font.clamp(10.0, 28.0);
        let engine = Engine::new(&settings.filters);
        let (port_tx, port_rx) = crossbeam_channel::bounded(4);
        let (dialog_tx, dialog_rx) = crossbeam_channel::bounded(4);
        let app = Self {
            settings,
            worker: None,
            logger: Logger::new(cc.egui_ctx.clone()),
            ports: Vec::new(),
            port_rx,
            port_tx,
            lines: VecDeque::new(),
            engine,
            counts: Vec::new(),
            visible: Vec::new(),
            dirty: true,
            status: "Disconnected".into(),
            error,
            connected: false,
            desired: false,
            last_attempt: Instant::now(),
            start: None,
            rx: 0,
            tx: 0,
            rate: 0.0,
            rate_bytes: 0,
            rate_time: Instant::now(),
            next_id: 0,
            buffer_bytes: 0,
            paused: false,
            pause_cutoff: 0,
            auto: true,
            hex: false,
            ansi: false,
            latin: false,
            selected: BTreeSet::new(),
            send: String::new(),
            hex_send: false,
            ending: 1,
            history: Vec::new(),
            history_pos: 0,
            search: String::new(),
            search_match: None,
            logging: false,
            log_filtered: false,
            log_time: true,
            rotation: 0,
            dtr: false,
            rts: false,
            dialog_tx,
            dialog_rx,
            context: cc.egui_ctx.clone(),
            dialog_pending: false,
        };
        app.refresh(&cc.egui_ctx);
        app
    }
    fn refresh(&self, ctx: &egui::Context) {
        let tx = self.port_tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let ports = serialport::available_ports()
                .map(|ports| {
                    ports
                        .into_iter()
                        .map(|p| {
                            let label = match p.port_type {
                                serialport::SerialPortType::UsbPort(info) => format!(
                                    "{} — {}",
                                    p.port_name,
                                    info.product.unwrap_or_default()
                                ),
                                _ => p.port_name.clone(),
                            };
                            (p.port_name, label)
                        })
                        .collect()
                })
                .map_err(|e| e.to_string());
            let _ = tx.try_send(ports);
            ctx.request_repaint();
        });
    }
    fn connection(&mut self, ctx: &egui::Context) {
        if self.desired {
            self.desired = false;
            if let Some(w) = &self.worker {
                let _ = w.tx.try_send(Command::Close);
            }
            self.status = "Disconnecting…".into();
        } else if !self.settings.port.is_empty() {
            self.desired = true;
            self.connect(ctx);
        }
    }
    fn connect(&mut self, ctx: &egui::Context) {
        self.last_attempt = Instant::now();
        self.status = "Connecting…".into();
        self.worker = Some(Worker::start(self.settings.clone(), ctx.clone()));
    }
    fn command(&mut self, c: Command) {
        if let Some(w) = &self.worker {
            if let Err(e) = w.tx.try_send(c) {
                self.error = e.to_string();
            }
        }
    }
    fn job(&mut self, j: Job) {
        if let Err(e) = self.logger.tx.try_send(j) {
            self.error = format!("File worker queue full or closed: {e}");
            self.logging = false;
        }
    }
    fn export(&mut self) {
        let text = self
            .visible
            .iter()
            .filter_map(|i| self.lines.get(*i))
            .map(|l| {
                format!(
                    "{}{}\n",
                    if self.settings.timestamps {
                        format!("[{}] ", l.time)
                    } else {
                        String::new()
                    },
                    self.display(l)
                )
            })
            .collect::<String>();
        self.dialog(Request::Export(text));
    }
    fn dialog(&mut self, request: Request) {
        if !self.dialog_pending {
            self.dialog_pending = true;
            file_dialog::open(request, self.dialog_tx.clone(), self.context.clone());
        }
    }
    fn display(&self, l: &Line) -> String {
        if self.hex {
            let hex = hex_bytes(&l.bytes);
            let ascii = l
                .bytes
                .iter()
                .map(|b| {
                    if b.is_ascii_graphic() || *b == b' ' {
                        *b as char
                    } else {
                        '.'
                    }
                })
                .collect::<String>();
            format!("{hex} | {ascii}")
        } else if self.latin {
            l.bytes.iter().map(|b| char::from(*b)).collect()
        } else {
            l.text.clone()
        }
    }
    fn log_text<'a>(&self, line: &'a Line) -> Cow<'a, str> {
        let text = if self.hex || self.latin {
            Cow::Owned(self.display(line))
        } else {
            Cow::Borrowed(line.text.as_str())
        };
        if self.settings.timestamps {
            Cow::Owned(format!("[{}] {text}", line.time))
        } else {
            text
        }
    }
    fn send_data(&mut self) {
        let mut bytes = if self.hex_send {
            match self
                .send
                .split_whitespace()
                .map(|s| u8::from_str_radix(s, 16))
                .collect::<Result<Vec<_>, _>>()
            {
                Ok(b) => b,
                Err(e) => {
                    self.error = format!("Hex bytes must be space separated: {e}");
                    return;
                }
            }
        } else {
            self.send.as_bytes().to_vec()
        };
        if !self.hex_send {
            bytes.extend_from_slice([b"".as_slice(), b"\n", b"\r", b"\r\n"][self.ending]);
        }
        self.command(Command::Write(bytes));
        self.history.push(self.send.clone());
        if self.history.len() > 100 {
            self.history.remove(0);
        }
        self.history_pos = self.history.len();
        self.send.clear();
    }
    fn rebuild(&mut self) {
        self.engine = Engine::new(&self.settings.filters);
        self.counts = vec![0; self.settings.filters.len()];
        self.visible.clear();
        for (i, l) in self.lines.iter_mut().enumerate() {
            let (v, c, m) = self.engine.evaluate(&l.text);
            l.visible = v;
            l.color = c;
            for (n, matched) in m.into_iter().enumerate() {
                self.counts[n] += usize::from(matched);
            }
            if v {
                self.visible.push(i);
            }
        }
        self.dirty = false;
    }
    fn poll(&mut self, ctx: &egui::Context) {
        while let Ok(reply) = self.dialog_rx.try_recv() {
            self.dialog_pending = false;
            match reply {
                Reply::File(job) => {
                    if matches!(&job, Job::Start(..)) {
                        self.logging = true;
                    }
                    self.job(job);
                }
                Reply::Filters(filters) => {
                    self.settings.filters = filters;
                    self.dirty = true;
                }
                Reply::Error(e) => self.error = e,
                Reply::Cancel => {}
            }
        }
        if self.dirty {
            self.rebuild();
        }
        while let Ok(result) = self.port_rx.try_recv() {
            match result {
                Ok(p) => self.ports = p,
                Err(e) => self.error = e,
            }
        }
        while let Ok(e) = self.logger.errors.try_recv() {
            self.error = format!("File error: {e}");
            self.logging = false;
        }
        let events = self
            .worker
            .as_ref()
            .map(|w| w.rx.try_iter().collect::<Vec<_>>())
            .unwrap_or_default();
        for e in events {
            match e {
                Event::Connected => {
                    self.connected = true;
                    self.status = "Connected".into();
                    self.start = Some(Instant::now());
                    self.command(Command::Dtr(self.dtr));
                    self.command(Command::Rts(self.rts));
                }
                Event::Error(e) => self.error = e,
                Event::Disconnected => {
                    self.connected = false;
                    self.worker = None;
                    self.status = "Disconnected".into();
                    self.start = None;
                    if !self.settings.reconnect {
                        self.desired = false;
                    }
                }
                Event::Sent(n) => self.tx += n as u64,
                Event::Lines(lines, n) => {
                    self.rx += n as u64;
                    self.rate_bytes += n as u64;
                    for bytes in lines {
                        let text = String::from_utf8_lossy(&bytes).into_owned();
                        let time = chrono::Local::now().format("%H:%M:%S%.3f").to_string();
                        let (visible, color, matches) = self.engine.evaluate(&text);
                        if self.logging && (!self.log_filtered || visible) {
                            self.job(Job::Append(format!(
                                "{}{}\n",
                                if self.log_time {
                                    format!("[{time}] ")
                                } else {
                                    String::new()
                                },
                                text
                            )));
                        }
                        for (i, m) in matches.into_iter().enumerate() {
                            if m {
                                if let Some(n) = self.counts.get_mut(i) {
                                    *n += 1;
                                }
                            }
                        }
                        if visible {
                            self.visible.push(self.lines.len());
                        }
                        self.buffer_bytes += bytes.len() + text.len();
                        self.lines.push_back(Line {
                            id: self.next_id,
                            bytes,
                            text,
                            time,
                            color,
                            visible,
                        });
                        self.next_id += 1;
                    }
                    let mut removed = 0;
                    while self.lines.len() > self.settings.limit
                        || self.buffer_bytes > 64 * 1024 * 1024
                    {
                        if let Some(l) = self.lines.pop_front() {
                            self.buffer_bytes = self
                                .buffer_bytes
                                .saturating_sub(l.bytes.len() + l.text.len());
                            self.selected.remove(&l.id);
                            let (_, _, matches) = self.engine.evaluate(&l.text);
                            for (i, m) in matches.into_iter().enumerate() {
                                if m {
                                    if let Some(n) = self.counts.get_mut(i) {
                                        *n = n.saturating_sub(1);
                                    }
                                }
                            }
                            removed += 1;
                        } else {
                            break;
                        }
                    }
                    if removed > 0 {
                        self.visible = self
                            .visible
                            .iter()
                            .filter_map(|i| i.checked_sub(removed))
                            .collect();
                    }
                }
            }
        }
        if self.rate_time.elapsed() >= Duration::from_secs(1) {
            self.rate = self.rate_bytes as f64 / self.rate_time.elapsed().as_secs_f64();
            self.rate_bytes = 0;
            self.rate_time = Instant::now();
        }
        if self.desired
            && self.worker.is_none()
            && self.settings.reconnect
            && self.last_attempt.elapsed() > Duration::from_secs(2)
        {
            self.connect(ctx);
        }
        if self.connected || self.desired {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if self.dirty {
            self.rebuild();
        }
    }
    fn connection_settings(&mut self, ui: &mut egui::Ui) {
        ui.vertical(|ui| {
            ui.set_min_width(230.0);
            ui.label(egui::RichText::new("Serial connection").strong());
            ui.label("Custom port path");
            ui.add(
                egui::TextEdit::singleline(&mut self.settings.port)
                    .desired_width(140.0)
                    .hint_text("Custom port path"),
            );
            ui.add(
                egui::DragValue::new(&mut self.settings.baud)
                    .range(1..=4_000_000)
                    .prefix("Custom baud "),
            );
            ui.add(
                egui::DragValue::new(&mut self.settings.bits)
                    .range(5..=8)
                    .prefix("Data bits "),
            );
            ui.label("Parity");
            egui::ComboBox::from_id_salt("parity")
                .selected_text(["None", "Odd", "Even"][self.settings.parity.min(2)])
                .show_ui(ui, |ui| {
                    for (i, s) in ["None", "Odd", "Even"].iter().enumerate() {
                        ui.selectable_value(&mut self.settings.parity, i, *s);
                    }
                });
            ui.add(
                egui::DragValue::new(&mut self.settings.stops)
                    .range(1..=2)
                    .prefix("Stop bits "),
            );
            ui.label("Flow control");
            egui::ComboBox::from_id_salt("flow")
                .selected_text(["None", "Software", "Hardware"][self.settings.flow.min(2)])
                .show_ui(ui, |ui| {
                    for (i, s) in ["None", "Software", "Hardware"].iter().enumerate() {
                        ui.selectable_value(&mut self.settings.flow, i, *s);
                    }
                });
            ui.checkbox(&mut self.settings.reconnect, "Auto-reconnect");
            ui.separator();
            if ui.checkbox(&mut self.dtr, "DTR").changed() {
                self.command(Command::Dtr(self.dtr));
            }
            if ui.checkbox(&mut self.rts, "RTS").changed() {
                self.command(Command::Rts(self.rts));
            }
        });
    }
    fn log_options(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.label(egui::RichText::new("Reading").strong());
        ui.checkbox(&mut self.auto, "Auto-scroll to new lines");
        ui.checkbox(&mut self.settings.timestamps, "Show timestamps");
        ui.checkbox(&mut self.hex, "Show hex + ASCII");
        ui.checkbox(&mut self.latin, "Decode as Latin-1");
        ui.checkbox(&mut self.ansi, "Render ANSI colors");
        ui.separator();
        ui.label(egui::RichText::new("Save & copy").strong());
        if ui.button("Export visible lines…    Ctrl+S").clicked() {
            self.export();
            ui.close_menu();
        }
        for (label, raw_hex) in [
            ("Copy selected lines", false),
            ("Copy selected lines as hex", true),
        ] {
            if ui
                .add_enabled(!self.selected.is_empty(), egui::Button::new(label))
                .clicked()
            {
                ctx.copy_text(
                    self.lines
                        .iter()
                        .filter(|line| self.selected.contains(&line.id))
                        .map(|line| {
                            if raw_hex {
                                hex_bytes(&line.bytes)
                            } else {
                                self.display(line)
                            }
                        })
                        .collect::<Vec<_>>()
                        .join("\n"),
                );
                ui.close_menu();
            }
        }
        if ui
            .checkbox(&mut self.logging, "Record incoming data to file…")
            .changed()
        {
            if self.logging {
                self.logging = false;
                self.dialog(Request::Log(self.rotation * 1024 * 1024));
            } else {
                self.job(Job::Stop);
            }
        }
        ui.collapsing("Recording settings", |ui| {
            ui.checkbox(&mut self.log_filtered, "Save filtered lines only");
            ui.checkbox(&mut self.log_time, "Include timestamps");
            ui.add(
                egui::DragValue::new(&mut self.rotation)
                    .range(0..=4096)
                    .prefix("Rotate at MB "),
            );
            ui.weak("0 MB disables rotation");
        });
        ui.separator();
        if ui.button("Clear log    Ctrl+L").clicked() {
            self.lines.clear();
            self.visible.clear();
            self.counts.fill(0);
            self.buffer_bytes = 0;
            self.selected.clear();
            self.dirty = true;
            ui.close_menu();
        }
    }
    fn filters(&mut self, ui: &mut egui::Ui) {
        ui.heading("Filters");
        ui.label(
            egui::RichText::new("Applied even when this panel is hidden")
                .small()
                .weak(),
        );
        let before = serde_json::to_string(&self.settings.filters).unwrap_or_default();
        ui.horizontal(|ui| {
            if ui.button("+ Add").clicked() {
                self.settings.filters.push(Filter::default());
            }
            if ui.button("Load").clicked() {
                self.dialog(Request::LoadFilters);
            }
            if ui.button("Save").clicked() {
                self.dialog(Request::SaveFilters(self.settings.filters.clone()));
            }
        });
        let mut remove = None;
        let mut swap = None;
        for (i, f) in self.settings.filters.iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                ui.add_space(4.0);
                egui::Frame::new()
                    .fill(ui.visuals().faint_bg_color)
                    .stroke(egui::Stroke::new(
                        1.0_f32,
                        ui.visuals().widgets.noninteractive.bg_stroke.color,
                    ))
                    .corner_radius(10)
                    .inner_margin(8)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                        ui.spacing_mut().button_padding = egui::vec2(5.0, 3.0);
                        ui.spacing_mut().interact_size.y = 24.0;
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut f.enabled, "")
                                .on_hover_text("Enable filter");
                            ui.label(
                                egui::RichText::new(format!(
                                    "{}",
                                    self.counts.get(i).copied().unwrap_or(0)
                                ))
                                .small()
                                .weak(),
                            );
                            ui.spacing_mut().item_spacing.x = 4.0;
                            if crate::ui::icon_button(
                                ui,
                                crate::ui::Icon::Up,
                                "Move filter up",
                                false,
                            )
                            .clicked()
                                && i > 0
                            {
                                swap = Some((i, i - 1));
                            }
                            if crate::ui::icon_button(
                                ui,
                                crate::ui::Icon::Down,
                                "Move filter down",
                                false,
                            )
                            .clicked()
                            {
                                swap = Some((i, i + 1));
                            }
                            if crate::ui::icon_button(
                                ui,
                                crate::ui::Icon::Close,
                                "Delete filter",
                                false,
                            )
                            .clicked()
                            {
                                remove = Some(i);
                            }
                        });
                        ui.add(
                            egui::TextEdit::singleline(&mut f.pattern)
                                .desired_width(f32::INFINITY)
                                .hint_text("Match a pattern…"),
                        );
                        ui.horizontal(|ui| {
                            ui.toggle_value(&mut f.case_sensitive, "Aa")
                                .on_hover_text("Case sensitive");
                            ui.toggle_value(&mut f.regex, ".*")
                                .on_hover_text("Regular expression");
                            ui.color_edit_button_srgb(&mut f.color)
                                .on_hover_text("Match color");
                            for (mode, icon, hint) in [
                                (Mode::Include, crate::ui::Icon::Include, "Include matches"),
                                (Mode::Exclude, crate::ui::Icon::Exclude, "Exclude matches"),
                                (
                                    Mode::Highlight,
                                    crate::ui::Icon::Highlight,
                                    "Highlight matches",
                                ),
                            ] {
                                if crate::ui::icon_button(ui, icon, hint, f.mode == mode).clicked()
                                {
                                    f.mode = mode;
                                }
                            }
                        });
                        if let Some(Some(e)) = self.engine.errors.get(i) {
                            ui.colored_label(Color32::LIGHT_RED, e);
                        }
                    });
            });
        }
        if let Some(i) = remove {
            self.settings.filters.remove(i);
        }
        if let Some((a, b)) = swap {
            if b < self.settings.filters.len() {
                self.settings.filters.swap(a, b);
            }
        }
        if before != serde_json::to_string(&self.settings.filters).unwrap_or_default() {
            self.dirty = true;
        }
    }
}
impl eframe::App for Monitor {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        crate::ui::theme(ctx, self.settings.dark);
        self.poll(ctx);
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::L)) {
            self.lines.clear();
            self.visible.clear();
            self.counts.fill(0);
            self.buffer_bytes = 0;
            self.selected.clear();
            self.dirty = true;
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::F)) {
            ctx.memory_mut(|m| m.request_focus(egui::Id::new("log_search")));
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::S)) {
            self.export();
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::K)) {
            self.connection(ctx);
        }
        egui::TopBottomPanel::top("connection")
            .frame(
                egui::Frame::new()
                    .fill(ctx.style().visuals.panel_fill)
                    .inner_margin(egui::Margin::symmetric(20, 8)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("S / M")
                            .monospace()
                            .strong()
                            .size(18.0)
                            .color(crate::ui::ACCENT),
                    );
                    ui.add_space(5.0);
                    ui.heading("Serial Monitor");
                    ui.add_space(8.0);
                    let status_color = if self.connected {
                        crate::ui::ACCENT
                    } else {
                        ui.visuals().weak_text_color()
                    };
                    crate::ui::badge(
                        ui,
                        &self.status.to_uppercase(),
                        status_color,
                        self.connected,
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.menu_button("Settings", |ui| {
                            ui.checkbox(&mut self.settings.dark, "Dark theme");
                            ui.add(
                                egui::Slider::new(&mut self.settings.font, 10.0..=28.0)
                                    .text("Log font size"),
                            );
                            ui.add(
                                egui::DragValue::new(&mut self.settings.limit)
                                    .range(100..=200000)
                                    .prefix("Buffer limit ")
                                    .suffix(" lines"),
                            );
                        });
                        ui.menu_button("Connection settings", |ui| self.connection_settings(ui));
                    });
                });
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new("PORT").small().weak());
                    egui::ComboBox::from_id_salt("port")
                        .selected_text(if self.settings.port.is_empty() {
                            "Select port"
                        } else {
                            &self.settings.port
                        })
                        .show_ui(ui, |ui| {
                            for (port, label) in &self.ports {
                                ui.selectable_value(&mut self.settings.port, port.clone(), label);
                            }
                        });
                    if ui.button("Refresh").clicked() {
                        self.refresh(ctx);
                    }
                    ui.label(egui::RichText::new("BAUD").small().weak());
                    egui::ComboBox::from_id_salt("baud")
                        .selected_text(self.settings.baud.to_string())
                        .show_ui(ui, |ui| {
                            for baud in [
                                300, 1200, 2400, 4800, 9600, 19200, 38400, 57600, 115200, 230400,
                                460800, 921600,
                            ] {
                                ui.selectable_value(
                                    &mut self.settings.baud,
                                    baud,
                                    baud.to_string(),
                                );
                            }
                        });
                    if ui
                        .add(crate::ui::primary(if self.desired {
                            "Disconnect"
                        } else {
                            "Connect"
                        }))
                        .clicked()
                    {
                        self.connection(ctx);
                    }
                });
            });
        if self.settings.filters_visible {
            egui::SidePanel::left("filters")
                .default_width(280.0)
                .min_width(250.0)
                .resizable(true)
                .frame(
                    egui::Frame::new()
                        .fill(ctx.style().visuals.panel_fill)
                        .inner_margin(16),
                )
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| self.filters(ui));
                });
        }
        egui::TopBottomPanel::bottom("send")
            .frame(
                egui::Frame::new()
                    .fill(ctx.style().visuals.panel_fill)
                    .inner_margin(egui::Margin::symmetric(20, 12)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 28.0;
                    crate::ui::metric(ui, "RECEIVED", format!("{} B", self.rx));
                    crate::ui::metric(ui, "SENT", format!("{} B", self.tx));
                    crate::ui::metric(
                        ui,
                        "TRANSFER RATE",
                        format!("{:.1} KB/s", self.rate / 1000.0),
                    );
                    crate::ui::metric(ui, "BUFFER", format!("{} lines", self.lines.len()));
                    crate::ui::metric(
                        ui,
                        "SESSION",
                        format!(
                            "{}s",
                            self.start.map(|s| s.elapsed().as_secs()).unwrap_or(0)
                        ),
                    );
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let response = ui.add(
                        egui::TextEdit::singleline(&mut self.send)
                            .desired_width((ui.available_width() - 360.0).max(80.0))
                            .hint_text("Send text or space-separated hex bytes"),
                    );
                    if response.has_focus() {
                        if ui.input(|i| i.key_pressed(egui::Key::ArrowUp)) && self.history_pos > 0 {
                            self.history_pos -= 1;
                            self.send = self.history[self.history_pos].clone();
                        }
                        if ui.input(|i| i.key_pressed(egui::Key::ArrowDown)) {
                            self.history_pos = (self.history_pos + 1).min(self.history.len());
                            self.send = self
                                .history
                                .get(self.history_pos)
                                .cloned()
                                .unwrap_or_default();
                        }
                    }
                    ui.checkbox(&mut self.hex_send, "Hex");
                    egui::ComboBox::from_id_salt("ending")
                        .selected_text(["None", "LF", "CR", "CRLF"][self.ending])
                        .show_ui(ui, |ui| {
                            for (i, s) in ["None", "LF", "CR", "CRLF"].iter().enumerate() {
                                ui.selectable_value(&mut self.ending, i, *s);
                            }
                        });
                    if crate::ui::send_button(ui, self.connected).clicked()
                        || (self.connected
                            && response.lost_focus()
                            && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                    {
                        self.send_data();
                    }
                });
            });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(ctx.style().visuals.extreme_bg_color).inner_margin(18)).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Live log");
                ui.label(egui::RichText::new(format!("{} / {} lines",self.visible.len(),self.lines.len())).small().weak());
                let count=self.settings.filters.iter().filter(|f|f.enabled).count();
                ui.toggle_value(&mut self.settings.filters_visible,format!("Filters ({count})")).on_hover_text("Show or hide filters. Hidden filters still apply.");
                let pause_label=if self.paused {"Resume"}else {"Pause"};
                if ui.toggle_value(&mut self.paused,pause_label).on_hover_text("Pause the display; serial input and recording continue").changed() {self.pause_cutoff=self.next_id;}
                ui.menu_button("Log menu",|ui|self.log_options(ui,ctx));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui| {
                    if self.logging {crate::ui::badge(ui,"RECORDING",crate::ui::ACCENT,true);}
                    else {ui.label(egui::RichText::new("LIVE STREAM").small().weak());}
                });
            });
            let display_len = if self.paused {
                self.visible.partition_point(|i| self.lines[*i].id < self.pause_cutoff)
            } else {
                self.visible.len()
            };
            let mut search_target = None;
            {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Search");
                    let search_width = (ui.available_width() - 200.0).clamp(140.0, 420.0);
                    if ui.add(
                        egui::TextEdit::singleline(&mut self.search)
                            .desired_width(search_width)
                            .hint_text("Search log…  Ctrl+F")
                            .id(egui::Id::new("log_search")),
                    ).changed() {
                        self.search_match = None;
                    }
                    let previous = crate::ui::icon_button(
                        ui, crate::ui::Icon::Up, "Previous search match", false,
                    ).clicked();
                    let next = crate::ui::icon_button(
                        ui, crate::ui::Icon::Down, "Next search match", false,
                    ).clicked();
                    if crate::ui::icon_button(ui, crate::ui::Icon::Close, "Clear search", false).clicked() {
                        self.search.clear();
                        self.search_match = None;
                    }
                    let query = self.search.to_lowercase();
                    let mut hits = Vec::new();
                    if !query.is_empty() {
                        for (row, &index) in self.visible[..display_len].iter().enumerate() {
                            let line = &self.lines[index];
                            let text = self.log_text(line);
                            let text = if self.ansi && !self.hex && text.contains('\u{1b}') {
                                Cow::Owned(
                                    crate::ansi::layout(&text, self.settings.font, Color32::WHITE).text,
                                )
                            } else {
                                text
                            };
                            if text.to_lowercase().contains(&query) {
                                hits.push((row, line.id));
                            }
                        }
                    }
                    ui.label(format!("{} matches", hits.len()));
                    if !hits.is_empty() && (previous || next) {
                        let index = if previous {
                            let before = self.search_match
                                .map_or(0, |id| hits.partition_point(|&(_, hit)| hit < id));
                            (before + hits.len() - 1) % hits.len()
                        } else {
                            self.search_match
                                .map_or(0, |id| hits.partition_point(|&(_, hit)| hit <= id))
                                % hits.len()
                        };
                        let (row, id) = hits[index];
                        search_target = Some(row);
                        self.search_match = Some(id);
                        self.auto = false;
                    }
                    if self.search_match.is_some_and(|id| {
                        hits.binary_search_by_key(&id, |&(_, hit)| hit).is_err()
                    }) {
                        self.search_match = None;
                    }
                });
            }
            if !self.error.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(Color32::LIGHT_RED, &self.error);
                    if ui.small_button("Dismiss").clicked() {
                        self.error.clear();
                    }
                });
            }
            ui.separator();
            if display_len == 0 && !self.paused {
                ui.add_space((ui.available_height()*0.25).max(12.0));
                ui.vertical_centered(|ui| {
                    ui.heading(if self.lines.is_empty() {if self.connected {"Waiting for incoming data"}else {"Connect a device to get started"}}else {"No matching lines"});
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new(if !self.lines.is_empty() {"Open Filters to adjust which buffered lines are shown."}else if self.connected {"Incoming lines will appear here automatically."}else {"Select a port and baud rate at the top, then press Connect."}).weak());
                    ui.add_space(18.0);
                    ui.label(egui::RichText::new("Ctrl+K  Connect     ·     Ctrl+F  Search     ·     Ctrl+S  Export").small().weak());
                });
                return;
            }
            // Match the physical-pixel rounding used by the text layout.
            let scale = ctx.pixels_per_point();
            let font_height = ui.fonts(|fonts| fonts.row_height(&egui::FontId::monospace(self.settings.font)));
            let row_height = ((font_height + 4.0) * scale).ceil() / scale;
            ui.spacing_mut().item_spacing.y = 2.0;
            let mut scroll = egui::ScrollArea::both()
                .stick_to_bottom(self.auto)
                .auto_shrink([false, false]);
            if self.paused {
                ui.label("Display paused — input and file logging continue; old rows may expire at the buffer limit.");
            }
            if let Some(target) = search_target {
                let stride = row_height + ui.spacing().item_spacing.y;
                let offset = (target as f32 * stride - ui.available_height() / 2.0).max(0.0);
                scroll = scroll.scroll_offset(egui::vec2(0.0, offset));
            }
            {
                let output = scroll.show_rows(ui, row_height, display_len, |ui, range| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                    for row in range {
                        let line = &self.lines[self.visible[row]];
                        let text = self.log_text(line);
                        let color = line
                            .color
                            .map(|c| Color32::from_rgb(c[0], c[1], c[2]))
                            .unwrap_or(ui.visuals().text_color());
                        let mut label = if self.ansi && !self.hex {
                            crate::ansi::layout(&text, self.settings.font, color)
                        } else {
                            let mut job = egui::text::LayoutJob::default();
                            job.append(
                                &text,
                                0.0,
                                egui::TextFormat {
                                    font_id: egui::FontId::monospace(self.settings.font),
                                    color,
                                    ..Default::default()
                                },
                            );
                            job
                        };
                        label.break_on_newline = false;
                        label.first_row_min_height = row_height;
                        let fill = if self.search_match == Some(line.id) {
                            ui.visuals().selection.stroke.color.gamma_multiply(0.25)
                        } else if self.selected.contains(&line.id) {
                            ui.visuals().selection.bg_fill
                        } else {
                            Color32::TRANSPARENT
                        };
                        let response = ui.push_id(line.id, |ui| {
                            egui::Frame::new().fill(fill).show(ui, |ui| {
                                ui.add(egui::Label::new(label).extend().selectable(true))
                            })
                            .inner
                        })
                        .inner;
                        if response.clicked() {
                            if !ui.input(|i| i.modifiers.command || i.modifiers.shift) {
                                self.selected.clear();
                            }
                            if !self.selected.insert(line.id) {
                                self.selected.remove(&line.id);
                            }
                        }
                    }
                });
                if ctx.input(|i| i.raw_scroll_delta.y > 0.0)
                    && output
                        .inner_rect
                        .contains(ctx.pointer_hover_pos().unwrap_or_default())
                {
                    self.auto = false;
                }
            }
        });
    }
    fn save(&mut self, _storage: &mut dyn eframe::Storage) {
        self.job(Job::Settings(self.settings.clone()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::App;

    #[test]
    fn hex_preserves_nonprinting_and_invalid_utf8_bytes() {
        assert_eq!(hex_bytes(b"A\0\t\x1b\x7f\xff"), "41 00 09 1B 7F FF");
        assert_eq!(hex_bytes(b""), "");
    }

    #[test]
    fn crlf_separated_lines_are_visible() {
        let ctx = egui::Context::default();
        let mut monitor = Monitor::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
        monitor.settings = Settings::default();
        monitor.settings.timestamps = false;
        monitor.error.clear();
        let (tx, _commands) = crossbeam_channel::bounded(4);
        let (events, rx) = crossbeam_channel::bounded(4);
        monitor.worker = Some(Worker { tx, rx });

        let bytes = b"first line\r\nsecond line\r\nthird line";
        let mut parser = crate::line_buffer::LineBuffer::default();
        let mut lines = parser.push(bytes);
        lines.extend(parser.flush(true));
        events.send(Event::Lines(lines, bytes.len())).unwrap();

        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1200.0, 800.0),
                )),
                ..Default::default()
            },
            |ctx| monitor.update(ctx, &mut eframe::Frame::_new_kittest()),
        );
        for expected in ["first line", "second line", "third line"] {
            assert!(
                output.shapes.iter().any(|clipped| {
                    matches!(&clipped.shape, egui::Shape::Text(text)
                        if text.galley.text() == expected && clipped.clip_rect.contains(text.pos))
                }),
                "missing visible log row {expected}"
            );
        }
    }
}

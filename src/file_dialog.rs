use crate::filter::Filter;
use crate::logger::Job;
use crossbeam_channel::Sender;
pub enum Reply {
    File(Job),
    Filters(Vec<Filter>),
    Error(String),
    Cancel,
}
pub enum Request {
    Export(String),
    Log(u64),
    LoadFilters,
    SaveFilters(Vec<Filter>),
}
pub fn open(request: Request, tx: Sender<Reply>, ctx: eframe::egui::Context) {
    std::thread::spawn(move || {
        let result = (|| -> Result<Reply, String> {
            Ok(match request {
                Request::Export(text) => match rfd::FileDialog::new()
                    .set_file_name("serial.log")
                    .save_file()
                {
                    Some(p) => Reply::File(Job::Export(p, text)),
                    None => Reply::Cancel,
                },
                Request::Log(size) => match rfd::FileDialog::new()
                    .set_file_name("serial.log")
                    .save_file()
                {
                    Some(p) => Reply::File(Job::Start(p, size)),
                    None => Reply::Cancel,
                },
                Request::LoadFilters => match rfd::FileDialog::new()
                    .add_filter("JSON", &["json"])
                    .pick_file()
                {
                    Some(p) => {
                        let bytes = std::fs::read(p).map_err(|e| e.to_string())?;
                        Reply::Filters(serde_json::from_slice(&bytes).map_err(|e| e.to_string())?)
                    }
                    None => Reply::Cancel,
                },
                Request::SaveFilters(filters) => match rfd::FileDialog::new()
                    .set_file_name("filters.json")
                    .save_file()
                {
                    Some(p) => Reply::File(Job::Export(
                        p,
                        serde_json::to_string_pretty(&filters).map_err(|e| e.to_string())?,
                    )),
                    None => Reply::Cancel,
                },
            })
        })();
        let _ = tx.send(result.unwrap_or_else(Reply::Error));
        ctx.request_repaint();
    });
}

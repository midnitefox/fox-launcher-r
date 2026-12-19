use std::sync::mpsc::Sender;
pub enum Event {
    Agility(bool, anyhow::Result<()>),
    ProgressFiles(anyhow::Result<(String, String)>),
    ModRead(anyhow::Result<crate::mods::install::Package>),
    ModSaved(anyhow::Result<crate::mods::install::Receipt>),
    Libraries(u64, String, Vec<crate::model::Row>),
    Line(String),
    State(String, bool, f32),
    Minimize(bool),
    Finish(String),
    List(Vec<crate::model::Row>),
}
#[derive(Clone)]
pub struct Channel(pub Sender<Event>);
impl Channel {
    pub fn line(&self, text: &str) {
        let _ = self.0.send(Event::Line(text.to_owned()));
    }
    pub fn status(&self, text: &str, active: bool, done: Option<u64>, total: Option<u64>) {
        let percent = done
            .zip(total)
            .filter(|(_, b)| *b > 0)
            .map(|(a, b)| a as f32 / b as f32)
            .unwrap_or_default()
            .clamp(0., 1.);
        let _ = self.0.send(Event::State(text.into(), active, percent));
    }
    pub fn minimize(&self, yes: bool) {
        let _ = self.0.send(Event::Minimize(yes));
    }
}

//! The conversation with OpenRecord.

use std::collections::BTreeMap;
use std::io::{Read, Write};

use openrecord_plugin_kit::protocol::Outcome;
use openrecord_plugin_kit::sdk::{Draw, Event, PluginSession, SdkError};

use crate::listen::{Listeners, Wanted};
use crate::picture::Picture;
use crate::settings::{offered, Settings};

/// The same as in `plugin.json`: OpenRecord checks.
pub const PLUGIN_ID: &str = "studio.openrecord.spectrum";
pub const PLUGIN_VERSION: &str = env!("CARGO_PKG_VERSION");

/// A source nobody asked a picture of for so many heartbeats, a second each,
/// is not listened to and gives its memory back.
const ASLEEP_AFTER: u32 = 3;

/// One source of a scene.
struct Source {
    settings: Settings,
    wanted: Wanted,
    /// Made at the first picture asked for.
    picture: Option<Picture>,
    /// Heartbeats since a picture was asked for.
    quiet: u32,
}

impl Source {
    fn new(settings: Settings) -> Self {
        Self {
            wanted: Wanted::of(&settings),
            settings,
            picture: None,
            quiet: 0,
        }
    }
}

#[derive(Default)]
struct Plugin {
    sources: BTreeMap<u32, Source>,
    listeners: Listeners,
}

/// Talk to OpenRecord until it says to stop.
pub fn run<R: Read, W: Write>(input: R, output: W) -> Result<(), SdkError> {
    let mut session = PluginSession::connect(input, output, PLUGIN_ID, PLUGIN_VERSION)?;
    session.offer_settings(offered())?;
    let mut plugin = Plugin::default();
    loop {
        match session.next_event()? {
            Event::PictureSettings { picture, settings } => {
                let source = Source::new(Settings::read(&settings));
                plugin.sources.insert(picture, source);
            }
            Event::PictureEnd(picture) => {
                plugin.sources.remove(&picture);
                plugin.listen(&mut session)?;
            }
            Event::Spectrum(spectrum) => plugin.listeners.hear(spectrum),
            Event::Draw(asked) => plugin.answer(&mut session, asked)?,
            Event::Tick(_) => plugin.rest(&mut session)?,
            Event::Shutdown | Event::Closed => return Ok(()),
            _ => {}
        }
    }
}

impl Plugin {
    /// Listen to what the sources being drawn need, and to nothing else.
    fn listen<R: Read, W: Write>(
        &mut self,
        session: &mut PluginSession<R, W>,
    ) -> Result<(), SdkError> {
        let drawn = self.sources.values().filter(|one| one.picture.is_some());
        for call in self.listeners.settle(drawn.map(|one| &one.wanted)) {
            if let Outcome::Refused(refusal) = session.request(call)? {
                session.log(&format!("a sound cannot be listened to: {refusal:?}"))?;
            }
        }
        Ok(())
    }

    fn answer<R: Read, W: Write>(
        &mut self,
        session: &mut PluginSession<R, W>,
        asked: Draw,
    ) -> Result<(), SdkError> {
        let default = || Source::new(Settings::default());
        let source = self.sources.entry(asked.picture).or_insert_with(default);
        source.quiet = 0;
        let woken = source.picture.is_none();
        let settings = &source.settings;
        let picture = source
            .picture
            .get_or_insert_with(|| Picture::new(settings.clone()));
        let heard = self.listeners.heard(&source.wanted, asked.time_us);
        let (width, height) = picture.size();
        match picture.draw(asked.time_us, heard) {
            Some(rgba) => session.frame(asked, width, height, rgba)?,
            None => session.no_frame(asked)?,
        }
        if woken {
            self.listen(session)?;
        }
        Ok(())
    }

    /// A heartbeat went by: put to sleep the sources that are not looked at.
    fn rest<R: Read, W: Write>(
        &mut self,
        session: &mut PluginSession<R, W>,
    ) -> Result<(), SdkError> {
        let mut slept = false;
        for source in self.sources.values_mut() {
            source.quiet = source.quiet.saturating_add(1);
            if source.quiet > ASLEEP_AFTER && source.picture.take().is_some() {
                slept = true;
            }
        }
        if slept {
            self.listen(session)?;
        }
        Ok(())
    }
}

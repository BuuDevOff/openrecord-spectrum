//! The program itself, talking over its pipes with a made-up OpenRecord.

use std::collections::BTreeMap;
use std::io::Write;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use openrecord_plugin_kit::protocol::media::read_payload;
use openrecord_plugin_kit::protocol::{
    read_frame, write_frame, Call, HostMessage, Outcome, PluginMessage, Refusal, PROTOCOL_VERSION,
};

mod sound;

/// What the program answered a picture asked for with.
#[derive(Debug, PartialEq)]
enum Shown {
    Same,
    Picture(u32, u32, Vec<u8>),
}

struct Host {
    program: Child,
    to: ChildStdin,
    from: ChildStdout,
    seq: u64,
    /// What it asked for besides the settings.
    calls: Vec<Call>,
    logs: Vec<String>,
    refuse: bool,
}

impl Host {
    fn start() -> Self {
        let mut program = Command::new(env!("CARGO_BIN_EXE_or-spectrum"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let (to, from) = (
            program.stdin.take().unwrap(),
            program.stdout.take().unwrap(),
        );
        let mut host = Self {
            program,
            to,
            from,
            seq: 0,
            calls: Vec::new(),
            logs: Vec::new(),
            refuse: false,
        };
        host.tell(&HostMessage::Hello {
            protocol: PROTOCOL_VERSION,
            host_api: "0.1.4".into(),
            plugin_id: "studio.openrecord.spectrum".into(),
            granted: vec!["video-source".into(), "audio-analysis".into()],
        });
        let welcome = host.read();
        assert!(
            matches!(welcome, PluginMessage::Welcome { plugin_version, .. }
            if plugin_version == env!("CARGO_PKG_VERSION"))
        );
        let PluginMessage::Request { id, call } = host.read() else {
            panic!("no settings offered");
        };
        assert!(call.is_well_formed());
        assert!(matches!(call, Call::OfferSettings { .. }));
        host.tell(&HostMessage::Reply {
            id,
            outcome: Outcome::Done,
        });
        host
    }

    fn tell(&mut self, message: &HostMessage) {
        write_frame(&mut self.to, message).unwrap();
        self.to.flush().unwrap();
    }

    fn read(&mut self) -> PluginMessage {
        read_frame(&mut self.from).unwrap().expect("an answer")
    }

    /// Read until something else than a request or a log, answering them.
    fn answer(&mut self) -> PluginMessage {
        loop {
            match self.read() {
                PluginMessage::Request { id, call } => {
                    assert!(call.is_well_formed(), "{call:?}");
                    self.calls.push(call);
                    let outcome = if self.refuse {
                        Outcome::Refused(Refusal::NotGranted)
                    } else {
                        Outcome::Done
                    };
                    self.tell(&HostMessage::Reply { id, outcome });
                }
                PluginMessage::Log { text } => self.logs.push(text),
                other => return other,
            }
        }
    }

    fn set(&mut self, picture: u32, settings: &[(&str, &str)]) {
        let settings = settings.iter().map(|(k, v)| (k.to_string(), v.to_string()));
        let settings: BTreeMap<_, _> = settings.collect();
        self.tell(&HostMessage::PictureSettings { picture, settings });
    }

    fn draw(&mut self, picture: u32, time_us: u64) -> Shown {
        self.seq += 1;
        let picture = Some(picture);
        self.tell(&HostMessage::DrawFrame {
            seq: self.seq,
            time_us,
            picture,
        });
        match self.answer() {
            PluginMessage::NoFrame { seq } => {
                assert_eq!(seq, self.seq);
                Shown::Same
            }
            PluginMessage::VideoFrame {
                seq,
                width,
                height,
                bytes,
            } => {
                assert_eq!((seq, bytes), (self.seq, width * height * 4));
                Shown::Picture(width, height, read_payload(&mut self.from, bytes).unwrap())
            }
            other => panic!("{other:?}"),
        }
    }

    /// Two heartbeats: a request may be sent between them.
    fn beat(&mut self) {
        for _ in 0..2 {
            self.seq += 1;
            let seq = self.seq;
            self.tell(&HostMessage::Ping { seq });
            assert_eq!(self.answer(), PluginMessage::Pong { seq });
        }
    }

    fn play(&mut self, listener: u32, time_us: u64, count: usize) {
        let heard = sound::music(time_us as f32 / 1e6, count);
        self.tell(&HostMessage::Spectrum {
            listener,
            time_us,
            peak: heard.peak,
            rms: heard.rms,
            bands: heard.bands,
            wave: heard.wave,
        });
    }

    fn stop(mut self) {
        self.tell(&HostMessage::Shutdown {});
        assert_eq!(self.answer(), PluginMessage::Goodbye {});
        assert!(self.program.wait().unwrap().success());
    }
}

#[test]
fn it_listens_draws_and_rests() {
    let mut host = Host::start();
    host.set(
        1,
        &[
            ("sound", "bus:music"),
            ("preset", "white"),
            ("picture", "640x180-60"),
        ],
    );
    let Shown::Picture(640, 180, silent) = host.draw(1, 0) else {
        panic!("no first picture");
    };
    host.beat();
    let listen = Call::Listen {
        listener: 0,
        sound: "bus:music".into(),
        bands: 48,
        wave: 0,
        per_second: 60,
    };
    assert_eq!(host.calls, [listen]);
    host.play(0, 20_000, 48);
    let Shown::Picture(_, _, loud) = host.draw(1, 20_000) else {
        panic!("the sound shows nothing");
    };
    let bright = |rgba: &[u8]| {
        rgba.as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[3] > 200)
            .count()
    };
    assert!(bright(&loud) > bright(&silent) * 3);
    // The sound stops being told: it falls, then there is nothing to draw.
    let after: Vec<_> = (2..400).map(|n| host.draw(1, n * 16_667)).collect();
    let last = after.iter().rposition(|one| *one != Shown::Same).unwrap();
    assert!((10..200).contains(&last), "{last}");
    assert!(matches!(&after[last], Shown::Picture(_, _, rgba) if *rgba == silent));
    host.stop();
}

#[test]
fn a_source_nobody_looks_at_is_not_listened_to() {
    let mut host = Host::start();
    host.set(3, &[]);
    host.draw(3, 0);
    for _ in 0..5 {
        host.beat();
    }
    assert_eq!(host.calls.len(), 2);
    assert_eq!(host.calls[1], Call::StopListening { listener: 0 });
    // Looked at again: drawn whole, and listened to.
    assert!(matches!(
        host.draw(3, 9_000_000),
        Shown::Picture(1280, 360, _)
    ));
    host.beat();
    assert!(matches!(host.calls[2], Call::Listen { listener: 0, .. }));
    host.tell(&HostMessage::EndPicture { picture: 3 });
    host.beat();
    assert_eq!(
        host.calls.last(),
        Some(&Call::StopListening { listener: 0 })
    );
    host.stop();
}

#[test]
fn new_settings_are_drawn_and_heard_at_once() {
    let mut host = Host::start();
    host.set(1, &[("style", "bars")]);
    host.draw(1, 0);
    host.set(1, &[("style", "wave"), ("picture", "720x720-30")]);
    assert!(matches!(host.draw(1, 16_000), Shown::Picture(720, 720, _)));
    host.beat();
    let last = host.calls.last().unwrap();
    assert!(
        matches!(
            last,
            Call::Listen {
                wave: 180,
                per_second: 30,
                ..
            }
        ),
        "{last:?}"
    );
    host.stop();
}

#[test]
fn a_sound_refused_is_silence_and_not_the_end() {
    let mut host = Host::start();
    host.refuse = true;
    assert!(matches!(host.draw(0, 0), Shown::Picture(..)));
    host.beat();
    assert_eq!(host.logs.len(), 1);
    assert_eq!(host.draw(0, 20_000), Shown::Same);
    host.stop();
}

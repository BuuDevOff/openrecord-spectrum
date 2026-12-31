//! The plugin in OpenRecord's own plugin host: packaged, signed, installed
//! and run as a user would have it, told a made-up sound, and asked for its
//! pictures.
//!
//! `OR_SPECTRUM` is the built program.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use openrecord_application::ports::plugin_host::PluginHostPort;
use openrecord_application::ports::plugin_pictures::{PluginPicture, PluginPictures, PluginView};
use openrecord_application::ports::sound_analysis::{
    AnalysisError, AnalysisWanted, Listening, SoundAnalysis, SoundHeard, SoundListener,
};
use openrecord_media_core::{MediaClock, SystemMediaClock, VideoFrame};
use openrecord_plugins::host::{HostConfig, PackageHost};
use openrecord_plugins::manifest::Target;
use openrecord_plugins::pack::pack;
use openrecord_plugins::runtime::PluginRuntime;
use openrecord_plugins::signature::SigningKey;
use openrecord_plugins::trust::{Publisher, TrustStore};

const PATIENCE: Duration = Duration::from_secs(60);

/// A sound of the same level everywhere, while it is on.
#[derive(Debug)]
struct Noise {
    on: Arc<AtomicBool>,
    clock: Arc<SystemMediaClock>,
}

#[derive(Debug)]
struct Heard(Arc<AtomicBool>);

impl Listening for Heard {}

impl Drop for Heard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

impl SoundAnalysis for Noise {
    fn listen(
        &self,
        wanted: AnalysisWanted,
        listener: Arc<dyn SoundListener>,
    ) -> Result<Box<dyn Listening>, AnalysisError> {
        let goes_on = Arc::new(AtomicBool::new(true));
        let (on, clock, going) = (
            Arc::clone(&self.on),
            Arc::clone(&self.clock),
            Arc::clone(&goes_on),
        );
        std::thread::spawn(move || {
            while going.load(Ordering::Acquire) {
                let level = if on.load(Ordering::Acquire) {
                    52_000
                } else {
                    0
                };
                listener.heard(SoundHeard {
                    time_us: clock.now().as_nanos().unwrap().unsigned_abs() / 1000,
                    peak: [level; 2],
                    rms: [level / 2; 2],
                    bands: vec![level; usize::from(wanted.bands) * 2],
                    wave: vec![32_768; usize::from(wanted.wave)],
                });
                std::thread::sleep(Duration::from_millis(16));
            }
        });
        Ok(Box::new(Heard(goes_on)))
    }
}

fn shown(rgba: &[u8]) -> usize {
    rgba.as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[3] > 200)
        .count()
}

#[test]
fn it_shows_a_sound_and_its_end() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("in-openrecord");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let key = SigningKey::from_seed(&[7; 32]);
    let program = PathBuf::from(std::env::var_os("OR_SPECTRUM").expect("the built program"));
    let programs = [(Target::current().unwrap(), program)];
    let description = Path::new(env!("CARGO_MANIFEST_DIR")).join("../plugin.json");
    let package = pack(&description, &programs, &root.join("package"), &key).unwrap();
    let publisher = Publisher {
        name: "The test".into(),
        key: key.public_key(),
        id_prefix: None,
    };
    let trust = TrustStore::new(None, vec![publisher]).unwrap();
    let on = Arc::new(AtomicBool::new(false));
    let clock = Arc::new(SystemMediaClock::new());
    let noise = Noise {
        on: Arc::clone(&on),
        clock,
    };
    let config = HostConfig::new(root.join("data"), trust).with_analysis(Arc::new(noise));
    let host = PackageHost::open(config).unwrap();
    let review = host.review(&package).unwrap();
    let id = review.manifest.id.clone();
    let asked = review.manifest.capabilities.clone();
    host.install(review, &asked).unwrap();
    let runtime = PluginRuntime::new(Arc::new(host), Arc::default());
    runtime.set_enabled(&id, true).unwrap();

    let deadline = Instant::now() + PATIENCE;
    while runtime.settings(&id).is_empty() {
        let status = &runtime.installed().unwrap()[0].status;
        assert!(
            Instant::now() < deadline,
            "no setting was offered: {status:?}"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(runtime.settings(&id).len(), 16);

    let settings = [
        ("preset", "white"),
        ("picture", "640x180-60"),
        ("gain", "10"),
    ];
    let view = PluginView {
        plugin: id.clone(),
        settings: settings
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect(),
        place: None,
    };
    let start = Instant::now();
    let look = |what: &str, done: &dyn Fn(usize) -> bool| {
        let deadline = Instant::now() + PATIENCE;
        loop {
            runtime.want(&view, start.elapsed());
            if let PluginPicture::Frame(VideoFrame::Cpu {
                data,
                width,
                height,
                ..
            }) = runtime.shown(&view).1
            {
                if (width, height) == (640, 180) && done(shown(&data)) {
                    return shown(&data);
                }
            }
            assert!(Instant::now() < deadline, "{what} never came");
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    let quiet = look("a first picture", &|_| true);
    on.store(true, Ordering::Release);
    let loud = look("the sound", &|bright| bright > quiet * 10);
    on.store(false, Ordering::Release);
    look("its end", &|bright| bright == quiet);
    println!("{quiet} pixels at rest, {loud} with the sound");
    runtime.shut_down();
    let _ = std::fs::remove_dir_all(&root);
}

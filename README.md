# OR Spectrum

An [OpenRecord](https://openrecord.studio) plugin that shows sound in a scene.

![Five sources of the plugin on a dark background, from a made-up sound](listing/banner.png)

- Ten styles: bars, horizontal bars, both mirrored, line, filled line, waveform,
  circle of bars, circle line, level meter.
- The sound of your choice: the whole mix, a source, a bus or a track. Add the
  source several times to show several.
- Left and right mixed, split or mirrored.
- Eight presets, or your own three colors, bands, thickness, roundness and glow.
- The bass can make the picture pulse.
- A transparent background, eight sizes, 15, 30 or 60 pictures a second.

![The ten styles](listing/styles.png)

The user guide: [English](docs/guide.md), [français](docs/guide.fr.md).

## Install

Needs an OpenRecord version after 1.0.0-beta.1 (host API 0.1.4).

```sh
or plugin add https://github.com/BuuDevOff/openrecord-spectrum
```

The plugin is then in the Marketplace of OpenRecord. Install it, turn it on,
then in Production choose **Add source > Plugin** and pick it in the menu of the
source. The same menu holds the settings.

It asks for two permissions: to give a picture (`video-source`) and to be told
what a sound is made of (`audio-analysis`). It is told levels, bands and
points of the wave, which it draws and does not keep. The wave is close to the
sound itself, and OpenRecord says so when it asks you. It does not use the
network.

## How it works

OpenRecord listens and does the analysis. The plugin smooths what it is told and
draws it on the processor.

| File | What it does |
|---|---|
| [`src/session.rs`](src/session.rs) | the conversation with OpenRecord |
| [`src/settings.rs`](src/settings.rs) | what the user can set, and the presets |
| [`src/listen.rs`](src/listen.rs) | which sounds OpenRecord is asked to listen to |
| [`src/motion.rs`](src/motion.rs) | levels: floor, gain, rise, fall, and the pulse of the bass |
| [`src/shapes.rs`](src/shapes.rs) | where each shape goes, and its colors |
| [`src/raster.rs`](src/raster.rs) | antialiased bars, lines and surfaces |
| [`src/glow.rs`](src/glow.rs) | the light around them |
| [`src/picture.rs`](src/picture.rs) | the picture of a source, drawn only when it changes |

A color only depends on its place, so the colors are written once and a frame
only writes how much of each pixel shows, where something changed. When the
sound is silent and the shapes are at rest, the plugin answers that nothing
changed. Drawing asks for no memory once a source is made; reading the messages
of OpenRecord does.

## Measured

Windows 11, 2026-12-31, release build, with other builds running on the
computer. The program over its pipes for 10 seconds, bars in the first look,
all its bands moving at every picture:

| Picture | Processor, of one core | Memory of the program |
|---|---|---|
| 1280 x 360, 60 per second (the first choice) | 15.5 % | 3.5 MB |
| 1280 x 360, 30 per second | 7.8 % | 3.6 MB |
| 1920 x 1080, 60 per second | 37.9 % | 11.4 MB |
| 1920 x 1080, 30 per second | 22.2 % | 11.5 MB |

Drawing one picture, the median of 600, from the fastest style to the slowest
(`cargo run --release --example cost`):

| Picture | No glow | First look, with glow |
|---|---|---|
| 1280 x 360 | 0.07 to 0.92 ms | 0.79 to 2.97 ms |
| 1920 x 1080 | 0.32 to 4.61 ms | 2.43 to 10.15 ms |

What OpenRecord does with the picture is not in these figures.

## Build

```sh
cargo test
cargo run --example pictures                # draws the pictures of the listing
cargo run --release --example cost          # measures the drawing
```

The pictures and the tests use a made-up sound, in
[`tests/sound`](tests/sound/mod.rs).

[`host-test`](host-test/tests/in_openrecord.rs) packs the plugin and runs it in
OpenRecord's own plugin host. It builds that host, so it is apart:

```sh
cargo build --release
cd host-test && OR_SPECTRUM=../target/release/or-spectrum cargo test
```

## Limits

- OpenRecord takes 16 settings from a plugin. The size and the rate are one
  setting, and so are the rise and the fall. The gap between the bars is what
  the thickness leaves.
- The waveform mixes both sides: that is how OpenRecord gives it.
- The pulse looks at the lowest quarter of the bands. It follows what is loud
  and sudden there, not the tempo.
- A plugin listens to 8 different sounds or band counts at once. Past that, a
  source shares what another one hears of the same sound, or stays at rest.
- Tried on Windows only. Linux and macOS are built by the workflow and have not
  been tried.
- Not tried yet in the window of OpenRecord, nor with real music.


## Licence

The code and the pictures are under the [MIT licence](LICENSE).

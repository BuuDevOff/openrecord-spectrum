# OR Spectrum: user guide

[En français](guide.fr.md)

## Add it to a scene

1. Install the plugin and turn it on in the Marketplace of OpenRecord. It asks
   for two permissions: to give a picture, and to be told what a sound is made
   of. It is told levels, bands and points of the wave, which it draws and does
   not keep.
2. In Production, choose **Add source > Plugin**, then pick OR Spectrum.
3. The menu of the source holds the settings. Add the source several times to
   show several sounds or several styles: each one has its own settings.

The background is transparent: place it over anything.

## The settings

| Setting | What it does |
|---|---|
| Sound | The whole mix, or one source, bus or track |
| Style | Bars, horizontal bars, both mirrored, line, filled line, waveform, circle of bars, circle line, level meter |
| Look | A preset, or **My own** to choose what follows |
| First, second and third color | The gradient. Give the same color three times for a plain one. A color may be see-through |
| Bands | How many bars, for each side. Fewer are drawn when the picture has no room for them. For the meter, how many segments |
| Thickness | How much of its place a bar takes; the gap is the rest. For a line, how thick it is. A meter at 100 % has no segments |
| Roundness | Of the ends of the bars |
| Glow | The light around the shapes. At 0 there is none, and the picture costs less to draw |
| Left and right | **Mixed**: both in one. **Split**: the left on the left, the right on the right; the two rows of the meter; up and down for mirrored bars. **Mirrored**: the low sounds of both sides meet in the middle |
| Smoothing | How long the levels take to rise and to fall |
| Floor | Sounds quieter than this show nothing |
| Gain | Raises or lowers what is shown, not what is heard |
| Pulse with the bass | The shapes grow and the glow brightens when a drum or a bass hits. 0 turns it off |
| Picture | The size, and how many pictures a second |

The colors, the bands, the thickness, the roundness and the glow are shown only
while **Look** is **My own**: a preset sets them.

With **My own** the colors go from the low sounds to the high ones, and from
quiet to loud for the level meter. Some presets go from quiet to loud
everywhere.

## Good to know

- The bars stay low: raise **Gain**, or bring **Floor** closer to 0. They are
  always at the top: do the opposite.
- The waveform mixes both sides: **Left and right** changes nothing to it.
- Nothing is drawn while the sound is silent and the shapes are at rest.
- A source that is not shown stops listening after a few seconds.
- 1920 x 1080 at 60 per second moves much more data than 1280 x 360. Take the
  smallest size that looks good, or 30 per second.

//! Shows sound in a scene: bars, lines, waves, circles and a level meter.
//!
//! OpenRecord listens and measures ([`listen`] asks it to); this program
//! smooths what it is told ([`motion`]) and draws it ([`shapes`],
//! [`raster`], [`glow`]) with the settings of each source ([`settings`]).

pub mod glow;
pub mod listen;
pub mod motion;
pub mod picture;
pub mod raster;
pub mod session;
pub mod settings;
pub mod shapes;

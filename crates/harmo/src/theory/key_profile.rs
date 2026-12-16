//! Temperley's key profiles from the Kostka-Payne corpus (Temperley 2007, pp. 84–86, figure 6.4 and table 6.1):
//! for each scale degree, the share of segments in which it sounds.

use crate::theory::key::Mode;
use std::sync::LazyLock;

/// Proportion of segments containing each scale degree, by semitones above the tonic.
const MAJOR_PROFILE: [f32; 12] =
    [0.748, 0.060, 0.488, 0.082, 0.670, 0.460, 0.096, 0.715, 0.104, 0.366, 0.057, 0.400];
const MINOR_PROFILE: [f32; 12] =
    [0.712, 0.084, 0.474, 0.618, 0.049, 0.460, 0.105, 0.747, 0.404, 0.067, 0.133, 0.330];
/// The minor profile with the values of the raised leading tone and the subtonic exchanged,
/// so that the subtonic is the diatonic seventh degree, as in the natural minor scale.
const NATURAL_MINOR_PROFILE: [f32; 12] =
    [0.712, 0.084, 0.474, 0.618, 0.049, 0.460, 0.105, 0.747, 0.404, 0.067, 0.330, 0.133];

static CENTERED_LOGS: LazyLock<[[f32; 12]; 3]> = LazyLock::new(|| {
    [centered_logs(&MAJOR_PROFILE), centered_logs(&MINOR_PROFILE), centered_logs(&NATURAL_MINOR_PROFILE)]
});

fn centered_logs(profile: &[f32; 12]) -> [f32; 12] {
    let logs = profile.map(f32::ln);
    let mean = logs.iter().sum::<f32>() / 12.0;
    logs.map(|value| value - mean)
}

/// Returns the proportion of segments containing each scale degree in a mode, by semitones above the tonic.
#[track_caller]
pub fn profile_proportions(mode: Mode) -> &'static [f32; 12] {
    crate::engine::unscored::touched("key profile");
    if mode == Mode::Major { &MAJOR_PROFILE } else { &MINOR_PROFILE }
}

/// Returns the log key profile of a mode, centered on its mean, by semitones above the tonic.
#[track_caller]
pub fn profile_logs(mode: Mode) -> &'static [f32; 12] {
    crate::engine::unscored::touched("key profile");
    &CENTERED_LOGS[if mode == Mode::Major { 0 } else { 1 }]
}

/// Returns the log natural minor profile, centered on its mean, by semitones above the tonic.
#[track_caller]
pub fn natural_minor_logs() -> &'static [f32; 12] {
    crate::engine::unscored::touched("key profile");
    &CENTERED_LOGS[2]
}

//! The settings of the search and of what it offers, read and written by name.

/// A setting of a configuration `C`, such as the beam's width, that can be overridden at runtime by name,
/// beside the rule weights and parameters.
///
/// Every setting is read and written as a number, so that the command line, saved runs and sweeps
/// can treat all of them alike: a switch is 1 when on and 0 when off.
pub struct Setting<C> {
    /// The name under which runs record the setting and override files and sweeps set it, as `beam_margin`.
    /// The command line takes it with dashes, as `--beam-margin`.
    pub name: &'static str,
    pub get: fn(&C) -> f64,
    pub set: fn(&mut C, f64),
}

//! The About panel: the system's own (`orderFrontStandardAboutPanel`), with
//! macbar's version, the running generation and links in its credits.

/// Opens the panel, or brings it to the front, from any thread. `generation`
/// is [`crate::about::generation_text`]; `log` is the `--log` file, when given.
pub fn show(_generation: String, _log: Option<std::path::PathBuf>) {}

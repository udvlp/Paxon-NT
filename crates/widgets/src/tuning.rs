//! Switches for trying out other renderings.

/// Switches for trying out other renderings. Painting reads nothing from the environment:
/// debug builds read the variables once, release builds always draw as measured.
pub(crate) struct Tuning {
    /// Access keys are underlined; `PAXON_KEYBOARD_CUES=0` hides them.
    pub keyboard_cues: bool,
    /// `PAXON_HINT` (`mono`, `normal`, `light`, `lcd`): hinting other than the smoothing's.
    pub hint: Option<String>,
    /// `PAXON_NATURAL=1`: enlarged text advances by unrounded widths; otherwise rounded, as a
    /// program aware of the display scaling draws its text on Windows.
    pub natural: bool,
}

pub(crate) fn tuning() -> &'static Tuning {
    static TUNING: std::sync::OnceLock<Tuning> = std::sync::OnceLock::new();
    TUNING.get_or_init(|| {
        let var = |name: &str| {
            if cfg!(debug_assertions) { std::env::var(name).ok() } else { None }
        };
        Tuning {
            keyboard_cues: var("PAXON_KEYBOARD_CUES").is_none_or(|v| v != "0"),
            hint: var("PAXON_HINT"),
            natural: var("PAXON_NATURAL").is_some_and(|v| v == "1"),
        }
    })
}

/// Whether access keys are underlined. Paxon's reference system has "Underline access keys"
/// switched on (`SPI_GETKEYBOARDCUES`).
pub(crate) fn keyboard_cues() -> bool {
    tuning().keyboard_cues
}

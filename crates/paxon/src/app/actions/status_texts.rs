//! The texts of the status bar: progress, baud rate, the file of a transfer.

use super::*;

/// `%1.1f%%` of the progress label.
pub fn percent_text(p: f32) -> String {
    // halves round away from zero
    format!("{:.1}%", (f64::from(p) * 10.0).round() / 10.0)
}

/// Status bar field 2: the effective baud rate; empty when not known.
pub fn baud_text(baud: u32) -> String {
    if baud == 0 {
        return String::new();
    }
    let (r, unit) = if baud >= 1_000_000 {
        (baud as f64 / 1e6, "M")
    } else if baud >= 1000 {
        (baud as f64 / 1e3, "k")
    } else {
        (baud as f64, "")
    };
    if r >= 100.0 {
        format!("{r:3.0}{unit}bit/s")
    } else if r >= 10.0 {
        format!("{r:2.1}{unit}bit/s")
    } else {
        format!("{r:1.2}{unit}bit/s")
    }
}

/// Status bar field 1 during a transfer: "Warte..." while the file is prepared,
/// else the file with its size.
pub fn transfer_text(p: &TransferProgress) -> String {
    if p.preparing {
        return tr!(i18n::channel::WAITING).to_string();
    }
    let name =
        if p.file_name.is_empty() { tr!(i18n::channel::FILENAME_UNKNOWN) } else { &p.file_name };
    if p.total > 0 {
        format!("{name} ({}k)", (p.total as f64 / 1024.0).round() as u64)
    } else {
        name.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn baud_rate_as_delphi_shows_it() {
        assert_eq!(baud_text(0), "");
        assert_eq!(baud_text(300), "300bit/s");
        assert_eq!(baud_text(45), "45.0bit/s");
        assert_eq!(baud_text(9), "9.00bit/s");
        assert_eq!(baud_text(1200), "1.20kbit/s");
        assert_eq!(baud_text(19200), "19.2kbit/s");
        assert_eq!(baud_text(2_500_000), "2.50Mbit/s");
    }

    #[test]
    fn transfer_field() {
        let p = TransferProgress {
            file_name: "bild.jpg".into(),
            preparing: true,
            ..Default::default()
        };
        assert_eq!(transfer_text(&p), "Warte...");
        let p =
            TransferProgress { file_name: "bild.jpg".into(), total: 9000, ..Default::default() };
        assert_eq!(transfer_text(&p), "bild.jpg (9k)");
        let p = TransferProgress::default();
        assert_eq!(transfer_text(&p), "(unbekannt)");
        assert_eq!(percent_text(12.34), "12.3%");
    }
}

//! The texts of the status bar: progress and the file of a transfer (its effective baud rate
//! is in the link inspector).

use super::*;

/// `%1.1f%%` of the progress label.
pub fn percent_text(p: f32) -> String {
    // halves round away from zero
    format!("{:.1}%", (f64::from(p) * 10.0).round() / 10.0)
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

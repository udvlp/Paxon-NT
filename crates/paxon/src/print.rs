//! Printing the text of a console: Courier New 9 in the colours of the
//! console, margins of 20 mm left, 10 mm right and 15 mm at the top and bottom, as many lines
//! per page as fit. Windows prints with GDI on the default printer; elsewhere the pages go as
//! PostScript to `lp`.

use std::io;

/// One line: runs of a console colour index and their text.
pub type Line = Vec<(u8, String)>;

/// The margins in tenths of a millimetre.
const BORDER_LEFT: i32 = 200;
const BORDER_TOP: i32 = 150;
const BORDER_BOTTOM: i32 = 150;

/// The printed colour of a console colour as a GDI COLORREF (`0xBBGGRR`):
/// status black, received dark blue, sent dark red, PGP petrol, everything else grey.
pub fn print_color(index: u8) -> u32 {
    match index {
        15 => 0x000000,
        10 => 0x7F0000,
        1 => 0x00009F,
        8 => 0x7F6C00,
        _ => 0x606060,
    }
}

/// The lines of each page: `lines_per_page` at most (at least one), the last page with the
/// rest.
pub fn pages(lines: &[Line], lines_per_page: usize) -> Vec<&[Line]> {
    lines.chunks(lines_per_page.max(1)).collect()
}

/// Prints `lines` on the default printer; `title` names the print job.
pub fn print_lines(title: &str, lines: &[Line]) -> io::Result<()> {
    if lines.is_empty() {
        return Ok(());
    }
    #[cfg(windows)]
    {
        gdi::print(title, lines)
    }
    #[cfg(not(windows))]
    {
        // the pages go to `lp` through its standard input: no file with a name others can
        // guess (and put a link in its place) in the folder for temporary files
        let mut lp = std::process::Command::new("lp");
        lp.arg("-t").arg(title);
        pipe_to(lp, postscript(title, lines).as_bytes())
    }
}

/// Runs `command` with `data` as its standard input and waits for its end; an error when it
/// cannot be started, does not take the data or ends with a failure.
#[cfg(not(windows))]
fn pipe_to(mut command: std::process::Command, data: &[u8]) -> io::Result<()> {
    use std::io::Write;
    use std::process::Stdio;
    let name = command.get_program().to_string_lossy().into_owned();
    let mut child = command.stdin(Stdio::piped()).stdout(Stdio::null()).spawn()?;
    // written and closed before the wait, so that the program sees the end of the data
    let written = match child.stdin.take() {
        Some(mut stdin) => stdin.write_all(data),
        None => Ok(()),
    };
    let status = child.wait()?;
    if !status.success() {
        return Err(io::Error::other(format!("{name}: {status}")));
    }
    written
}

/// A4 in points.
const PAGE_WIDTH: f64 = 595.28;
const PAGE_HEIGHT: f64 = 841.89;
/// Courier at 9 points: the height of a line (of Courier New, ascent and
/// descent 2320/2048 of the size) and the ascent (1705/2048).
const FONT_SIZE: f64 = 9.0;
const LINE_HEIGHT: f64 = FONT_SIZE * 2320.0 / 2048.0;
const ASCENT: f64 = FONT_SIZE * 1705.0 / 2048.0;

fn tenth_mm_to_pt(t: i32) -> f64 {
    f64::from(t) / 254.0 * 72.0
}

/// The pages as PostScript (A4, Courier in ISO Latin-1, characters beyond it as `?`).
pub fn postscript(title: &str, lines: &[Line]) -> String {
    let usable = PAGE_HEIGHT - tenth_mm_to_pt(BORDER_TOP) - tenth_mm_to_pt(BORDER_BOTTOM);
    let per_page = ((usable / LINE_HEIGHT) as usize).max(1);
    let pages = pages(lines, per_page);
    let mut ps = format!(
        "%!PS-Adobe-3.0\n%%Title: {}\n%%Creator: Paxon\n%%Pages: {}\n%%DocumentMedia: A4 {PAGE_WIDTH} {PAGE_HEIGHT} 0 () ()\n%%EndComments\n%%BeginProlog\n/Courier findfont dup length dict begin {{1 index /FID ne {{def}} {{pop pop}} ifelse}} forall /Encoding ISOLatin1Encoding def currentdict end /Courier-L1 exch definefont pop\n%%EndProlog\n",
        ps_comment(title),
        pages.len()
    );
    let left = tenth_mm_to_pt(BORDER_LEFT);
    let top = PAGE_HEIGHT - tenth_mm_to_pt(BORDER_TOP);
    for (n, page) in pages.iter().enumerate() {
        ps.push_str(&format!("%%Page: {0} {0}\n/Courier-L1 {FONT_SIZE} selectfont\n", n + 1));
        for (i, line) in page.iter().enumerate() {
            if line.iter().all(|(_, t)| t.is_empty()) {
                continue;
            }
            let y = top - LINE_HEIGHT * i as f64 - ASCENT;
            ps.push_str(&format!("{left:.2} {y:.2} moveto\n"));
            for (color, text) in line {
                let c = print_color(*color);
                let (r, g, b) = (c & 0xFF, (c >> 8) & 0xFF, (c >> 16) & 0xFF);
                ps.push_str(&format!(
                    "{:.3} {:.3} {:.3} setrgbcolor ({}) show\n",
                    f64::from(r) / 255.0,
                    f64::from(g) / 255.0,
                    f64::from(b) / 255.0,
                    ps_string(text)
                ));
            }
        }
        ps.push_str("showpage\n");
    }
    ps.push_str("%%EOF\n");
    ps
}

/// Text in a PostScript string: `\`, `(` and `)` escaped, Latin-1 beyond ASCII as octal.
fn ps_string(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '\\' | '(' | ')' => {
                out.push('\\');
                out.push(c);
            }
            ' '..='~' => out.push(c),
            '\u{a0}'..='\u{ff}' => out.push_str(&format!("\\{:03o}", c as u32)),
            _ => out.push('?'),
        }
    }
    out
}

fn ps_comment(s: &str) -> String {
    s.chars().filter(|c| (' '..='~').contains(c)).collect()
}

#[cfg(windows)]
mod gdi {
    use super::{BORDER_BOTTOM, BORDER_LEFT, BORDER_TOP, Line, pages, print_color};
    use std::ffi::c_void;
    use std::io;

    #[repr(C)]
    struct DocInfoW {
        cb_size: i32,
        doc_name: *const u16,
        output: *const u16,
        datatype: *const u16,
        fw_type: u32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct Size {
        cx: i32,
        cy: i32,
    }

    type Hdc = *mut c_void;

    #[link(name = "winspool")]
    unsafe extern "system" {
        fn GetDefaultPrinterW(buffer: *mut u16, size: *mut u32) -> i32;
    }

    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn CreateDCW(
            driver: *const u16,
            device: *const u16,
            port: *const u16,
            mode: *const c_void,
        ) -> Hdc;
        fn DeleteDC(dc: Hdc) -> i32;
        fn GetDeviceCaps(dc: Hdc, index: i32) -> i32;
        fn StartDocW(dc: Hdc, info: *const DocInfoW) -> i32;
        fn StartPage(dc: Hdc) -> i32;
        fn EndPage(dc: Hdc) -> i32;
        fn EndDoc(dc: Hdc) -> i32;
        fn AbortDoc(dc: Hdc) -> i32;
        #[allow(clippy::too_many_arguments)]
        fn CreateFontW(
            height: i32,
            width: i32,
            escapement: i32,
            orientation: i32,
            weight: i32,
            italic: u32,
            underline: u32,
            strike_out: u32,
            charset: u32,
            out_precision: u32,
            clip_precision: u32,
            quality: u32,
            pitch_and_family: u32,
            face: *const u16,
        ) -> *mut c_void;
        fn SelectObject(dc: Hdc, object: *mut c_void) -> *mut c_void;
        fn DeleteObject(object: *mut c_void) -> i32;
        fn SetBkMode(dc: Hdc, mode: i32) -> i32;
        fn SetTextColor(dc: Hdc, color: u32) -> u32;
        fn SetTextAlign(dc: Hdc, align: u32) -> u32;
        fn MoveToEx(dc: Hdc, x: i32, y: i32, old: *mut c_void) -> i32;
        fn TextOutW(dc: Hdc, x: i32, y: i32, text: *const u16, len: i32) -> i32;
        fn GetTextExtentPoint32W(dc: Hdc, text: *const u16, len: i32, size: *mut Size) -> i32;
    }

    const VERTRES: i32 = 10;
    const LOGPIXELSX: i32 = 88;
    const LOGPIXELSY: i32 = 90;
    const TRANSPARENT: i32 = 1;
    const TA_UPDATECP: u32 = 1;
    const FW_NORMAL: i32 = 400;
    const DEFAULT_CHARSET: u32 = 1;
    const FIXED_PITCH_MODERN: u32 = 0x01 | 0x30;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// The device context of the default printer (`Printers.Printer`).
    fn default_printer() -> io::Result<Hdc> {
        let mut size = 0u32;
        // SAFETY: a null buffer asks for the size only
        unsafe { GetDefaultPrinterW(std::ptr::null_mut(), &mut size) };
        if size == 0 {
            return Err(io::Error::other(i18n::tr!(i18n::main::NO_DEFAULT_PRINTER)));
        }
        let mut name = vec![0u16; size as usize];
        // SAFETY: the buffer holds `size` characters
        if unsafe { GetDefaultPrinterW(name.as_mut_ptr(), &mut size) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let driver = wide("WINSPOOL");
        // SAFETY: both strings end with a null; no device mode
        let dc = unsafe {
            CreateDCW(driver.as_ptr(), name.as_ptr(), std::ptr::null(), std::ptr::null())
        };
        if dc.is_null() { Err(io::Error::last_os_error()) } else { Ok(dc) }
    }

    pub fn print(title: &str, lines: &[Line]) -> io::Result<()> {
        let dc = default_printer()?;
        let result = print_on(dc, title, lines);
        // SAFETY: the device context was made by CreateDCW
        unsafe { DeleteDC(dc) };
        result
    }

    fn print_on(dc: Hdc, title: &str, lines: &[Line]) -> io::Result<()> {
        // SAFETY: dc is a valid printer device context for all calls below; strings are
        // UTF-16 with their length given or null-terminated
        unsafe {
            let height = GetDeviceCaps(dc, VERTRES);
            let dpi_x = GetDeviceCaps(dc, LOGPIXELSX);
            let dpi_y = GetDeviceCaps(dc, LOGPIXELSY);
            let px_x = |t: i32| (f64::from(t) / 254.0 * f64::from(dpi_x)).round() as i32;
            let px_y = |t: i32| (f64::from(t) / 254.0 * f64::from(dpi_y)).round() as i32;
            let name = wide(title);
            let info = DocInfoW {
                cb_size: std::mem::size_of::<DocInfoW>() as i32,
                doc_name: name.as_ptr(),
                output: std::ptr::null(),
                datatype: std::ptr::null(),
                fw_type: 0,
            };
            if StartDocW(dc, &info) <= 0 {
                return Err(io::Error::last_os_error());
            }
            // Courier New, 9 points
            let face = wide("Courier New");
            let font = CreateFontW(
                -((9 * dpi_y + 36) / 72),
                0,
                0,
                0,
                FW_NORMAL,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                0,
                0,
                0,
                FIXED_PITCH_MODERN,
                face.as_ptr(),
            );
            let mut failed = None;
            let old = SelectObject(dc, font);
            SetBkMode(dc, TRANSPARENT);
            SetTextAlign(dc, TA_UPDATECP);
            let mg = wide("Mg");
            let mut size = Size::default();
            GetTextExtentPoint32W(dc, mg.as_ptr(), 2, &mut size);
            let line_height = size.cy.max(1);
            let per_page =
                ((height - px_y(BORDER_TOP) - px_y(BORDER_BOTTOM)) / line_height).max(1) as usize;
            for page in pages(lines, per_page) {
                if StartPage(dc) <= 0 {
                    failed = Some(io::Error::last_os_error());
                    break;
                }
                // a new page has the defaults again
                SelectObject(dc, font);
                SetBkMode(dc, TRANSPARENT);
                SetTextAlign(dc, TA_UPDATECP);
                for (i, line) in page.iter().enumerate() {
                    let y = px_y(BORDER_TOP) + line_height * i as i32;
                    MoveToEx(dc, px_x(BORDER_LEFT), y, std::ptr::null_mut());
                    for (color, text) in line {
                        SetTextColor(dc, print_color(*color));
                        let t: Vec<u16> = text.encode_utf16().collect();
                        TextOutW(dc, 0, 0, t.as_ptr(), t.len() as i32);
                    }
                }
                if EndPage(dc) <= 0 {
                    failed = Some(io::Error::last_os_error());
                    break;
                }
            }
            SelectObject(dc, old);
            DeleteObject(font);
            match failed {
                // the print job is not left open (Printer.Abort)
                Some(e) => {
                    AbortDoc(dc);
                    Err(e)
                }
                None if EndDoc(dc) <= 0 => Err(io::Error::last_os_error()),
                None => Ok(()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(runs: &[(u8, &str)]) -> Line {
        runs.iter().map(|&(c, t)| (c, t.to_string())).collect()
    }

    #[test]
    fn colours_of_the_console() {
        assert_eq!(print_color(15), 0x000000);
        assert_eq!(print_color(10), 0x7F0000);
        assert_eq!(print_color(1), 0x00009F);
        assert_eq!(print_color(8), 0x7F6C00);
        assert_eq!(print_color(3), 0x606060);
    }

    #[test]
    fn lines_split_into_pages() {
        let lines: Vec<Line> = (0..5).map(|i| line(&[(15, &i.to_string())])).collect();
        let p = pages(&lines, 2);
        assert_eq!(p.iter().map(|p| p.len()).collect::<Vec<_>>(), [2, 2, 1]);
        assert_eq!(pages(&lines, 0).len(), 5);
    }

    #[test]
    fn postscript_in_courier_with_colours() {
        let lines = vec![
            line(&[(15, "*** Connected to DB0TST"), (10, " (Grüße)")]),
            line(&[]),
            line(&[(1, "a\\b")]),
        ];
        let ps = postscript("Paxon", &lines);
        assert!(ps.starts_with("%!PS-Adobe-3.0\n"));
        assert!(ps.contains("%%Pages: 1\n"));
        assert!(ps.contains("/Courier-L1 9 selectfont"));
        assert!(ps.contains("0.000 0.000 0.000 setrgbcolor (*** Connected to DB0TST) show"));
        // received dark blue, umlauts in Latin-1, brackets escaped
        assert!(ps.contains("0.000 0.000 0.498 setrgbcolor ( \\(Gr\\374\\337e\\)) show"));
        // sent dark red
        assert!(ps.contains("0.624 0.000 0.000 setrgbcolor (a\\\\b) show"));
        // 20 mm from the left, the first line below 15 mm
        assert!(ps.contains("56.69 791.88 moveto"), "{ps}");
        // the empty line keeps its place
        assert!(ps.contains("56.69 771.49 moveto"), "{ps}");
        assert!(ps.trim_end().ends_with("%%EOF"));
        // many lines: several pages
        let many: Vec<Line> = (0..200).map(|_| line(&[(15, "x")])).collect();
        assert!(postscript("Paxon", &many).contains("%%Pages: 3\n"));
    }

    /// The pages reach the print command through its standard input, with no file in between.
    #[cfg(not(windows))]
    #[test]
    fn data_goes_to_the_standard_input_of_the_command() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("got.ps");
        let mut cat = std::process::Command::new("sh");
        cat.arg("-c").arg("cat > \"$0\"").arg(&out);
        pipe_to(cat, b"%!PS-Adobe-3.0\n").unwrap();
        assert_eq!(std::fs::read(&out).unwrap(), b"%!PS-Adobe-3.0\n");
        // a command that fails, and one that does not exist
        let mut fails = std::process::Command::new("sh");
        fails.arg("-c").arg("cat > /dev/null; exit 3");
        assert!(pipe_to(fails, b"x").is_err());
        let missing = std::process::Command::new("paxon-no-such-print-command");
        assert!(pipe_to(missing, b"x").is_err());
    }
}

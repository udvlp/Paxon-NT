//! The forms in a language, laid out: as the program opens them, and as the reference images
//! of the Delphi version show them (the developer tool `paxon-dev`).

use crate::forms::main::id as main_win;
use crate::forms::settings::id as settings;
use crate::forms::settings::{PAGES as SETTINGS_PAGES, embed_page};
use i18n::Language;
use widgets::{Control, Fonts};

/// The forms in a language: by default the program's ([`i18n::language`], which the user can
/// change while the program runs), or a fixed one ([`Forms::new`]).
#[derive(Clone, Copy, Debug, Default)]
pub struct Forms {
    fixed: Option<Language>,
}

impl Forms {
    /// The forms in `lang`, whatever language the program has.
    pub const fn new(lang: Language) -> Forms {
        Forms { fixed: Some(lang) }
    }

    /// The language the forms are built in.
    pub fn lang(&self) -> Language {
        self.fixed.unwrap_or_else(i18n::language)
    }

    /// The names of all forms.
    pub fn names(&self) -> impl Iterator<Item = &'static str> {
        crate::forms::ALL.iter().map(|(n, _)| *n)
    }

    /// The form `name` (a module of `crate::forms`), laid out.
    pub fn load(&self, name: &str, fonts: &Fonts) -> Result<Control, Box<dyn std::error::Error>> {
        let build = crate::forms::by_name(name).ok_or_else(|| format!("no form {name}"))?;
        Ok(build(self.lang(), fonts))
    }

    /// A form as it appears when opened: the settings dialog with page `page` filled in, the
    /// main window with sample content; another form with tabs shows its page `page` (0: as
    /// designed).
    pub fn form(
        &self,
        name: &str,
        page: Option<usize>,
        fonts: &Fonts,
    ) -> Result<Control, Box<dyn std::error::Error>> {
        // the main window as the reference shows it: as designed, before the gutter colours
        // and the stored panel heights of the start (see run_program)
        let mut form = self.load(name, fonts)?;
        if name.eq_ignore_ascii_case(main_win::FORM) {
            fill_main_window(&mut form, fonts);
        }
        if let (true, Some(page)) = (name.eq_ignore_ascii_case(settings::FORM), page) {
            let page = page.min(SETTINGS_PAGES.len() - 1);
            let sub = self.load(SETTINGS_PAGES[page].0, fonts)?;
            embed_page(&mut form, page, sub, fonts);
        }
        if name.eq_ignore_ascii_case(settings::FORM) {
            crate::settings_form::fit_tabs(&mut form, fonts);
        } else if let Some(page) = page.filter(|&p| p > 0) {
            show_page(&mut form, page);
        }
        Ok(form)
    }

    /// A form as the running program opens it: the settings dialog of
    /// [`crate::settings_form::compose`], page `page` active.
    pub fn live_form(
        &self,
        name: &str,
        page: Option<usize>,
        fonts: &Fonts,
    ) -> Result<Control, Box<dyn std::error::Error>> {
        if !name.eq_ignore_ascii_case(settings::FORM) {
            return self.form(name, page, fonts);
        }
        let mut form = crate::settings_form::compose(self.lang(), fonts);
        let (_, tab) = SETTINGS_PAGES[page.unwrap_or(0).min(SETTINGS_PAGES.len() - 1)];
        if let Some(pc) = form.find_mut(settings::PAGES) {
            pc.set_active_page(tab);
        }
        Ok(form)
    }
}

/// The `Action` of a menu or toolbar item, else the item's own name.
pub fn action_of(c: &Control, item: &str) -> String {
    c.find_item(item).and_then(|i| i.action.clone()).unwrap_or_else(|| item.to_string())
}

/// Sample lines of the consoles, as the reference screenshots show them
/// (`FillConsole` in `Tools/FormShot/FormShot.dpr` of the Delphi version).
const CONSOLE_LINES: [&str; 6] = [
    "Paxon 3.7 - Packet-Radio-Terminal",
    "*** Connected to DB0XYZ",
    "Willkommen auf DB0XYZ, Digipeater in JN49",
    "Befehle: C, D, H, I, L, M, Q, S, U",
    "DB0XYZ> ",
    "Umlaute: äöüÄÖÜß",
];

/// The main window as Paxon fills it at start: consoles for the
/// monitor and channel 1, the channel buttons.
fn fill_main_window(form: &mut Control, fonts: &Fonts) {
    use widgets::widget::{self, Kind};
    let white = widgets::Rgb::new(255, 255, 255);
    let paxon_font = |c: &mut Control| {
        c.align = widgets::form::Align::Fill;
        c.color = white;
        c.font.name = "Paxon".into();
        c.font.height = -12;
    };
    for (no, panel) in [(0, main_win::MONITOR), (1, main_win::OUTPUT)] {
        let Some(parent) = form.find_mut(panel) else { continue };
        let kind = Kind::Console(widget::Console { cols: 80, rows: 100 });
        let mut console =
            parent.new_child(&main_win::console(no), kind, widgets::Rect::new(0, 0, 10, 10));
        paxon_font(&mut console);
        let mut buf = widgets::console::Buffer::new(80, 100);
        for (i, line) in CONSOLE_LINES.iter().enumerate() {
            buf.text_color = (i % 16) as u8;
            buf.write(&format!("{line}\r\n"));
        }
        console.console = Some(buf);
        parent.children.push(console);
    }
    // The input line (white, no border); for now an empty white area.
    if let Some(parent) = form.find_mut(main_win::INPUT) {
        let mut edit = parent.new_child(
            &main_win::input_line(1),
            Kind::InputLine(Box::default()),
            widgets::Rect::new(0, 0, 10, 10),
        );
        paxon_font(&mut edit);
        edit.font.color = widgets::Rgb::new(0, 0, 0);
        edit.tab_order = Some(0);
        let color = edit.color;
        if let Some(il) = edit.input_line_mut() {
            il.background = color;
        }
        parent.children.push(edit);
    }
    if let Some(bar) = form.bar_mut(main_win::CHANNEL_BAR) {
        for no in 0..=4 {
            let caption = if no == 0 { "Monitor".to_string() } else { no.to_string() };
            bar.items.push(widget::MenuItem {
                name: main_win::channel_button(no),
                caption,
                ..widget::MenuItem::default()
            });
        }
    }
    form.layout(fonts);
}

/// Shows page `page` of the first page control of `c` (paxon-dev `--page` for the dialogs with
/// tabs); true if there is one.
fn show_page(c: &mut Control, page: usize) -> bool {
    if matches!(c.kind, widgets::widget::Kind::Tabs(_)) {
        if let Some(name) = c.children.get(page).map(|p| p.name.clone()) {
            c.set_active_page(&name);
        }
        return true;
    }
    c.children.iter_mut().any(|k| show_page(k, page))
}

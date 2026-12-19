//! The templates of the text before and after the files: their dialog, their menu and
//! their short texts.

use super::*;

/// The templates dialog of a send wizard.
struct TemplatesDialog {
    /// The templates of the text after (else before).
    after: bool,
    items: Vec<String>,
    selected: Option<usize>,
}

impl Dialog for TemplatesDialog {
    fn event(&mut self, _: &mut App, _: &Forms, cx: &mut Context, event: &Event) -> Flow {
        let t = self;
        let fonts = cx.fonts();
        let root = cx.root();
        match event {
            Event::Change(n) if n == templates::TEMPLATES => {
                let sel =
                    root.find(templates::TEMPLATES).and_then(|lv| lists::selected_row(&lv.list));
                t.selected = sel;
                let text = sel.and_then(|i| t.items.get(i)).cloned().unwrap_or_default();
                ui::set_text(root, templates::TEXT, &text);
                ui::set_enabled(root, templates::TEXT, sel.is_some());
            }
            Event::Change(n) if n == templates::TEXT => {
                if let Some(i) = t.selected
                    && let Some(item) = t.items.get_mut(i)
                {
                    // lines end in CR LF, as the templates are stored
                    *item = ui::text(root, templates::TEXT).replace('\n', "\r\n");
                    let short = short_text(item, template_width(root), fonts);
                    if let Some(row) =
                        root.find_mut(templates::TEMPLATES).and_then(|lv| lv.list.rows.get_mut(i))
                    {
                        row.cells = vec![short];
                    }
                }
            }
            Event::Click(n) if n == templates::ADD && t.items.len() < 100 => {
                t.items.push(String::new());
                let i = t.items.len() - 1;
                t.selected = Some(i);
                if let Some(lv) = root.find_mut(templates::TEMPLATES) {
                    lv.list.rows.push(Row::new([""]));
                    lists::select_row(&mut lv.list, Some(i));
                }
                ui::set_text(root, templates::TEXT, "");
                ui::set_enabled(root, templates::TEXT, true);
                let id = cx.form();
                cx.set_focus(id, templates::TEXT);
            }
            Event::Click(n) if n == templates::REMOVE => {
                // the entry that moves up into its place is selected (the last one if the last
                // was removed)
                if let Some(i) = t.selected.filter(|&i| i < t.items.len()) {
                    t.items.remove(i);
                    let next = (!t.items.is_empty()).then(|| i.min(t.items.len() - 1));
                    t.selected = next;
                    if let Some(lv) = root.find_mut(templates::TEMPLATES) {
                        lv.list.rows.remove(i);
                        lists::select_row(&mut lv.list, next);
                    }
                    let text = next.map_or("", |n| t.items[n].as_str());
                    ui::set_text(root, templates::TEXT, text);
                    ui::set_enabled(root, templates::TEXT, next.is_some());
                }
                // the list gets the focus
                focus(cx, templates::TEMPLATES);
            }
            _ => {}
        }
        Flow::Continue
    }

    /// OK: the templates are stored.
    fn closed(
        self: Box<Self>,
        app: &mut App,
        _: &Forms,
        _: &mut Context,
        result: DialogResult,
        _: &mut Control,
    ) {
        if result != DialogResult::Ok {
            return;
        }
        let list = if self.after {
            &mut app.config.templates.send_text_after
        } else {
            &mut app.config.templates.send_text_before
        };
        // empty templates are not kept
        list.items = self.items.into_iter().filter(|s| !s.is_empty()).collect();
        list.version = config::TEMPLATES_VERSION.to_string();
    }
}

/// A template as a menu item: its short text (`short_text`) at most 320 pixels wide in the
/// menu font; "&" shows as itself.
fn menu_caption(t: &str, fonts: &widgets::Fonts) -> String {
    short_text_in(t, 320, &widgets::menu::menu_face(fonts)).replace('&', "&&")
}

/// The width a template's short text may take: the list's column less 8.
fn template_width(root: &Control) -> i32 {
    root.find(templates::TEMPLATES).map_or(100, |lv| lv.rect.w - 4 - 2 - 8)
}

/// The built-in templates of the text before or after a file, in the current language.
/// The settings get them when the templates are first used
/// (`config::TemplateList::merge_defaults`).
fn built_in_templates(after: bool) -> Vec<String> {
    use i18n::send_file as S;
    let ids: &[i18n::Id] = if after {
        &[
            S::STANDARD_TEXT_AFTER_TEMPLATE0,
            S::STANDARD_TEXT_AFTER_TEMPLATE1,
            S::STANDARD_TEXT_AFTER_TEMPLATE2,
            S::STANDARD_TEXT_AFTER_TEMPLATE3,
        ]
    } else {
        &[S::STANDARD_TEXT_BEFORE_TEMPLATE0, S::STANDARD_TEXT_BEFORE_TEMPLATE1]
    };
    ids.iter().map(|&id| i18n::tr!(id).to_string()).collect()
}

/// The short text of a template: letters and digits as they are, a single space for
/// line breaks and spaces, at most three other characters in a row; too wide, cut in the
/// middle with "...".
fn short_text(s: &str, width: i32, fonts: &widgets::Fonts) -> String {
    short_text_in(s, width, &fonts.dialog(false))
}

/// `short_text` in the font `face` (`TSendFileTemplates.GetShortString`).
fn short_text_in(s: &str, width: i32, face: &Face) -> String {
    let mut out: Vec<char> = Vec::new();
    let (mut others, mut space) = (0, false);
    for c in s.chars() {
        if c.is_alphanumeric() {
            out.push(c);
            others = 0;
            space = false;
            continue;
        }
        let c = if c == '\r' || c == '\n' {
            others = 0;
            ' '
        } else {
            c
        };
        if !space && c == ' ' {
            if !out.is_empty() {
                space = true;
                out.push(' ');
            }
        } else if c > ' ' && others < 3 {
            out.push(c);
            others += 1;
            space = false;
        }
    }
    // Too wide: characters go from the middle, one at a time, until the rest fits beside the
    // dots. The character before the middle goes each time, so those gone are one range
    // `gone` of `out`, growing by one at its start or its end; nothing is moved until the end.
    let width_of = |gone: &std::ops::Range<usize>| {
        let rest: String = out[..gone.start].iter().chain(&out[gone.end..]).collect();
        face.text_width(&rest)
    };
    let mut dots = 0;
    let mut gone = 0..0;
    loop {
        let len = out.len() - gone.len();
        if len == 0 {
            break;
        }
        let limit = width - dots;
        // Far more characters than pixels cannot fit (of four characters in a row at most
        // three are not letters or digits, and those have a width): not measured, so that a
        // long text costs one pass and not a measurement of the whole text per character.
        let far_too_long = limit < 0 || len > 2 * limit as usize + 8;
        if !far_too_long && width_of(&gone) <= limit {
            break;
        }
        let at = (len / 2).saturating_sub(1);
        if gone.is_empty() {
            gone = at..at + 1;
            dots = face.text_width("...");
        } else if at < gone.start {
            gone.start -= 1;
        } else {
            gone.end += 1;
        }
    }
    if gone.is_empty() {
        return out.into_iter().collect();
    }
    let len = out.len() - gone.len();
    let rest: Vec<char> = out[..gone.start].iter().chain(&out[gone.end..]).copied().collect();
    let at = (len / 2).saturating_sub(1);
    rest[..at].iter().chain(&['.'; 3]).chain(&rest[at..]).collect()
}

/// `short_text_in` as it was written first: the middle character removed and the whole text
/// measured again for each character too many. The reference of the tests.
#[cfg(test)]
fn short_text_slow(s: &str, width: i32, face: &Face) -> String {
    let mut out: Vec<char> = Vec::new();
    let (mut others, mut space) = (0, false);
    for c in s.chars() {
        if c.is_alphanumeric() {
            out.push(c);
            others = 0;
            space = false;
            continue;
        }
        let c = if c == '\r' || c == '\n' {
            others = 0;
            ' '
        } else {
            c
        };
        if !space && c == ' ' {
            if !out.is_empty() {
                space = true;
                out.push(' ');
            }
        } else if c > ' ' && others < 3 {
            out.push(c);
            others += 1;
            space = false;
        }
    }
    let width_of = |v: &[char]| face.text_width(&v.iter().collect::<String>());
    let mut dots = 0;
    let mut cut = false;
    while !out.is_empty() && width_of(&out) > width - dots {
        out.remove((out.len() / 2).saturating_sub(1));
        if !cut {
            cut = true;
            dots = face.text_width("...");
        }
    }
    if cut {
        let at = out.len() / 2;
        out.splice(at.saturating_sub(1)..at.saturating_sub(1), "...".chars());
    }
    out.into_iter().collect()
}

impl App {
    /// The templates of the text before or after. Templates stored by an older version get the
    /// built-in ones they lack appended (and are stored so); new settings have none, so the
    /// built-in ones come in the language the program has now.
    pub(super) fn templates(&mut self, after: bool) -> Vec<String> {
        let t = if after {
            &mut self.config.templates.send_text_after
        } else {
            &mut self.config.templates.send_text_before
        };
        t.merge_defaults(&built_in_templates(after));
        t.items.clone()
    }

    /// The templates below their button, and "Vorlagen bearbeiten...".
    pub(super) fn templates_popup(&mut self, cx: &mut Context, after: bool) {
        let prefix = if after { send::TEMPLATE_AFTER_PREFIX } else { send::TEMPLATE_BEFORE_PREFIX };
        let item = |name: String, caption: String| widget::MenuItem {
            name,
            caption,
            ..widget::MenuItem::default()
        };
        let fonts = cx.fonts();
        let mut items: Vec<widget::MenuItem> = self
            .templates(after)
            .iter()
            .enumerate()
            .map(|(i, t)| item(format!("{prefix}{i}"), menu_caption(t, fonts)))
            .collect();
        items.push(widget::MenuItem {
            name: format!("{prefix}{}", send::TEMPLATE_SEPARATOR),
            separator: true,
            ..widget::MenuItem::default()
        });
        let edit = format!("{prefix}{}", send::TEMPLATE_EDIT);
        // with its image of the main window's list
        items.push(widget::MenuItem {
            image_index: Some(EDIT_TEMPLATES_IMAGE),
            ..item(edit, tr!(S::EDIT_TEMPLATES).to_string())
        });
        let menu = widget::PopupMenu {
            name: send::TEMPLATES_POPUP.into(),
            images: Some(main_win::TOOLBAR_IMAGES.into()),
            items,
        };
        let button = if after { send::TEMPLATES_AFTER } else { send::TEMPLATES_BEFORE };
        let Some(r) = abs_rect(cx.root(), button) else { return };
        cx.popup_menu(menu, r.x, r.bottom());
    }

    pub(super) fn open_templates(&mut self, forms: &Forms, cx: &mut Context, after: bool) {
        let Ok(mut f) = forms.load(templates::FORM, cx.fonts()) else { return };
        // the help on the placeholders, the first template selected
        let help = crate::resources::send_file_variables(forms.lang());
        if let Some(Kind::Edit(e)) = f.find_mut(templates::HELP).map(|c| &mut c.kind) {
            e.rich_text = Some(String::from_utf8_lossy(help).into_owned());
        }
        let items = self.templates(after);
        let width = template_width(&f);
        if let Some(lv) = f.find_mut(templates::TEMPLATES) {
            lv.list.rows =
                items.iter().map(|t| Row::new([short_text(t, width, cx.fonts())])).collect();
            lists::select_row(&mut lv.list, (!items.is_empty()).then_some(0));
        }
        let selected = (!items.is_empty()).then_some(0);
        ui::set_text(&mut f, templates::TEXT, selected.map_or("", |i| items[i].as_str()));
        ui::set_enabled(&mut f, templates::TEXT, selected.is_some());
        self.dialogs.show_modal(cx, f, TemplatesDialog { after, items, selected });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_menu_captions() {
        let fonts = crate::resources::fonts();
        assert_eq!(menu_caption("***end\r\n", &fonts), "***end ");
        assert_eq!(menu_caption("a & b\r\nzweite", &fonts), "a && b zweite");
        assert_eq!(menu_caption("it's", &fonts), "it's");
        // at most 320 pixels: cut in the middle
        let long = menu_caption(&"wort ".repeat(60), &fonts);
        assert!(long.contains("...") && long.starts_with("wort") && long.ends_with("wort "));
        let face = widgets::menu::menu_face(&fonts);
        assert!(face.text_width(&long) <= 320, "{long}");
    }

    /// The short text is the one of the slow way, character for character, also for texts
    /// far too long, without letters, or with no room at all.
    #[test]
    fn short_text_as_the_slow_way_gives_it() {
        let fonts = crate::resources::fonts();
        let face = fonts.dialog(false);
        let texts = [
            String::new(),
            "kurz".to_string(),
            "s rubrik@dl #10 %n (%p/%q)\r\n".to_string(),
            "wort ".repeat(60),
            "i".repeat(400),
            "W".repeat(400),
            "a.-;:!b ".repeat(90),
            "\u{e4}\u{f6}\u{fc} \u{20ac}\u{20ac}\u{20ac}\u{20ac} x".repeat(50),
            (0..700).map(|i| char::from(b'a' + (i % 26) as u8)).collect(),
        ];
        for t in &texts {
            for width in [-5, 0, 1, 7, 20, 33, 100, 101, 320, 446, 2000] {
                assert_eq!(
                    short_text_in(t, width, &face),
                    short_text_slow(t, width, &face),
                    "{width}: {t:?}"
                );
            }
        }
    }

    /// A text of a megabyte is shortened in one pass, not measured once per character.
    #[test]
    fn a_very_long_template_is_shortened_quickly() {
        let fonts = crate::resources::fonts();
        let face = fonts.dialog(false);
        let long = "Paxon 73 de DG1FAZ ".repeat(60_000);
        let started = std::time::Instant::now();
        let short = short_text_in(&long, 446, &face);
        assert!(started.elapsed() < std::time::Duration::from_secs(5), "{:?}", started.elapsed());
        assert!(short.starts_with("Paxon 73") && short.contains("...") && short.len() < 200);
        assert!(face.text_width(&short) <= 446);
    }
}

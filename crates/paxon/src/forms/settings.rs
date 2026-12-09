//! The settings dialog; its pages are separate forms.

use i18n::Language;
use i18n::form::settings as t;
use widgets::form::Anchors;
use widgets::widget::*;
use widgets::{Control, Fonts, Rect};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "settings";
    pub const PAGES: &str = "pages";
    pub const GENERAL_PAGE: &str = "general_page";
    pub const DEVICES_PAGE: &str = "devices_page";
    pub const FILES_PAGE: &str = "files_page";
    pub const DISPLAY_PAGE: &str = "display_page";
    pub const MONITOR_PAGE: &str = "monitor_page";
    pub const TEXTS_PAGE: &str = "texts_page";
    pub const REMOTE_PAGE: &str = "remote_page";
    pub const SOUNDS_PAGE: &str = "sounds_page";
    pub const EXTENDED_PAGE: &str = "extended_page";
    pub const OK: &str = "ok";
    pub const CANCEL: &str = "cancel";
    pub const APPLY: &str = "apply";
}

/// The pages of the dialog in the order of its tabs: the form of each page and the tab it
/// goes onto. The one table for the program, `--render`, `--check` and the tests.
pub const PAGES: [(&str, &str); 9] = [
    (super::general::id::FORM, id::GENERAL_PAGE),
    (super::devices::id::FORM, id::DEVICES_PAGE),
    (super::files::id::FORM, id::FILES_PAGE),
    (super::display::id::FORM, id::DISPLAY_PAGE),
    (super::monitor::id::FORM, id::MONITOR_PAGE),
    (super::text_settings::id::FORM, id::TEXTS_PAGE),
    (super::remote_settings::id::FORM, id::REMOTE_PAGE),
    (super::sound_settings::id::FORM, id::SOUNDS_PAGE),
    (super::extended::id::FORM, id::EXTENDED_PAGE),
];

/// Puts `sub`, the form of page `index` of [`PAGES`], onto its tab of the dialog `form`
/// and shows that page. False if the dialog has no such tab.
pub fn embed_page(form: &mut Control, index: usize, sub: Control, fonts: &Fonts) -> bool {
    let Some(&(_, tab)) = PAGES.get(index) else { return false };
    if !form.embed(tab, sub, fonts) {
        return false;
    }
    if let Some(pc) = form.find_mut(id::PAGES) {
        pc.set_active_page(tab);
    }
    true
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    let mut form = Control::new(
        id::FORM,
        Kind::Window(Window {
            caption: tr(t::TITLE),
            buttons: CaptionButtons { minimize: false, maximize: false, ..Default::default() },
            placement: Placement::CenterOnOwner,
            min_width: 473,
            min_height: 376,
            ..Default::default()
        }),
        Rect::new(0, 0, 465, 349),
    );
    form.child(
        id::PAGES,
        Kind::Tabs(Tabs {
            active_page: id::GENERAL_PAGE.into(),
            tab_height: 18,
            ..Default::default()
        }),
        Rect::new(6, 6, 453, 311),
        |c| {
            c.anchors = Anchors::ALL;
            c.tab_order = Some(0);
            c.child(
                id::GENERAL_PAGE,
                Kind::TabPage(TabPage { caption: tr(t::GENERAL_PAGE), ..Default::default() }),
                Rect::new(0, 0, 0, 0),
                |_| {},
            );
            c.child(
                id::DEVICES_PAGE,
                Kind::TabPage(TabPage {
                    caption: tr(t::DEVICES_PAGE),
                    image_index: Some(1),
                    ..Default::default()
                }),
                Rect::new(0, 0, 0, 0),
                |_| {},
            );
            c.child(
                id::FILES_PAGE,
                Kind::TabPage(TabPage {
                    caption: tr(t::FILES_PAGE),
                    image_index: Some(2),
                    ..Default::default()
                }),
                Rect::new(0, 0, 0, 0),
                |_| {},
            );
            c.child(
                id::DISPLAY_PAGE,
                Kind::TabPage(TabPage {
                    caption: tr(t::DISPLAY_PAGE),
                    image_index: Some(3),
                    ..Default::default()
                }),
                Rect::new(0, 0, 0, 0),
                |_| {},
            );
            c.child(
                id::MONITOR_PAGE,
                Kind::TabPage(TabPage {
                    caption: tr(t::MONITOR_PAGE),
                    image_index: Some(4),
                    ..Default::default()
                }),
                Rect::new(0, 0, 0, 0),
                |_| {},
            );
            c.child(
                id::TEXTS_PAGE,
                Kind::TabPage(TabPage {
                    caption: tr(t::TEXTS_PAGE),
                    image_index: Some(7),
                    ..Default::default()
                }),
                Rect::new(0, 0, 0, 0),
                |_| {},
            );
            c.child(
                id::REMOTE_PAGE,
                Kind::TabPage(TabPage {
                    caption: tr(t::REMOTE_PAGE),
                    image_index: Some(8),
                    ..Default::default()
                }),
                Rect::new(0, 0, 0, 0),
                |_| {},
            );
            c.child(
                id::SOUNDS_PAGE,
                Kind::TabPage(TabPage {
                    caption: tr(t::SOUNDS_PAGE),
                    image_index: Some(6),
                    ..Default::default()
                }),
                Rect::new(0, 0, 0, 0),
                |_| {},
            );
            c.child(
                id::EXTENDED_PAGE,
                Kind::TabPage(TabPage {
                    caption: tr(t::EXTENDED_PAGE),
                    image_index: Some(5),
                    ..Default::default()
                }),
                Rect::new(0, 0, 0, 0),
                |_| {},
            );
        },
    );
    form.child(
        id::OK,
        Kind::Button(Button { caption: tr(t::OK), default: true, ..Default::default() }),
        Rect::new(212, 322, 79, 23),
        |c| {
            c.anchors = Anchors { left: false, top: false, right: true, bottom: true };
            c.tab_order = Some(1);
        },
    );
    form.child(
        id::CANCEL,
        Kind::Button(Button { caption: tr(t::CANCEL), cancel: true, ..Default::default() }),
        Rect::new(296, 322, 79, 23),
        |c| {
            c.anchors = Anchors { left: false, top: false, right: true, bottom: true };
            c.tab_order = Some(2);
            c.tab_stop = Some(false);
        },
    );
    form.child(
        id::APPLY,
        Kind::Button(Button { caption: tr(t::APPLY), ..Default::default() }),
        Rect::new(380, 322, 79, 23),
        |c| {
            c.anchors = Anchors { left: false, top: false, right: true, bottom: true };
            c.tab_order = Some(3);
            c.tab_stop = Some(false);
        },
    );
    form.layout(fonts);
    form
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The table names the tabs in the order the dialog has them, every page form exists,
    /// and the page numbers the settings logic uses are those of the table.
    #[test]
    fn pages_follow_the_tabs() {
        let form = build(Language::German, &Fonts::new(None, &[]));
        let tabs: Vec<&str> =
            form.find(id::PAGES).unwrap().children.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(tabs, PAGES.map(|(_, tab)| tab));
        for (page, _) in PAGES {
            assert!(crate::forms::by_name(page).is_some(), "{page}");
        }
        use crate::settings_form as s;
        for (index, page) in [
            (s::PAGE_GENERAL, crate::forms::general::id::FORM),
            (s::PAGE_DEVICES, crate::forms::devices::id::FORM),
            (s::PAGE_DISPLAY, crate::forms::display::id::FORM),
            (s::PAGE_MONITOR, crate::forms::monitor::id::FORM),
            (s::PAGE_TEXTS, crate::forms::text_settings::id::FORM),
            (s::PAGE_REMOTE, crate::forms::remote_settings::id::FORM),
            (s::PAGE_SOUNDS, crate::forms::sound_settings::id::FORM),
        ] {
            assert_eq!(PAGES[index].0, page);
        }
    }

    #[test]
    fn a_page_goes_onto_its_tab() {
        let fonts = Fonts::new(None, &[]);
        let mut form = build(Language::German, &fonts);
        let sub = crate::forms::extended::build(Language::German, &fonts);
        assert!(embed_page(&mut form, 8, sub, &fonts));
        let pc = form.find(id::PAGES).unwrap();
        assert_eq!(pc.active_page_name(), id::EXTENDED_PAGE);
        let page = form.find(id::EXTENDED_PAGE).unwrap();
        assert!(page.find(crate::forms::extended::id::SEND_SID).is_some());
        let sub = crate::forms::extended::build(Language::German, &fonts);
        assert!(!embed_page(&mut form, 9, sub, &fonts));
    }
}

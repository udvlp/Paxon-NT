//! The settings dialog; its pages are separate forms.

use super::dsl::{anchor, button, ctl, tab_page, window};
use i18n::Language;
use i18n::form::settings as t;
use widgets::form::Anchors;
use widgets::widget::*;
use widgets::{Control, Fonts};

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
/// goes onto. The one table for the program, `--render` and the tests.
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
    window(
        id::FORM,
        // Paxon 3: 465; wider for the tabs in one row (`settings_form::fit_tabs` widens more)
        497,
        359,
        Window {
            caption: tr(t::TITLE),
            buttons: CaptionButtons { minimize: false, maximize: false, ..Default::default() },
            placement: Placement::CenterOnOwner,
            // (with the frame: no smaller than it opens)
            min_width: 513,
            min_height: 398,
            ..Default::default()
        },
    )
    .children([
        ctl(
            id::PAGES,
            Kind::Tabs(Tabs {
                active_page: id::GENERAL_PAGE.into(),
                tab_height: 18,
                ..Default::default()
            }),
        )
        .at(6, 6, 485, 319)
        .anchors(Anchors::ALL)
        .tab(0)
        .children([
            tab_page(id::GENERAL_PAGE, tr(t::GENERAL_PAGE)),
            tab_page(id::DEVICES_PAGE, tr(t::DEVICES_PAGE)).image(1),
            tab_page(id::FILES_PAGE, tr(t::FILES_PAGE)).image(2),
            tab_page(id::DISPLAY_PAGE, tr(t::DISPLAY_PAGE)).image(3),
            tab_page(id::MONITOR_PAGE, tr(t::MONITOR_PAGE)).image(4),
            tab_page(id::TEXTS_PAGE, tr(t::TEXTS_PAGE)).image(7),
            tab_page(id::REMOTE_PAGE, tr(t::REMOTE_PAGE)).image(8),
            tab_page(id::SOUNDS_PAGE, tr(t::SOUNDS_PAGE)).image(6),
            tab_page(id::EXTENDED_PAGE, tr(t::EXTENDED_PAGE)).image(5),
        ]),
        ctl(
            id::OK,
            Kind::Button(Button { caption: tr(t::OK), default: true, ..Default::default() }),
        )
        .at(220, 330, 87, 23)
        .anchors(anchor::RIGHT_BOTTOM)
        .tab(1),
        ctl(
            id::CANCEL,
            Kind::Button(Button { caption: tr(t::CANCEL), cancel: true, ..Default::default() }),
        )
        .at(312, 330, 87, 23)
        .anchors(anchor::RIGHT_BOTTOM)
        .tab(2)
        .no_tab_stop(),
        button(id::APPLY, tr(t::APPLY))
            .at(404, 330, 87, 23)
            .anchors(anchor::RIGHT_BOTTOM)
            .tab(3)
            .no_tab_stop(),
    ])
    .finish(fonts)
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

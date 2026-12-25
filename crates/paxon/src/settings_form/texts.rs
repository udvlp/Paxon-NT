//! The texts page: the greeting, end, info, news and the text blocks, one in the memo at a
//! time.

use super::{Page, selected, set_items, set_text, text};
use crate::forms::texts::id as texts;
use config::{Config, TextKind};
use widgets::Control;

/// The name of a text kind.
pub fn text_kind_name(kind: TextKind) -> String {
    use i18n::text_names as T;
    let name = match kind {
        TextKind::Greeting => T::TEN_GREETING,
        TextKind::AwayGreeting => T::TEN_AWAY_GREETING,
        TextKind::End => T::TEN_END,
        TextKind::Info => T::TEN_INFO,
        TextKind::News => T::TEN_NEWS,
        // no key of its own (Ctrl+0 is the font's 100 %)
        TextKind::Key0 => T::TEN_TEN,
        _ => {
            let key = kind.key().unwrap_or_default();
            return i18n::tr!(T::TEN_N, key, key);
        }
    };
    name.text().to_string()
}

/// The names of all text kinds, in the order of [`TextKind::ALL`].
pub fn text_kind_names() -> Vec<String> {
    TextKind::ALL.into_iter().map(text_kind_name).collect()
}

#[derive(Clone, Debug)]
pub(super) struct TextsPage {
    /// The language of the program when the dialog was opened: a greeting or end that is
    /// not set is shown, and told from one typed in, as the program's text in it.
    language: i18n::Language,
    /// The kinds the core has.
    kinds: Vec<TextKind>,
    texts: Vec<String>,
    /// The text shown in the memo.
    index: Option<usize>,
}

impl TextsPage {
    pub(super) fn new(c: &Config, language: i18n::Language) -> TextsPage {
        // a greeting or end that is not set shows the program's, in its language
        let texts = TextKind::ALL
            .into_iter()
            .map(|kind| crate::state::settings_text(&c.texts, kind, language))
            .collect();
        TextsPage { language, kinds: TextKind::ALL.to_vec(), texts, index: None }
    }

    /// Without the greeting for the time without a window: the core does not know it.
    pub(super) fn without_away_greeting(&mut self) {
        if let Some(i) = self.kinds.iter().position(|&k| k == TextKind::AwayGreeting) {
            self.kinds.remove(i);
            self.texts.remove(i);
        }
    }

    /// Keeps the text in the memo.
    fn save_current(&mut self, form: &Control) {
        if let Some(i) = self.index
            && let Some(t) = text(form, texts::TEXT)
        {
            self.texts[i] = t.replace("\r\n", "\n").replace('\r', "\n");
        }
    }

    /// Another text kind: keeps the old text, shows the new one.
    fn kind_change(&mut self, form: &mut Control) {
        self.save_current(form);
        self.index = selected(form, texts::TEXT_KIND).filter(|&i| i < self.texts.len());
        if let Some(i) = self.index {
            let t = self.texts[i].clone();
            set_text(form, texts::TEXT, &t);
        }
    }
}

impl Page for TextsPage {
    fn key(&self) -> &'static str {
        texts::TEXT_KIND
    }

    fn fill(&mut self, form: &mut Control, _c: &Config) {
        let names: Vec<String> = self.kinds.iter().map(|&k| text_kind_name(k)).collect();
        set_items(form, texts::TEXT_KIND, &names, Some(0));
        self.index = None;
        self.kind_change(form);
    }

    /// The program's own greeting or end is not kept as the user's: it stays the program's,
    /// also in another language (the language is the one the texts were shown in).
    fn apply(&mut self, form: &mut Control, c: &mut Config) {
        self.save_current(form);
        for (&kind, t) in self.kinds.iter().zip(&self.texts) {
            let own = crate::state::default_text(kind, self.language).as_ref() != Some(t);
            c.texts.set(kind, own.then(|| t.clone()));
        }
    }

    fn change(&mut self, form: &mut Control, id: &str) -> bool {
        if id != texts::TEXT_KIND {
            return false;
        }
        self.kind_change(form);
        true
    }
}

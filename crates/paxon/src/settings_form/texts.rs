//! The texts page: the greeting, end, info, news and the text blocks, one in the memo at a
//! time.

use super::{Page, selected, set_items, set_text, text};
use crate::forms::texts::id as texts;
use config::Config;
use widgets::Control;

/// The names of the text kinds, in the order of their ids.
pub fn text_kind_names() -> Vec<String> {
    use i18n::text_names as T;
    let mut names: Vec<String> = [T::TEN_GREETING, T::TEN_END, T::TEN_INFO, T::TEN_NEWS]
        .iter()
        .map(|n| n.text().to_string())
        .collect();
    // te_1..te_0: `TEN_N` with n and n % 10
    names.extend((1..=10).map(|n| i18n::tr!(T::TEN_N, n, n % 10)));
    names
}

#[derive(Clone, Debug)]
pub(super) struct TextsPage {
    /// The language of the program when the dialog was opened: a greeting or end that is
    /// not set is shown, and told from one typed in, as the program's text in it.
    language: i18n::Language,
    texts: Vec<String>,
    /// The text shown in the memo.
    index: Option<usize>,
}

impl TextsPage {
    pub(super) fn new(c: &Config, language: i18n::Language) -> TextsPage {
        // a greeting or end that is not set shows the program's, in its language
        let texts = (0..config::Texts::COUNT)
            .map(|kind| crate::ext::settings_text(&c.texts, kind as u8, language))
            .collect();
        TextsPage { language, texts, index: None }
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
        let kinds = text_kind_names();
        let kinds: Vec<&str> = kinds.iter().map(String::as_str).collect();
        set_items(form, texts::TEXT_KIND, &kinds, Some(0));
        self.index = None;
        self.kind_change(form);
    }

    /// The program's own greeting or end is not kept as the user's: it stays the program's,
    /// also in another language (the language is the one the texts were shown in).
    fn apply(&mut self, form: &mut Control, c: &mut Config) {
        self.save_current(form);
        for (kind, t) in self.texts.iter().enumerate() {
            let own = crate::ext::default_text(kind as u8, self.language).as_ref() != Some(t);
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

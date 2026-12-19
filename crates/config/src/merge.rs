//! The changes of a dialog over settings that may have changed meanwhile (CC-21): a modeless
//! settings dialog shows the settings as they were when it opened; another window can change
//! the core's settings while it is open. What the dialog takes over is what its user changed,
//! not every value it shows.

use toml::Value;

use crate::Config;

/// What `mine` changed against `base`, put over `theirs`: a value that `mine` has as `base`
/// had it is that of `theirs`. A list counts as one value. Settings that cannot be compared
/// (no TOML) give `mine`.
pub fn merge_changes(base: &Config, mine: &Config, theirs: &Config) -> Config {
    let value = |c: &Config| Value::try_from(c).ok();
    let (Some(b), Some(m), Some(mut t)) = (value(base), value(mine), value(theirs)) else {
        return mine.clone();
    };
    merge(&b, &m, &mut t);
    t.try_into().unwrap_or_else(|_| mine.clone())
}

fn merge(base: &Value, mine: &Value, theirs: &mut Value) {
    match (base, mine, theirs) {
        (Value::Table(b), Value::Table(m), Value::Table(t)) => {
            for (k, mv) in m {
                match (b.get(k), t.get_mut(k)) {
                    (Some(bv), Some(tv)) => merge(bv, mv, tv),
                    (Some(bv), None) => {
                        if bv != mv {
                            t.insert(k.clone(), mv.clone());
                        }
                    }
                    (None, _) => {
                        t.insert(k.clone(), mv.clone());
                    }
                }
            }
            // what the dialog took away
            for k in b.keys().filter(|k| !m.contains_key(*k)) {
                t.remove(k);
            }
        }
        (b, m, t) => {
            if b != m {
                *t = m.clone();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The dialog changed the font, another window the channels meanwhile: both stay.
    #[test]
    fn the_changes_of_both_stay() {
        let base = Config::default();
        let mut mine = base.clone();
        mine.display.font_percent = base.display.font_percent + 25;
        let mut theirs = base.clone();
        theirs.general.channels = base.general.channels + 3;
        let merged = merge_changes(&base, &mine, &theirs);
        assert_eq!(merged.display.font_percent, mine.display.font_percent);
        assert_eq!(merged.general.channels, theirs.general.channels);
        // unchanged by the dialog: as they are
        assert_eq!(merge_changes(&base, &base, &theirs), theirs);
        // a list is one value
        let mut mine = base.clone();
        mine.my_calls = vec![crate::MyCall { call: "DB0ABC".into(), ssids: vec![0] }];
        assert_eq!(merge_changes(&base, &mine, &theirs).my_calls, mine.my_calls);
    }
}

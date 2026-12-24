//! The monitor page: what the monitor shows, with a sample.

use super::bind::Bind;
use super::{PAGE_MONITOR, Page, Reply, fill_console, page_mut, rgb};
use crate::controls::{checked, selected, set_enabled, set_items, set_text, text};
use crate::forms::monitor::id as monitor;
use config::Config;
use widgets::Control;

/// Binary data in the sample, as its bytes.
const BINARY_EXAMPLE: &[u8] = b"\xc7\xc3f\x03\xa8\x8eXP\x01\x89\xa3f\x8f\x02\xbd\x9152z\x9e\x04c)\xad\xa9\xefl\xdc\xb8q\xd3\xc6\x8d\x9f\xee)\xbb\x04x\\\xfa\xf6\xe2ER#\xa5\xa5\xfd\xc3f\x03\xa8\x8eXP";

static BINDS: [Bind; 7] = [
    Bind::Check {
        id: monitor::STATUS,
        get: |c| c.monitor.status,
        set: |c, on| c.monitor.status = on,
    },
    Bind::Check {
        id: monitor::INFORMATION,
        get: |c| c.monitor.information,
        set: |c, on| c.monitor.information = on,
    },
    Bind::Check {
        id: monitor::INFORMATION_CONTENT,
        get: |c| c.monitor.information_content,
        set: |c, on| c.monitor.information_content = on,
    },
    Bind::Check {
        id: monitor::INFORMATION_BINARY,
        get: |c| c.monitor.information_binary,
        set: |c, on| c.monitor.information_binary = on,
    },
    Bind::Check {
        id: monitor::UNPROTO,
        get: |c| c.monitor.unproto,
        set: |c, on| c.monitor.unproto = on,
    },
    Bind::Check { id: monitor::LOCAL, get: |c| c.monitor.local, set: |c, on| c.monitor.local = on },
    Bind::Check {
        id: monitor::PORT_NUMBER,
        get: |c| c.monitor.port,
        set: |c, on| c.monitor.port = on,
    },
];

/// The colours of the sample: those of the settings (not of the display page before it is
/// applied).
#[derive(Clone, Debug)]
pub(super) struct MonitorPage {
    pub(super) colors: config::Colors,
    /// The radio channels to filter by, name and ID; None: the core has no filter.
    pub(super) channels: Option<Vec<(String, String)>>,
    /// The IDs of the choices for the channel, the first ("", all) left out.
    ids: Vec<String>,
}

impl MonitorPage {
    pub(super) fn new(c: &Config) -> MonitorPage {
        let colors = c.display.colors.clone();
        MonitorPage { colors, channels: Some(Vec::new()), ids: Vec::new() }
    }

    /// The filter: the callsigns and the radio channels, the one set also while its device is
    /// not there.
    fn fill_filter(&mut self, form: &mut Control, c: &Config) {
        let set = &c.monitor.filter_port;
        let mut channels = self.channels.clone().unwrap_or_default();
        if !set.is_empty() && !channels.iter().any(|(_, id)| id == set) {
            channels.push((set.clone(), set.clone()));
        }
        let (names, ids): (Vec<_>, Vec<_>) = channels.into_iter().unzip();
        self.ids = ids;
        let mut items = vec![i18n::form::monitor::FILTER_ALL_CHANNELS.text().to_string()];
        items.extend(names);
        let index = self.ids.iter().position(|id| id == set).map_or(0, |i| i + 1);
        set_items(form, monitor::FILTER_CHANNEL, &items, Some(index));
        set_text(form, monitor::FILTER_CALLS, &c.monitor.filter_calls);
        for id in [
            monitor::FILTER_CALLS_LABEL,
            monitor::FILTER_CALLS,
            monitor::FILTER_CHANNEL_LABEL,
            monitor::FILTER_CHANNEL,
        ] {
            set_enabled(form, id, self.channels.is_some());
        }
    }

    /// The sample as the switches make it look.
    fn example(&self, form: &mut Control) {
        let on = |n: &str| checked(form, n).unwrap_or(false);
        let port = if on(monitor::PORT_NUMBER) { "001: " } else { "" };
        let mut s: Vec<(u8, String)> = Vec::new();
        let mut w = |c: u8, t: String| s.push((c, t + "\n"));
        if on(monitor::LOCAL) {
            w(6, "[TNC COM2 38400: Init]".into());
            w(6, "  T15: ok".into());
        }
        if on(monitor::STATUS) {
            w(1, format!("[{port}DG1FAZ-1 > DB0DAR v DB0FT SABM+]"));
            w(10, format!("[{port}DB0DAR > DG1FAZ-1 v DB0FT* UA-]"));
        }
        let info = on(monitor::INFORMATION);
        let content = on(monitor::INFORMATION_CONTENT);
        if info {
            w(10, format!("[{port}DB0DAR > DG1FAZ-1 v DB0FT* I00^]"));
            if content {
                w(5, "RMNC/FlexNet V3.3h * Digipeater Technische Hochschule Darmstadt".into());
            }
        }
        if on(monitor::UNPROTO) {
            w(1, format!("[{port}DB0ZDF-8 > MAILS UI^]"));
            w(5, "DG1FAZ".into());
        }
        if on(monitor::STATUS) {
            w(1, format!("[{port}DG1FAZ-1 > DB0DAR v DB0FT RR1-]"));
        }
        if info {
            if content {
                if on(monitor::INFORMATION_BINARY) {
                    w(1, format!("[{port}DB0ZDF-8 > DG1FAZ v DB0FT* I51^]"));
                    w(5, BINARY_EXAMPLE.iter().map(|&b| b as char).collect());
                } else {
                    w(1, format!("[{port}DB0ZDF-8 > DG1FAZ v DB0FT* I51^ BIN230]"));
                }
            } else {
                w(1, format!("[{port}DB0ZDF-8 > DG1FAZ v DB0FT* I51^]"));
            }
        }
        let m = &self.colors;
        let palette = [
            (1, rgb(m.monitor_header_sent)),
            (5, rgb(m.monitor_data)),
            (6, rgb(m.monitor_local)),
            (10, rgb(m.monitor_header_received)),
        ];
        let bg = rgb(m.monitor_background);
        let modern = checked(form, crate::forms::display::id::MODERN_FONT).unwrap_or(true);
        if let Some(c) = page_mut(form, PAGE_MONITOR).find_mut(monitor::EXAMPLE) {
            fill_console(c, &s, (75, modern), &palette, bg);
        }
    }

    /// The information switch: enables the switches below it.
    fn information_click(&self, form: &mut Control) {
        let info = checked(form, monitor::INFORMATION).unwrap_or(false);
        let content = checked(form, monitor::INFORMATION_CONTENT).unwrap_or(false);
        set_enabled(form, monitor::INFORMATION_CONTENT, info);
        set_enabled(form, monitor::INFORMATION_BINARY, info && content);
        self.example(form);
    }

    /// The information content switch: enables the binary switch.
    fn content_click(&self, form: &mut Control) {
        let content = checked(form, monitor::INFORMATION_CONTENT).unwrap_or(false);
        set_enabled(form, monitor::INFORMATION_BINARY, content);
        self.example(form);
    }
}

impl Page for MonitorPage {
    fn key(&self) -> &'static str {
        monitor::STATUS
    }

    fn binds(&self) -> &'static [Bind] {
        &BINDS
    }

    fn fill(&mut self, form: &mut Control, c: &Config) {
        self.information_click(form);
        self.fill_filter(form, c);
    }

    fn apply(&mut self, form: &mut Control, c: &mut Config) {
        if let Some(calls) = text(form, monitor::FILTER_CALLS) {
            let calls: Vec<&str> = calls.split_whitespace().collect();
            c.monitor.filter_calls = calls.join(" ").to_uppercase();
        }
        if let Some(i) = selected(form, monitor::FILTER_CHANNEL) {
            let id = i.checked_sub(1).and_then(|i| self.ids.get(i));
            c.monitor.filter_port = id.cloned().unwrap_or_default();
        }
    }

    fn click(&mut self, form: &mut Control, id: &str) -> Option<Reply> {
        match id {
            monitor::INFORMATION => self.information_click(form),
            monitor::INFORMATION_CONTENT => self.content_click(form),
            monitor::UNPROTO
            | monitor::INFORMATION_BINARY
            | monitor::LOCAL
            | monitor::STATUS
            | monitor::PORT_NUMBER => self.example(form),
            _ => return None,
        }
        Some(Reply::Done)
    }
}

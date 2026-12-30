//! View › PaxNet Status: a window beside the main window with what the node knows and who uses it.
//! The core is asked while it is open, the less often the more the node knows.

use portable::time::{Duration, Instant};
use std::cmp::Reverse;

use jiff::civil::DateTime;
use paxcore::{
    Command, NodeDestination, NodeLinkState, NodeNet, NodeState, PortId, RadioId, RequestId,
};
use widgets::Control;
use widgets::input::Event;
use widgets::lists::{self, ListViewState, Row};
use widgets::widget::{self, DialogResult};
use widgets::window::{Context, Flow, FormId};

use i18n::form::node_view as t;

use super::dialogs::Dialog;
use super::heard::{channel_of, time_text};
use super::{App, main_window, ui};
use crate::Forms;
use crate::controls::{set_caption, set_enabled, text};
use crate::forms::main::id as main_win;
use crate::forms::node_view::id as node;
use portable::Every as Ticker;

/// How often the event loop looks whether to ask.
const TICK: Duration = Duration::from_secs(1);
/// A question without an answer is asked again (a long answer takes its time on a slow line).
const ANSWER: Duration = Duration::from_secs(30);

/// How long after an answer with this many destinations the core is asked again.
fn pause(destinations: usize) -> Duration {
    Duration::from_secs((3 + destinations as u64 / 250).min(30))
}

/// The order of the rows by a column: the values not known last.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Order(bool, String, u64);

impl Order {
    fn number(n: Option<u32>) -> Order {
        Order(n.is_none(), String::new(), n.unwrap_or_default().into())
    }

    fn text(s: &str) -> Order {
        Order(s.is_empty(), s.to_lowercase(), 0)
    }

    /// The callsigns without SSID, then by their SSIDs.
    fn call(call: &str) -> Order {
        let (base, ssid) = split_ssid(call);
        Order(base.is_empty(), base.to_string(), ssid.into())
    }
}

/// A row of a list.
struct Item {
    /// What it is of, to find it again among those of the next answer.
    key: String,
    cells: Vec<String>,
    /// One for each of the cells.
    order: Vec<Order>,
}

/// A list of the window as it shows.
#[derive(Default)]
struct Shown {
    keys: Vec<String>,
    /// The place of each row among the items it was filled with.
    places: Vec<usize>,
    /// The column it is sorted by, and whether the other way round; None: as told.
    sorted: Option<(usize, bool)>,
}

impl Shown {
    /// The place of the row selected among the items.
    fn selected(&self, lv: &ListViewState) -> Option<usize> {
        lists::selected_row(lv).and_then(|i| self.places.get(i)).copied()
    }

    /// The rows of the list; what is selected stays so, and what is at the top.
    fn fill(&mut self, lv: &mut ListViewState, items: Vec<Item>) {
        let mut items: Vec<(usize, Item)> = items.into_iter().enumerate().collect();
        if let Some((column, reversed)) = self.sorted {
            let order = |(_, i): &(usize, Item)| i.order.get(column).cloned();
            if reversed {
                items.sort_by_cached_key(|i| Reverse(order(i)));
            } else {
                items.sort_by_cached_key(order);
            }
        }
        lv.sorted = self.sorted;
        self.places = items.iter().map(|(place, _)| *place).collect();
        let same = |((_, i), (key, row)): (&(usize, Item), (&String, &Row))| {
            i.key == *key && i.cells == row.cells
        };
        if items.len() == lv.rows.len()
            && self.keys.len() == lv.rows.len()
            && items.iter().zip(self.keys.iter().zip(&lv.rows)).all(same)
        {
            return;
        }
        let key_of = |i: Option<usize>| i.and_then(|i| self.keys.get(i)).cloned();
        let selected = key_of(lists::selected_row(lv));
        let (top, focus) = (key_of(Some(lv.top)), key_of(lv.focus));
        let (keys, rows): (Vec<String>, Vec<Row>) =
            items.into_iter().map(|(_, i)| (i.key, Row::new(i.cells))).unzip();
        let place = |key: Option<String>| key.and_then(|k| keys.iter().position(|o| *o == k));
        (lv.rows, lv.focus, lv.anchor) = (rows, None, None);
        lists::select_row(lv, place(selected));
        lv.focus = place(focus);
        lv.top = place(top).unwrap_or(lv.top).min(lv.rows.len().saturating_sub(1));
        self.keys = keys;
    }
}

/// The window while it is open.
pub(super) struct NodeView {
    form: FormId,
    /// Wakes the event loop.
    _ticker: Option<Ticker>,
    /// The question that waits for its answer.
    asked: Option<(RequestId, Instant)>,
    /// The next one.
    next: Instant,
    /// What the core told last; None: nothing yet.
    state: Option<NodeState>,
    /// By this computer's clock: when the node was started, and when each visitor came.
    started: Option<DateTime>,
    since: Vec<DateTime>,
    neighbours: Shown,
    destinations: Shown,
    visitors: Shown,
}

/// The window's dialog; what it shows is in `NodeView`, which the core's answers reach.
struct NodeViewDialog;

impl Dialog for NodeViewDialog {
    fn event(&mut self, app: &mut App, _: &Forms, cx: &mut Context, event: &Event) -> Flow {
        match event {
            Event::Change(n) if n == node::SEARCH => {
                if let Some(lv) = cx.root().find_list_mut(node::DESTINATIONS) {
                    lv.top = 0;
                }
                app.show_node_view(cx);
            }
            Event::Change(_) => app.node_view_buttons(cx),
            Event::ColumnClick(n, column) => {
                let Some(v) = &mut app.ui.node_view else { return Flow::Continue };
                let shown = match n.as_str() {
                    node::NEIGHBOURS => &mut v.neighbours,
                    node::DESTINATIONS => &mut v.destinations,
                    _ => &mut v.visitors,
                };
                let again = shown.sorted == Some((*column, false));
                shown.sorted = Some((*column, again));
                app.show_node_view(cx);
            }
            Event::ContextPopup(n) if n == node::NEIGHBOURS => {
                popup(cx, node::RECONNECT, t::RECONNECT)
            }
            Event::ContextPopup(n) if n == node::VISITORS => {
                popup(cx, node::DISCONNECT, t::DISCONNECT)
            }
            Event::Click(n) if n == node::RECONNECT => app.node_reconnect(cx),
            Event::Click(n) if n == node::DISCONNECT => app.node_disconnect(cx),
            _ => {}
        }
        Flow::Continue
    }

    /// Its place and size are kept for the next time.
    fn closed(
        self: Box<Self>,
        app: &mut App,
        _: &Forms,
        cx: &mut Context,
        _: DialogResult,
        root: &mut Control,
    ) {
        app.ui.node_view = None;
        app.config.run.windows.node_view = main_window::position_of(root);
        if let Some(m) = cx.find(main_win::FORM).and_then(|id| cx.get(id)) {
            ui::set_action_checked(m, main_win::NODE_VIEW, false);
        }
    }
}

/// The menu of a list: what its button does, if that can be done.
fn popup(cx: &mut Context, button: &str, caption: i18n::Id) {
    let item = widget::MenuItem {
        name: button.into(),
        caption: caption.text().into(),
        enabled: cx.root().find(button).is_some_and(|b| b.enabled),
        ..widget::MenuItem::default()
    };
    let menu =
        widget::PopupMenu { name: main_win::CHANNEL_POPUP.into(), images: None, items: vec![item] };
    let (x, y) = cx.context_point();
    cx.popup_menu(menu, x, y);
}

/// "DB0ABC-5" without its SSID, and that.
fn split_ssid(call: &str) -> (&str, u8) {
    let (base, ssid) = call.rsplit_once('-').unwrap_or((call, "0"));
    ssid.parse().map_or((call, 0), |n| (base, n))
}

/// "DB0ABC-0..3"; one SSID as the call has it.
fn destination_call(d: &NodeDestination) -> String {
    let (base, low) = split_ssid(&d.call);
    if d.high > low { format!("{base}-{low}..{}", d.high) } else { d.call.clone() }
}

/// Whether the destination is one looked for with `query` (in capitals): a part of its call or
/// of its alias, or a call with one of its SSIDs.
fn found(d: &NodeDestination, query: &str) -> bool {
    let (base, low) = split_ssid(&d.call);
    let of_call = match query.split_once('-') {
        Some((call, "")) => base.ends_with(call),
        Some((call, ssid)) => {
            base.ends_with(call)
                && ssid.parse().is_ok_and(|n: u8| (low..=d.high.max(low)).contains(&n))
        }
        None => base.contains(query),
    };
    of_call || d.alias.to_uppercase().contains(query)
}

fn net_text(net: NodeNet) -> &'static str {
    match net {
        NodeNet::FlexNet => "FlexNet",
        NodeNet::NetRom => "NET/ROM",
        NodeNet::Inp3 => "INP3",
        NodeNet::Local => t::NET_LOCAL.text(),
    }
}

fn state_text(state: NodeLinkState) -> &'static str {
    match state {
        NodeLinkState::Down => t::STATE_DOWN,
        NodeLinkState::Connecting => t::STATE_CONNECTING,
        NodeLinkState::Waiting => t::STATE_WAITING,
        NodeLinkState::Up => t::STATE_UP,
    }
    .text()
}

/// What a way costs: a time, with NET/ROM the quality ("Q 192").
fn cost_text(net: NodeNet, cost: u32) -> String {
    if net == NodeNet::NetRom { format!("Q {cost}") } else { cost.to_string() }
}

/// The dearer the later: the times, then the qualities.
fn cost_order(net: NodeNet, cost: Option<u32>) -> Order {
    let (rank, n) = match net {
        NodeNet::NetRom => ("q", cost.map(|q| 255u32.saturating_sub(q))),
        _ => ("", cost),
    };
    Order(n.is_none(), rank.into(), n.unwrap_or_default().into())
}

/// The time `seconds` ago; what was shown before stays when it is the same but for the rounding.
fn ago(now: DateTime, seconds: u64, before: Option<DateTime>) -> DateTime {
    let at = now.checked_sub(Duration::from_secs(seconds)).unwrap_or(now);
    let same = |b: &DateTime| b.duration_since(at).unsigned_abs() <= Duration::from_secs(2);
    before.filter(same).unwrap_or(at)
}

fn neighbour_items(
    state: &NodeState,
    channel: impl Fn(u32, Option<RadioId>) -> String,
) -> Vec<Item> {
    let item = |n: &paxcore::NodeNeighbour| {
        let channel = channel(n.port, n.radio);
        let time = |t: Option<u32>| t.map_or("-".to_string(), |t| t.to_string());
        let known = n.own.is_some() || n.other.is_some();
        // (a station entered has no link)
        let none = n.net == NodeNet::Local;
        let state = if none { "" } else { state_text(n.state) };
        Item {
            key: format!("{} {} {:?}", n.port, n.call, n.net),
            order: vec![
                Order::call(&n.call),
                Order::text(&channel),
                Order::text(net_text(n.net)),
                Order::text(state),
                Order::number(n.own.or(n.other)),
                cost_order(n.net, n.cost),
                Order::number((!none).then_some(n.destinations)),
            ],
            cells: vec![
                n.call.clone(),
                channel,
                net_text(n.net).into(),
                state.into(),
                if known { format!("{} / {}", time(n.own), time(n.other)) } else { String::new() },
                n.cost.map(|c| cost_text(n.net, c)).unwrap_or_default(),
                if none { String::new() } else { n.destinations.to_string() },
            ],
        }
    };
    state.neighbours.iter().map(item).collect()
}

/// Those that `query` finds.
fn destination_items(state: &NodeState, query: &str) -> Vec<Item> {
    let item = |d: &NodeDestination| Item {
        key: format!("{} {} {:?} {}", d.call, d.high, d.net, d.via),
        order: vec![
            Order::call(&d.call),
            Order::text(&d.alias),
            Order::text(net_text(d.net)),
            cost_order(d.net, Some(d.cost)),
            Order::call(&d.via),
        ],
        cells: vec![
            destination_call(d),
            d.alias.clone(),
            net_text(d.net).into(),
            cost_text(d.net, d.cost),
            d.via.clone(),
        ],
    };
    state.destinations.iter().filter(|d| found(d, query)).map(item).collect()
}

fn visitor_items(
    state: &NodeState,
    since: &[DateTime],
    now: DateTime,
    channel: impl Fn(u32, Option<RadioId>) -> String,
) -> Vec<Item> {
    let locale = locale::current();
    let item = |(v, at): (&paxcore::NodeVisitor, &DateTime)| {
        let channel = v.port.map(|p| channel(p, v.radio)).unwrap_or_default();
        let state = match (v.to.is_empty(), v.up) {
            (true, _) => t::STATE_PROMPT.text(),
            (false, true) => state_text(NodeLinkState::Up),
            (false, false) => state_text(NodeLinkState::Connecting),
        };
        Item {
            key: v.link.to_string(),
            order: vec![
                Order::call(&v.call),
                Order::text(&channel),
                Order::call(&v.to),
                Order(false, String::new(), u64::MAX - v.since),
                Order::text(state),
            ],
            cells: vec![
                v.call.clone(),
                channel,
                v.to.clone(),
                time_text(*at, now, &locale),
                state.into(),
            ],
        }
    };
    state.visitors.iter().zip(since).map(item).collect()
}

impl App {
    /// There is a node among the devices.
    fn has_node(&self) -> bool {
        let is_node =
            |d: &config::Device| !d.disabled && matches!(d.kind, config::DeviceKind::Node(_));
        self.config.devices.iter().any(is_node)
    }

    /// Whether the menu offers the window: with a node, of a core that tells of it (while the
    /// core is not reached it stays).
    pub(super) fn offers_node_view(&self) -> bool {
        self.has_node() && self.knows_node()
    }

    /// The core can run a node (one not reached now is taken to).
    pub(super) fn knows_node(&self) -> bool {
        self.core.drives(&config::DeviceKind::Node(Default::default()))
            || self.link.as_ref().is_some_and(|l| !l.connected)
    }

    /// View › PaxNet Status: opens or closes the window.
    pub(super) fn toggle_node_view(&mut self, forms: &Forms, cx: &mut Context) {
        if let Some(v) = &self.ui.node_view {
            return cx.close(v.form, DialogResult::Cancel);
        }
        if !self.offers_node_view() {
            return;
        }
        let Ok(mut form) = forms.load(node::FORM, cx.fonts()) else { return };
        let p = self.config.run.windows.node_view;
        main_window::restore_position(&mut form, p, 360, cx.fonts());
        form.layout(cx.fonts());
        let wake = self.wake.clone();
        self.ui.node_view = Some(NodeView {
            form: self.dialogs.show(cx, form, NodeViewDialog),
            _ticker: Ticker::start("node", TICK, move || wake()),
            asked: None,
            next: Instant::now(),
            state: None,
            started: None,
            since: Vec::new(),
            neighbours: Shown::default(),
            destinations: Shown::default(),
            visitors: Shown::default(),
        });
        self.node_view_wake(cx);
    }

    /// At each wake of the event loop: asks the core when it is time; without a node the
    /// window closes.
    pub(super) fn node_view_wake(&mut self, cx: &mut Context) {
        let has_node = self.has_node();
        let Some(v) = &self.ui.node_view else { return };
        if !has_node {
            return cx.close(v.form, DialogResult::Cancel);
        }
        let now = Instant::now();
        if v.asked.map_or(now >= v.next, |(_, at)| now >= at + ANSWER) {
            self.ask_node();
        }
    }

    /// Asks now; an answer still to come is of before.
    fn ask_node(&mut self) {
        let request = self.new_request();
        if let Some(v) = &mut self.ui.node_view {
            v.asked = Some((request, Instant::now()));
            self.core.send(Command::NodeState { request });
        }
    }

    /// The connection to the core is new: no answer comes to what was asked before.
    pub(super) fn node_view_lost(&mut self) {
        if let Some(v) = &mut self.ui.node_view {
            (v.asked, v.next) = (None, Instant::now());
        }
    }

    /// Another core: its node is another.
    pub(super) fn node_view_clear(&mut self, cx: &mut Context) {
        if let Some(v) = &mut self.ui.node_view {
            (v.state, v.started) = (None, None);
            v.since.clear();
        }
        self.node_view_lost();
        self.show_node_view(cx);
    }

    /// The core's answer.
    pub(super) fn node_told(&mut self, cx: &mut Context, request: RequestId, state: NodeState) {
        let Some(v) = &mut self.ui.node_view else { return };
        if v.asked.is_none_or(|(r, _)| r != request) {
            return;
        }
        v.asked = None;
        v.next = Instant::now() + pause(state.destinations.len());
        let now = jiff::ZonedDateTime::now().datetime();
        v.started = Some(ago(now, state.uptime, v.started));
        let before = v.state.take().map(|s| s.visitors).unwrap_or_default();
        let known = |link: u64| {
            let i = before.iter().position(|b| b.link == link)?;
            v.since.get(i).copied()
        };
        v.since = state.visitors.iter().map(|n| ago(now, n.since, known(n.link))).collect();
        v.state = Some(state);
        self.show_node_view(cx);
    }

    /// The window as things are.
    pub(super) fn show_node_view(&mut self, cx: &mut Context) {
        let channels = self.radio_channels();
        let channel = |port: u32, radio: Option<RadioId>| {
            channel_of(&channels, PortId(port), radio.unwrap_or(RadioId::Port(0)))
                .map(|i| channels[i].name.clone())
                .unwrap_or_default()
        };
        let Some(v) = &mut self.ui.node_view else { return };
        let Some(root) = cx.get(v.form) else { return };
        let nothing = NodeState::default();
        let state = v.state.as_ref().unwrap_or(&nothing);
        let now = jiff::ZonedDateTime::now().datetime();
        let status = match (&v.state, v.started) {
            (Some(s), Some(at)) if !s.call.is_empty() => {
                let runs = i18n::tr!(t::RUNNING, &s.call, time_text(at, now, &locale::current()));
                match &s.mailbox {
                    Some(m) => {
                        let kb = m.bytes.div_ceil(1024);
                        i18n::tr!(t::MAILBOX, runs, m.messages, m.unread, kb)
                    }
                    None => runs,
                }
            }
            (Some(_), _) => t::NOT_RUNNING.text().to_string(),
            (None, _) => String::new(),
        };
        set_caption(root, node::STATUS, &status);
        if let Some(lv) = root.find_list_mut(node::NEIGHBOURS) {
            v.neighbours.fill(lv, neighbour_items(state, channel));
        }
        let query = text(root, node::SEARCH).unwrap_or_default().trim().to_uppercase();
        let items = destination_items(state, &query);
        let count = match (items.len(), state.destinations.len()) {
            (_, 0) => String::new(),
            (some, all) if some < all => i18n::tr!(t::COUNT_OF, some, all),
            (_, all) => i18n::tr!(t::COUNT, all),
        };
        set_caption(root, node::COUNT, &count);
        if let Some(lv) = root.find_list_mut(node::DESTINATIONS) {
            v.destinations.fill(lv, items);
        }
        if let Some(lv) = root.find_list_mut(node::VISITORS) {
            v.visitors.fill(lv, visitor_items(state, &v.since, now, channel));
        }
        self.node_view_buttons(cx);
    }

    /// The neighbour selected whose link can be set up anew (a station entered has none).
    fn neighbour_selected(&self, cx: &mut Context) -> Option<(u32, String)> {
        let v = self.ui.node_view.as_ref()?;
        let place = v.neighbours.selected(cx.get(v.form)?.find_list(node::NEIGHBOURS)?)?;
        let n = v.state.as_ref()?.neighbours.get(place)?;
        (n.net != NodeNet::Local).then(|| (n.port, n.call.clone()))
    }

    /// The number of the connection selected.
    fn visitor_selected(&self, cx: &mut Context) -> Option<u64> {
        let v = self.ui.node_view.as_ref()?;
        let place = v.visitors.selected(cx.get(v.form)?.find_list(node::VISITORS)?)?;
        Some(v.state.as_ref()?.visitors.get(place)?.link)
    }

    /// The buttons work on what is selected.
    fn node_view_buttons(&self, cx: &mut Context) {
        let neighbour = self.neighbour_selected(cx).is_some();
        let visitor = self.visitor_selected(cx).is_some();
        if let Some(root) = self.ui.node_view.as_ref().and_then(|v| cx.get(v.form)) {
            set_enabled(root, node::RECONNECT, neighbour);
            set_enabled(root, node::DISCONNECT, visitor);
        }
    }

    fn node_reconnect(&mut self, cx: &mut Context) {
        if let Some((port, call)) = self.neighbour_selected(cx) {
            self.core.send(Command::NodeReconnect { port, call });
            self.ask_node();
        }
    }

    fn node_disconnect(&mut self, cx: &mut Context) {
        if let Some(link) = self.visitor_selected(cx) {
            self.core.send(Command::NodeDisconnect { link });
            self.ask_node();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn destination(call: &str, high: u8, alias: &str) -> NodeDestination {
        NodeDestination { call: call.into(), high, alias: alias.into(), ..Default::default() }
    }

    #[test]
    fn a_destination_is_found_by_call_ssid_and_alias() {
        let d = destination("DB0FAR-1", 9, "FarNod");
        for query in ["", "DB0", "FAR", "DB0FAR", "DB0FAR-", "DB0FAR-1", "FAR-9", "NOD"] {
            assert!(found(&d, query), "{query}");
        }
        for query in ["DB0FAR-0", "DB0FAR-10", "DB0FA-1", "DB1", "-X"] {
            assert!(!found(&d, query), "{query}");
        }
        let one = destination("DB0ONE", 0, "");
        assert!(found(&one, "DB0ONE-0") && !found(&one, "DB0ONE-1"));
        assert_eq!(destination_call(&d), "DB0FAR-1..9");
        assert_eq!(destination_call(&one), "DB0ONE");
        assert_eq!(destination_call(&destination("DB0ONE", 3, "")), "DB0ONE-0..3");
    }

    #[test]
    fn the_core_is_asked_less_often_for_more() {
        assert_eq!(pause(0), Duration::from_secs(3));
        assert_eq!(pause(1000), Duration::from_secs(7));
        assert_eq!(pause(100_000), Duration::from_secs(30));
    }

    fn items(calls: &[(&str, u32)]) -> Vec<Item> {
        let item = |&(call, cost): &(&str, u32)| Item {
            key: call.into(),
            cells: vec![call.into(), cost.to_string()],
            order: vec![Order::call(call), Order::number((cost > 0).then_some(cost))],
        };
        calls.iter().map(item).collect()
    }

    /// The row selected and the one at the top are found again wherever they are; a column
    /// sorts numbers as numbers, what is not known last.
    #[test]
    fn a_list_keeps_what_is_selected_and_its_place() {
        let (mut shown, mut lv) = (Shown::default(), ListViewState::default());
        let calls = |lv: &ListViewState| {
            lv.rows.iter().map(|r| r.cells[0].clone()).collect::<Vec<_>>().join(" ")
        };
        let told = [("DB0B-10", 100), ("DB0B-2", 9), ("DB0A", 0), ("DB0C", 20)];
        shown.fill(&mut lv, items(&told));
        assert_eq!(calls(&lv), "DB0B-10 DB0B-2 DB0A DB0C");
        lists::select_row(&mut lv, Some(1));
        lv.top = 2;
        // one more before them
        let mut more = vec![("DB0D", 5)];
        more.extend(told);
        shown.fill(&mut lv, items(&more));
        assert_eq!((lists::selected_row(&lv), lv.focus, lv.top), (Some(2), Some(2), 3));
        assert_eq!(shown.selected(&lv), Some(2));
        shown.sorted = Some((0, false));
        shown.fill(&mut lv, items(&more));
        assert_eq!(calls(&lv), "DB0A DB0B-2 DB0B-10 DB0C DB0D");
        assert_eq!((lists::selected_row(&lv), shown.selected(&lv)), (Some(1), Some(2)));
        assert_eq!(lv.sorted, Some((0, false)));
        shown.sorted = Some((1, false));
        shown.fill(&mut lv, items(&more));
        assert_eq!(calls(&lv), "DB0D DB0B-2 DB0C DB0B-10 DB0A");
        shown.sorted = Some((1, true));
        shown.fill(&mut lv, items(&more));
        assert_eq!(calls(&lv), "DB0A DB0B-10 DB0C DB0B-2 DB0D");
        // gone: nothing is selected, and a shorter list has its end
        lv.top = 4;
        shown.fill(&mut lv, items(&[("DB0A", 0)]));
        assert_eq!((lists::selected_row(&lv), lv.focus, lv.top), (None, None, 0));
        assert_eq!(shown.selected(&lv), None);
    }

    /// The times come before the qualities, the best of each first.
    #[test]
    fn the_best_way_costs_least() {
        let cost = |net, c| cost_order(net, Some(c));
        assert!(cost(NodeNet::FlexNet, 5) < cost(NodeNet::Inp3, 40));
        assert!(cost(NodeNet::Inp3, 3000) < cost(NodeNet::NetRom, 255));
        assert!(cost(NodeNet::NetRom, 192) < cost(NodeNet::NetRom, 10));
        assert!(cost(NodeNet::NetRom, 0) < cost_order(NodeNet::FlexNet, None));
        assert_eq!(cost_text(NodeNet::NetRom, 192), "Q 192");
    }
}

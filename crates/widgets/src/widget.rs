//! What a control is and what it shows: one variant of [`Kind`] per kind of control, each with
//! its own typed properties and state. Forms are built from these in code (see the builder
//! functions at the end); the widget layer paints and drives them.

use crate::color::Rgb;
use crate::scale::Scale;

pub use crate::bars::{
    Action, MenuItem, Pane, PopupMenu, Shortcut, Shrink, Toolbar, Truncation, pane_bounds,
};
pub use crate::chart::{Chart, Plot, PlotShape, Series};
pub use crate::edit::{CharCase, Edit};
pub use crate::lists::{Column, ComboBox, ComboStyle, Items, ListBox, ListView};
pub use crate::props::{CheckState, Cursor, DialogResult, HAlign, ScrollBars, VAlign};

/// The frame of a window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Border {
    /// Resizable frame with caption.
    #[default]
    Resizable,
    /// Fixed dialog frame.
    Dialog,
    /// Fixed single frame.
    Single,
    /// Fixed tool window frame (small caption).
    ToolWindow,
    /// Resizable tool window frame.
    ResizableToolWindow,
    /// No frame.
    None,
}

/// Where a window opens.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Placement {
    /// Where the window was the last time: the top left corner of its outer rectangle in
    /// logical pixels at `scale`, the scale of the window when it was stored (the physical
    /// position is `scale.px(x)`, `scale.px(y)`). Without a scale (stored by an older version)
    /// the scale is taken from the monitor that holds the position. A position off all monitors
    /// is moved onto the nearest one.
    Saved { x: i32, y: i32, scale: Option<Scale> },
    /// The system chooses the position, the size is kept.
    DefaultPosition,
    /// The system chooses position and size.
    Default,
    /// Centred on the screen.
    CenterOnScreen,
    /// Centred on the desktop.
    CenterOnDesktop,
    /// Centred on the main window.
    CenterOnMain,
    /// Centred on the window that opens it; without one on the main window, without that on
    /// the screen.
    #[default]
    CenterOnOwner,
    /// `num`/`den` of the width and height of the work area (the primary monitor's without
    /// the taskbar; the monitor's outside Windows) as its outer size, centred on it. The form
    /// keeps its designed size until the window has it.
    WorkArea { num: i32, den: i32 },
}

impl Placement {
    /// The stored position, if the window has one.
    pub fn saved(self) -> Option<(i32, i32)> {
        match self {
            Placement::Saved { x, y, .. } => Some((x, y)),
            _ => None,
        }
    }

    /// The scale a stored position was taken at, if it was stored with one.
    pub fn saved_scale(self) -> Option<Scale> {
        match self {
            Placement::Saved { scale, .. } => scale,
            _ => None,
        }
    }
}

/// How a window is shown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum WindowState {
    #[default]
    Normal,
    Minimized,
    Maximized,
}

/// The buttons of a window's caption.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptionButtons {
    pub system_menu: bool,
    pub minimize: bool,
    pub maximize: bool,
    pub help: bool,
}

impl Default for CaptionButtons {
    fn default() -> Self {
        CaptionButtons { system_menu: true, minimize: true, maximize: true, help: false }
    }
}

/// A top-level window.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Window {
    pub caption: String,
    pub border: Border,
    pub buttons: CaptionButtons,
    pub placement: Placement,
    pub state: WindowState,
    /// The window's outer size (frame included) when it is given that way, e.g. stored from
    /// the last time; otherwise the client area has the size of the control.
    pub outer_size: Option<(i32, i32)>,
    /// Limits of the outer size; 0: none.
    pub min_width: i32,
    pub min_height: i32,
    pub max_width: i32,
    pub max_height: i32,
    /// Stays above the other windows of the program.
    pub stay_on_top: bool,
    /// Keys go to the window's handler before the focused control.
    pub key_preview: bool,
    /// Drawn in the light colours also when the program draws dark (a picture with a white
    /// background on a white form).
    pub light: bool,
    /// The control focused when the window opens.
    pub active_control: Option<String>,
    /// Width of the border between the frame and the client area.
    pub border_width: i32,
    /// The commands of its menus and toolbars.
    pub actions: Vec<Action>,
}

/// A text label.
#[derive(Debug, Clone, PartialEq)]
pub struct Label {
    pub caption: String,
    pub align: HAlign,
    pub valign: VAlign,
    pub word_wrap: bool,
    pub transparent: bool,
    /// `&` marks the access key; off: `&` is shown as it is.
    pub accel: bool,
    /// The access key focuses this control.
    pub focus_control: Option<String>,
    /// Paints its own background colour instead of its parent's.
    pub own_color: bool,
    /// Clicks are reported.
    pub clickable: bool,
}

impl Default for Label {
    fn default() -> Self {
        Label {
            caption: String::new(),
            align: HAlign::Left,
            valign: VAlign::Top,
            word_wrap: false,
            transparent: false,
            accel: true,
            focus_control: None,
            own_color: false,
            clickable: false,
        }
    }
}

/// A push button, optionally with a picture (the name of an image of `crate::images`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Button {
    pub caption: String,
    /// Enter presses it.
    pub default: bool,
    /// Escape presses it.
    pub cancel: bool,
    pub dialog_result: DialogResult,
    /// A picture next to the caption (name of a registered image).
    pub glyph: Option<String>,
    /// For a button that changes its caption: how wide it is with each. `Control::set_caption`
    /// gives it that width; with a caption not named here it keeps the one it has.
    pub widths: Vec<(String, i32)>,
}

/// A check box.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CheckBox {
    pub caption: String,
    pub state: CheckState,
    /// Clicks cycle through the grayed state too.
    pub allow_grayed: bool,
    /// The caption left of the box.
    pub left_text: bool,
    /// The caption wraps onto several lines.
    pub multiline: bool,
}

impl CheckBox {
    pub fn checked(&self) -> bool {
        self.state == CheckState::Checked
    }
}

/// A radio button.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RadioButton {
    pub caption: String,
    pub checked: bool,
    pub left_text: bool,
    pub multiline: bool,
}

/// An edge of a panel. One sunken outside is drawn as a plain frame, that of a combo box, with
/// or without a raised one inside, which only takes its room (`theme::panel`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Edge {
    #[default]
    None,
    Sunken,
    Raised,
}

/// A panel: a container with optional 3D edges and caption.
#[derive(Debug, Clone, PartialEq)]
pub struct Panel {
    pub caption: String,
    pub outer_edge: Edge,
    pub inner_edge: Edge,
    pub edge_width: i32,
    pub border_width: i32,
    /// A sunken client edge.
    pub single_border: bool,
    /// Shows its parent's background instead of its own colour.
    pub inherit_background: bool,
    /// Never paints itself (a container for controls drawn over it).
    pub no_paint: bool,
    /// Size changes are reported.
    pub resize_events: bool,
    /// As high as the dock inside it, at least 4 px (Paxon's channel bar panel follows its
    /// wrapping bar, `ResizeDock2Resize`); it grows and shrinks upwards.
    pub fit_dock: bool,
}

impl Default for Panel {
    fn default() -> Self {
        Panel {
            caption: String::new(),
            outer_edge: Edge::Raised,
            inner_edge: Edge::None,
            edge_width: 1,
            border_width: 0,
            single_border: false,
            inherit_background: true,
            no_paint: false,
            resize_events: false,
            fit_dock: false,
        }
    }
}

/// A group box: a frame with a caption.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupBox {
    pub caption: String,
    pub inherit_background: bool,
}

impl Default for GroupBox {
    fn default() -> Self {
        GroupBox { caption: String::new(), inherit_background: true }
    }
}

/// Pages with tabs.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tabs {
    /// The name of the page shown.
    pub active_page: String,
    /// Tab height; 0: from the font.
    pub tab_height: i32,
    pub tab_width: i32,
    /// No tabs are drawn; the program switches the pages.
    pub hidden: bool,
    /// The tabs are at the bottom.
    pub bottom: bool,
}

/// A page of [`Tabs`].
#[derive(Debug, Clone, PartialEq)]
pub struct TabPage {
    pub caption: String,
    /// The page has a tab.
    pub tab_visible: bool,
    pub image_index: Option<usize>,
}

impl Default for TabPage {
    fn default() -> Self {
        TabPage { caption: String::new(), tab_visible: true, image_index: None }
    }
}

/// Pages without tabs, one shown at a time.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stack {
    pub page_index: usize,
}

/// Arrow buttons that step a number in the edit they belong to.
#[derive(Debug, Clone, PartialEq)]
pub struct UpDown {
    /// The edit showing the number.
    pub buddy: Option<String>,
    pub min: i64,
    pub max: i64,
    pub position: i64,
    pub increment: i64,
    /// Thousands separators in the edit.
    pub thousands: bool,
}

impl Default for UpDown {
    fn default() -> Self {
        UpDown { buddy: None, min: 0, max: 100, position: 0, increment: 1, thousands: true }
    }
}

/// A picture set by the program.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Image {
    pub center: bool,
    pub stretch: bool,
    pub clickable: bool,
    /// The picture the program loaded (drawn centred and transparent).
    pub picture: Option<std::sync::Arc<crate::images::Picture>>,
}

/// The shape of a [`Kind::Line`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LineShape {
    #[default]
    Box,
    Frame,
    Top,
    Bottom,
    Left,
    Right,
    Spacer,
}

/// An etched line or box.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Line {
    pub shape: LineShape,
    pub raised: bool,
}

/// A filled rectangle with a frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shape {
    pub fill: Option<Rgb>,
    pub pen: Rgb,
    pub pen_width: i32,
}

/// A progress gauge with the percentage written in it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gauge {
    pub min: i64,
    pub max: i64,
    pub progress: i64,
    pub fore: Rgb,
    pub back: Rgb,
    pub border: bool,
    pub show_text: bool,
}

/// A terminal console: a grid of characters in the console font.
#[derive(Debug, Clone)]
pub struct Console {
    /// The size of an empty one.
    pub cols: usize,
    pub rows: usize,
    /// The text, filled at run time; empty if `None`.
    pub buffer: Option<Box<crate::console::Buffer>>,
    /// The program's hints show over it (`Context::set_console_hints`).
    pub hints: bool,
    /// Text typed while it has the focus goes to the form's shown input line, which takes the
    /// focus, so that typing never ends up in the console.
    pub typing_to_input: bool,
    /// Screen readers read out what is written into it while its window has the focus.
    pub read_out: bool,
}

impl Console {
    /// An empty console of `cols` × `rows` without text.
    pub fn new(cols: usize, rows: usize) -> Console {
        Console { cols, rows, buffer: None, hints: false, typing_to_input: false, read_out: false }
    }
}

impl Default for Console {
    fn default() -> Self {
        Console::new(80, 25)
    }
}

/// What a control is, with its own properties and state.
#[derive(Debug, Clone)]
pub enum Kind {
    Window(Window),
    Label(Label),
    Button(Button),
    /// A button showing a colour (the control's colour).
    ColorButton,
    CheckBox(CheckBox),
    RadioButton(RadioButton),
    GroupBox(GroupBox),
    Panel(Panel),
    Edit(Edit),
    ComboBox(Box<ComboBox>),
    ListBox(ListBox),
    ListView(ListView),
    Tabs(Tabs),
    TabPage(TabPage),
    Stack(Stack),
    /// A page of a [`Kind::Stack`].
    StackPage,
    UpDown(UpDown),
    Image(Image),
    Line(Line),
    Shape(Shape),
    Gauge(Gauge),
    Chart(Chart),
    Plot(Plot),
    Console(Console),
    /// The input line of a channel, with its text and state.
    InputLine(Box<crate::inputline::InputLine>),
    /// Toolbars and menu bars in rows.
    Dock(Vec<Toolbar>),
    StatusBar(Vec<Pane>),
}

/// The classes of controls ([`Kind::class`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Class {
    /// Drawn by its parent before the others; takes no input.
    Graphic,
    /// Clicked by the mouse, Space and access keys; takes the focus.
    Clickable,
    /// Has an input model of its own (`interact::dispatch`): takes mouse, keys and typed text.
    Model,
    /// Toolbars and menu bars: the menus have their input.
    Bars,
    /// Changes its page by mouse and keys; takes the focus.
    Tabs,
    /// Holds or shows others; takes no focus.
    Area,
}

impl Kind {
    /// What the control is to input and painting: the one place that says it of every kind, so
    /// that none is forgotten.
    pub(crate) fn class(&self) -> Class {
        match self {
            Kind::Label(_)
            | Kind::Line(_)
            | Kind::Image(_)
            | Kind::Shape(_)
            | Kind::Gauge(_)
            | Kind::Chart(_)
            | Kind::Plot(_) => Class::Graphic,
            Kind::Button(_) | Kind::ColorButton | Kind::CheckBox(_) | Kind::RadioButton(_) => {
                Class::Clickable
            }
            Kind::Edit(_)
            | Kind::InputLine(_)
            | Kind::ComboBox(_)
            | Kind::ListBox(_)
            | Kind::ListView(_)
            | Kind::Console(_) => Class::Model,
            Kind::Dock(_) => Class::Bars,
            Kind::Tabs(_) => Class::Tabs,
            Kind::Window(_)
            | Kind::GroupBox(_)
            | Kind::Panel(_)
            | Kind::TabPage(_)
            | Kind::Stack(_)
            | Kind::StackPage
            | Kind::UpDown(_)
            | Kind::StatusBar(_) => Class::Area,
        }
    }

    /// Kinds that are drawn by their parent before its other children (no own window in the
    /// classic sense: they never take the focus).
    pub fn is_graphic(&self) -> bool {
        self.class() == Class::Graphic
    }

    /// The kind's name, for messages.
    pub fn type_name(&self) -> &'static str {
        match self {
            Kind::Window(_) => "Window",
            Kind::Label(_) => "Label",
            Kind::Button(_) => "Button",
            Kind::ColorButton => "ColorButton",
            Kind::CheckBox(_) => "CheckBox",
            Kind::RadioButton(_) => "RadioButton",
            Kind::GroupBox(_) => "GroupBox",
            Kind::Panel(_) => "Panel",
            Kind::Edit(_) => "Edit",
            Kind::ComboBox(_) => "ComboBox",
            Kind::ListBox(_) => "ListBox",
            Kind::ListView(_) => "ListView",
            Kind::Tabs(_) => "Tabs",
            Kind::TabPage(_) => "TabPage",
            Kind::Stack(_) => "Stack",
            Kind::StackPage => "StackPage",
            Kind::UpDown(_) => "UpDown",
            Kind::Image(_) => "Image",
            Kind::Line(_) => "Line",
            Kind::Shape(_) => "Shape",
            Kind::Gauge(_) => "Gauge",
            Kind::Chart(_) => "Chart",
            Kind::Plot(_) => "Plot",
            Kind::Console(_) => "Console",
            Kind::InputLine(_) => "InputLine",
            Kind::Dock(_) => "Dock",
            Kind::StatusBar(_) => "StatusBar",
        }
    }

    /// The caption of kinds that have one.
    pub fn caption(&self) -> &str {
        match self {
            Kind::Window(w) => &w.caption,
            Kind::Label(l) => &l.caption,
            Kind::Button(b) => &b.caption,
            Kind::CheckBox(c) => &c.caption,
            Kind::RadioButton(r) => &r.caption,
            Kind::GroupBox(g) => &g.caption,
            Kind::Panel(p) => &p.caption,
            Kind::TabPage(p) => &p.caption,
            _ => "",
        }
    }

    /// Sets the caption of kinds that have one.
    pub fn set_caption(&mut self, text: &str) {
        let s = match self {
            Kind::Window(w) => &mut w.caption,
            Kind::Label(l) => &mut l.caption,
            Kind::Button(b) => &mut b.caption,
            Kind::CheckBox(c) => &mut c.caption,
            Kind::RadioButton(r) => &mut r.caption,
            Kind::GroupBox(g) => &mut g.caption,
            Kind::Panel(p) => &mut p.caption,
            Kind::TabPage(p) => &mut p.caption,
            _ => return,
        };
        *s = text.to_string();
    }
}

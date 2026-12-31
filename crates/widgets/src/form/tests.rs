use super::paint::gauge_percent;
use super::*;

#[test]
fn gauge_percent_stays_within_0_and_100() {
    let gauge = |min, max, progress| widget::Gauge {
        min,
        max,
        progress,
        fore: color::HIGHLIGHT,
        back: color::WINDOW,
        border: true,
        show_text: true,
    };
    assert_eq!(gauge_percent(&gauge(0, 200, 50)), 25);
    assert_eq!(gauge_percent(&gauge(10, 110, 110)), 100);
    // beyond the limits
    assert_eq!(gauge_percent(&gauge(0, 100, 150)), 100);
    assert_eq!(gauge_percent(&gauge(0, 100, -5)), 0);
    // numbers whose difference or hundredfold does not fit an i64 (file sizes are the
    // program's, not ours)
    assert_eq!(gauge_percent(&gauge(0, i64::MAX, i64::MAX / 2)), 49);
    assert_eq!(gauge_percent(&gauge(i64::MIN, i64::MAX, 0)), 50);
    assert_eq!(gauge_percent(&gauge(5, 5, 5)), 0);
}

/// A panel holding a control anchored to no side, which stays centred.
fn centred() -> Control {
    let mut p = Control::new("P", Kind::Panel(widget::Panel::default()), Rect::new(0, 0, 100, 60));
    p.child("C", Kind::Panel(widget::Panel::default()), Rect::new(40, 20, 20, 20), |c| {
        c.anchors = Anchors { left: false, top: false, right: false, bottom: false };
    });
    p
}

#[test]
fn centre_anchors_lose_no_pixels() {
    let fonts = Fonts::new(None, &[]);
    let at = |p: &Control| (p.children[0].rect.x, p.children[0].rect.y);
    // 100 steps of a pixel move it as far as one step of 100 pixels
    let mut once = centred();
    once.set_size(200, 160, &fonts);
    assert_eq!(at(&once), (90, 70));
    let mut steps = centred();
    for i in 1..=100 {
        steps.set_size(100 + i, 60 + i, &fonts);
    }
    assert_eq!(at(&steps), at(&once));
    // and back again
    for i in (0..100).rev() {
        steps.set_size(100 + i, 60 + i, &fonts);
    }
    assert_eq!(at(&steps), (40, 20));
    // smaller in odd steps, then the way back in one
    let mut odd = centred();
    for w in [97, 94, 91] {
        odd.set_size(w, 60, &fonts);
    }
    odd.set_size(100, 60, &fonts);
    assert_eq!(at(&odd), (40, 20));
}

/// Three texts with a line above each share the height, however it is reached.
#[test]
fn a_height_is_shared() {
    let fonts = Fonts::new(None, &[]);
    let kind = || Kind::Panel(widget::Panel::default());
    let mut p = Control::new("P", kind(), Rect::new(0, 0, 100, 90));
    for n in 0..3 {
        p.child("L", kind(), Rect::new(0, 30 * n, 100, 10), |c| c.share = Some(Share::new(n, 3)));
        p.child("T", kind(), Rect::new(0, 30 * n + 10, 100, 20), |c| {
            c.share = Some(Share::new(n, 3));
            c.anchors = Anchors::ALL;
        });
    }
    let at = |p: &Control| -> Vec<(i32, i32)> {
        p.children.iter().map(|c| (c.rect.y, c.rect.h)).collect()
    };
    let small = at(&p);
    let mut once = p.clone();
    once.set_size(100, 190, &fonts);
    assert_eq!(at(&once), [(0, 10), (10, 53), (63, 10), (73, 53), (126, 10), (136, 54)]);
    for h in (91..=190).chain((90..190).rev()) {
        p.set_size(100, h, &fonts);
        if h == 190 {
            assert_eq!(at(&p), at(&once));
        }
    }
    assert_eq!(at(&p), small);
    assert_eq!(p.children[1].rect.w, 100);
}

/// The top line of a group box does not go through a check box that stands on it as its caption.
#[test]
fn a_group_ends_its_line_at_a_check_box() {
    let fonts = Fonts::new(None, &[]);
    let mut group =
        Control::new("G", Kind::GroupBox(widget::GroupBox::default()), Rect::new(0, 0, 200, 60));
    let bare = group.render_as(&fonts, false);
    let line = (0..20).find(|&y| bare.get(150, y) != bare.get(150, 30)).expect("a line");
    let check = widget::CheckBox { caption: "i i".into(), ..Default::default() };
    group.child("C", Kind::CheckBox(check), Rect::new(8, 0, 100, 16), |_| {});
    let with = group.render_as(&fonts, false);
    // between box and caption the background, behind the caption the line again
    assert_eq!(with.get(8 + 14, line), bare.get(150, 30));
    assert_eq!(with.get(150, line), bare.get(150, line));
    assert_eq!(with.get(4, line), bare.get(4, line));
}

/// A page squeezed to nothing in a window made small has its controls where they were once the
/// window is large again.
#[test]
fn a_page_squeezed_to_nothing_keeps_its_layout() {
    let fonts = Fonts::new(None, &[]);
    let mut t = Control::new("T", Kind::Tabs(widget::Tabs::default()), Rect::new(0, 0, 300, 200));
    t.child("P", Kind::TabPage(widget::TabPage::default()), Rect::default(), |p| {
        p.child("B", Kind::Button(widget::Button::default()), Rect::new(200, 140, 75, 23), |b| {
            b.anchors = Anchors { left: false, top: false, right: true, bottom: true }
        })
    });
    t.layout(&fonts);
    let before = t.find("B").unwrap().rect;
    for (w, h) in [(300, 10), (300, 36), (5, 200), (0, 0)] {
        t.set_size(w, h, &fonts);
        t.set_size(300, 200, &fonts);
        assert_eq!(t.find("B").unwrap().rect, before, "{w} × {h}");
    }
}

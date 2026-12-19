//! The images of the main window: the image lists (bars and menus, channel buttons, console
//! gutter), the symbol of each channel button, the image of the Stop action, the device
//! picture in the status bar and the display of the command bar.

use std::sync::Arc;

use config::ToolbarText;
use paxcore::{ConnStatus, DeviceStatus};
use widgets::glyph::Glyph;
use widgets::images::{ImageList, MASK_COLOR};
use widgets::{Control, Fonts};

use super::ui;
use paxon::forms::main::id as main_win;
use paxon::forms::stations::id as stations_win;

/// The image lists of the main window from bitmaps: name, bitmap (the true-colour ones of
/// Paxon 3), the width of an image. The command bar's images are SVG (`TOOLBAR_SIZE`).
const LISTS: [(&str, &str, i32); 3] = [
    (main_win::GUTTER_IMAGES, "Console-high.bmp", 8),
    (main_win::CHANNEL_IMAGES, "ChannelState-high.bmp", 10),
    // the symbols of the station database's callsign list
    (stations_win::STATION_TYPE_IMAGES, "StationDatabase.bmp", 12),
];

/// The symbols of the channel buttons.
const IMAGE_FREE: i64 = 0;
const IMAGE_CONNECTED: i64 = 1;
const IMAGE_RECEIVED: i64 = 2;

/// The Stop action's image: a protocol can be cancelled, or not.
const IMAGE_STOP: i64 = 9;
const IMAGE_STOP_DISABLED: i64 = 10;

/// The image lists from the built-in bitmaps, registered with `fonts`. Without this the forms
/// show no images, as in `--render`.
pub fn image_list_init(fonts: &Fonts) {
    fonts.update_assets(|assets| {
        for (name, file, width) in LISTS {
            let list = crate::resources::image(file)
                .and_then(|b| ImageList::from_bmp(b, width, MASK_COLOR));
            assets.set_list(name, list);
        }
        let svg = crate::resources::toolbar_svg();
        let toolbar = ImageList::from_svg(TOOLBAR_SIZE, TOOLBAR_SIZE, &svg);
        assets.set_list(main_win::TOOLBAR_IMAGES, toolbar);
    });
}

/// The logical size of the command bar's and menus' images (`resources/toolbar`, drawn
/// for the display scale).
const TOOLBAR_SIZE: i32 = 16;

/// Whether the forms drawn with `fonts` show images ([`image_list_init`] ran).
pub fn shown(fonts: &Fonts) -> bool {
    fonts.assets().list(main_win::CHANNEL_IMAGES).is_some()
}

/// The picture of the device state: `DeviceStatus2` if a device is not ready, else
/// `DeviceStatus1`.
fn device_picture(not_ready: bool) -> Option<Arc<Glyph>> {
    let name = if not_ready { "DeviceStatus2.bmp" } else { "DeviceStatus1.bmp" };
    crate::resources::image(name).and_then(Glyph::from_bmp).map(Arc::new)
}

/// A JPEG picture of the resources put into the picture control `image` of a form; only where
/// the program shows images (not in `--render`).
pub fn load_picture(fonts: &Fonts, form: &mut Control, image: &str, file: &str) {
    if !shown(fonts) {
        return;
    }
    let picture = crate::resources::image(file).and_then(Glyph::from_jpeg).map(Arc::new);
    if let Some(c) = form.find_mut(image) {
        c.ui.picture = picture;
    }
}

/// What the images show besides the forms' properties.
#[derive(Debug, Default)]
pub struct State {
    /// The program shows images ([`shown`] of its fonts, taken when the start is done).
    pub shown: bool,
    /// A device is not ready; the picture changes only when it does,
    /// so there is none while all devices are ready from the start.
    devices_not_ready: bool,
}

impl State {
    /// The device picture of the status bar, after a device's state
    /// changed (`not_ready`: one is not ready).
    pub fn devices_ready(&mut self, root: &mut Control, not_ready: bool) {
        if not_ready == self.devices_not_ready || !self.shown {
            return;
        }
        self.devices_not_ready = not_ready;
        if let Some(c) = root.find_mut(main_win::DEVICE_IMAGE) {
            c.ui.picture = device_picture(not_ready);
        }
    }
}

/// The symbol of a channel button: `unread`, something came while it was not the active one.
pub fn channel_image(unread: bool, status: ConnStatus, active: bool) -> i64 {
    if status != ConnStatus::Connected && !unread {
        IMAGE_FREE
    } else if !unread || active {
        IMAGE_CONNECTED
    } else {
        IMAGE_RECEIVED
    }
}

/// Sets the symbol of a channel button.
pub fn set_button_image(root: &mut Control, button: &str, image: i64) {
    let image = usize::try_from(image).ok();
    root.for_each_item_mut(&mut |b| {
        if b.name == button {
            b.image_index = image;
        }
    });
}

/// The Stop action's image for the active channel.
pub fn stop_image(root: &mut Control, can_cancel: bool) {
    let image = if can_cancel { IMAGE_STOP } else { IMAGE_STOP_DISABLED };
    ui::set_action_image(root, main_win::STOP, usize::try_from(image).ok());
}

/// The command bar without text, with text right or below the images. The dock takes the
/// height of its rows at the next layout.
pub fn toolbar_text(root: &mut Control, t: ToolbarText) {
    let Some(bar) = root.bar_mut(main_win::TOOLBAR) else { return };
    bar.image_over_text = t == ToolbarText::Bottom;
    for item in &mut bar.items {
        item.image_and_text = t != ToolbarText::None;
    }
}

impl super::App {
    /// The symbols of the channel buttons and, once there are devices, the device picture
    /// (whether one is not ready).
    pub(super) fn update_images(&mut self, root: &mut Control) {
        self.update_channel_images(root);
        if !self.model.ports.states.is_empty() {
            let not_ready =
                self.model.ports.states.values().any(|s| s.status != DeviceStatus::Ready);
            self.images.devices_ready(root, not_ready);
        }
    }

    /// The symbols of the channel buttons.
    pub(super) fn update_channel_images(&self, root: &mut Control) {
        if self.images.shown {
            self.model.show_channel_images(root);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_lists_are_built_in() {
        let fonts = Fonts::new(None, &[]);
        assert!(!shown(&fonts));
        image_list_init(&fonts);
        let assets = fonts.assets();
        let bar = assets.list(main_win::TOOLBAR_IMAGES).unwrap();
        assert_eq!((bar.width, bar.height), (16, 16));
        assert!(bar.get(IMAGE_STOP_DISABLED).is_some());
        // every SVG read; the cells 7 and 8 are empty, as in the bitmap of Paxon 3
        let svg = bar.vector.as_ref().expect("the command bar's images are SVG");
        assert_eq!(svg.count(), 21);
        for i in 0..svg.count() {
            assert_eq!(svg.raster(i, 32, 32).is_some(), !matches!(i, 7 | 8), "image {i}");
        }
        let channels = assets.list(main_win::CHANNEL_IMAGES).unwrap();
        assert_eq!((channels.width, channels.height, channels.count()), (10, 13, 3));
        let gutter = assets.list(main_win::GUTTER_IMAGES).unwrap();
        assert_eq!((gutter.width, gutter.height), (8, 9));
        assert!(shown(&fonts));
        for d in [false, true] {
            let p = device_picture(d).unwrap();
            assert_eq!((p.width, p.height), (13, 13));
        }
        fonts.update_assets(|a| {
            for (name, ..) in LISTS {
                a.set_list(name, None);
            }
        });
        assert!(!shown(&fonts));
    }

    #[test]
    fn channel_symbols() {
        assert_eq!(channel_image(false, ConnStatus::Disconnected, false), IMAGE_FREE);
        assert_eq!(channel_image(false, ConnStatus::Connected, false), IMAGE_CONNECTED);
        // something came while another channel is active: marked until activated
        assert_eq!(channel_image(true, ConnStatus::Connected, false), IMAGE_RECEIVED);
        assert_eq!(channel_image(true, ConnStatus::Disconnected, false), IMAGE_RECEIVED);
        assert_eq!(channel_image(true, ConnStatus::Connected, true), IMAGE_CONNECTED);
    }
}

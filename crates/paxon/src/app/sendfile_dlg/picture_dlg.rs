//! A picture made smaller before it is sent: from a file of the send dialog or from the
//! clipboard, with a preview. The file itself stays as it is; what is sent is kept in memory.

use std::sync::Arc;

use i18n::form::send_file_picture as t;
use image::RgbImage;
use widgets::Rgb;
use widgets::glyph::Glyph;

use super::*;
use crate::controls;
use crate::forms::send_file_picture::{self as form, id as picture};
use crate::picture::{EDGES, MAX_QUALITY, MIN_QUALITY, Shrunk, open, shrink};

/// The longer edge and the quality.
type Wanted = (u32, u32);

/// What the thread of the dialog has done: read the picture (not asked for again) and made it
/// smaller.
struct Step {
    picture: Arc<RgbImage>,
    shrunk: Shrunk,
    wanted: Wanted,
}

pub(in crate::app) struct PictureDialog {
    /// The send dialog, and the item of its list (new for the clipboard's picture).
    owner: FormId,
    item: String,
    /// The picture once it is read.
    picture: Option<Arc<RgbImage>>,
    /// The thread at work.
    asked: Option<mpsc::Receiver<Result<Step, String>>>,
    /// What was made last, and with which settings.
    done: Option<(Wanted, Shrunk)>,
    failed: bool,
}

impl PictureDialog {
    fn wanted(root: &Control) -> Wanted {
        let edge = controls::selected(root, picture::EDGE).and_then(|i| EDGES.get(i).copied());
        let (min, max) = (MIN_QUALITY.into(), MAX_QUALITY.into());
        let quality = controls::read_number(root, picture::QUALITY, 60, min, max);
        (edge.unwrap_or(EDGES[3]), quality as u32)
    }

    /// Makes the picture with the settings of the dialog, unless it is so or a thread is at
    /// work (then once that is done).
    fn make(&mut self, root: &mut Control, wake: &paxcore::Waker) {
        let wanted = Self::wanted(root);
        let current = self.done.as_ref().is_some_and(|(w, _)| *w == wanted);
        ui::set_enabled(root, picture::OK, current);
        if current || self.failed || self.asked.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let (known, path, wake) = (self.picture.clone(), PathBuf::from(&self.item), wake.clone());
        let started = std::thread::Builder::new().name("picture".into()).spawn(move || {
            let made = known.map_or_else(|| open(&path).map(Arc::new), Ok).and_then(|picture| {
                let shrunk = shrink(&picture, wanted.0, wanted.1, form::PREVIEW)?;
                Ok(Step { picture, shrunk, wanted })
            });
            let _ = tx.send(made);
            wake();
        });
        if started.is_ok() {
            self.asked = Some(rx);
        }
    }
}

impl Dialog for PictureDialog {
    fn event(&mut self, app: &mut App, _: &Forms, cx: &mut Context, event: &Event) -> Flow {
        match event {
            Event::Click(n) if n == picture::OK => {
                let Some(((edge, quality), s)) = self.done.take() else { return Flow::Continue };
                let keep = &mut app.config.run.history.sending;
                (keep.picture_edge, keep.picture_quality) = (edge, quality);
                app.picture_made(cx, self, s.data);
                return Flow::Close(DialogResult::Ok);
            }
            Event::Exit(n) if n == picture::QUALITY => {
                let q = Self::wanted(cx.root()).1.to_string();
                ui::set_text(cx.root(), picture::QUALITY, &q);
            }
            Event::Change(_) => self.make(cx.root(), &app.wake),
            _ => {}
        }
        Flow::Continue
    }
}

/// The preview as the form shows it.
fn glyph(p: &RgbImage) -> Glyph {
    let pixels = p.pixels().map(|p| Some(Rgb::new(p.0[0], p.0[1], p.0[2]))).collect();
    Glyph { width: p.width() as i32, height: p.height() as i32, pixels }
}

impl App {
    /// The dialog for the picture `item` of the send dialog `owner`; `pasted`: the clipboard's.
    pub(super) fn open_picture(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        owner: FormId,
        item: String,
        pasted: Option<Arc<RgbImage>>,
    ) {
        let Ok(mut root) = forms.live_form(picture::FORM, None, cx.fonts()) else { return };
        let last = &self.config.run.history.sending;
        let names: Vec<String> = EDGES.iter().map(|e| tr!(t::PIXELS, e)).collect();
        let index = EDGES.iter().position(|&e| e == last.picture_edge).unwrap_or(3);
        controls::set_items(&mut root, picture::EDGE, &names, Some(index));
        ui::set_text(&mut root, picture::QUALITY, &last.picture_quality.to_string());
        ui::set_caption(&mut root, picture::ORIGINAL, &sendfile::file_name(Path::new(&item)));
        ui::set_caption(&mut root, picture::RESULT, tr!(t::WORKING));
        let mut d =
            PictureDialog { owner, item, picture: pasted, asked: None, done: None, failed: false };
        d.make(&mut root, &self.wake);
        self.dialogs.show_modal(cx, root, d);
    }

    /// The thread of the picture dialog has done its work (`AppEvent::Wake`).
    pub(in crate::app) fn picture_answered(&mut self, cx: &mut Context) {
        let Some((id, d)) = self.dialogs.find_mut::<PictureDialog>() else { return };
        let answer = match d.asked.as_ref().map(mpsc::Receiver::try_recv) {
            None | Some(Err(mpsc::TryRecvError::Empty)) => return,
            Some(Ok(a)) => a,
            Some(Err(mpsc::TryRecvError::Disconnected)) => Err(String::new()),
        };
        d.asked = None;
        let owner = d.owner;
        let made = match answer {
            Ok(step) => {
                let (w, h) = step.picture.dimensions();
                d.picture = Some(step.picture);
                let s = &step.shrunk;
                let shown = (w, h, s.width, s.height, s.data.len() as u64, glyph(&s.preview));
                d.done = Some((step.wanted, step.shrunk));
                Ok(shown)
            }
            Err(e) => {
                d.failed = true;
                Err(e)
            }
        };
        let name = sendfile::file_name(Path::new(&d.item));
        let channel = self.dialogs.get_mut::<SendDialog>(owner).map(|s| s.channel);
        let result = match &made {
            Ok((_, _, w, h, size, _)) => {
                let time = self.size_text(channel.unwrap_or(0), *size, *size, false);
                tr!(t::RESULT, w, h, time)
            }
            Err(e) => tr!(t::FAILED, e),
        };
        let Some(root) = cx.get(id) else { return };
        ui::set_caption(root, picture::RESULT, &result);
        if let Ok((w, h, .., glyph)) = made {
            ui::set_caption(root, picture::ORIGINAL, &tr!(t::ORIGINAL, name, w, h));
            if let Some(Kind::Image(i)) = root.find_mut(picture::PREVIEW).map(|c| &mut c.kind) {
                i.picture = Some(Arc::new(glyph.into()));
            }
        }
        // the settings may have changed meanwhile
        if let Some((_, d)) = self.dialogs.find_mut::<PictureDialog>() {
            d.make(root, &self.wake);
        }
    }

    /// The send dialog sends `data` for the picture.
    fn picture_made(&mut self, cx: &mut Context, p: &PictureDialog, data: Vec<u8>) {
        let Some(d) = self.dialogs.get_mut::<SendDialog>(p.owner) else { return };
        let Some(root) = cx.get(p.owner) else { return };
        let name = Path::new(&p.item).with_extension("jpg");
        let made = MadeFile {
            name: sendfile::file_name(&name),
            data: data.into(),
            pasted: p.picture.clone().filter(|_| {
                // (a file is read again)
                d.made
                    .get(&p.item)
                    .map_or(!Path::new(&p.item).is_absolute(), |m| m.pasted.is_some())
            }),
        };
        d.add_files(root, vec![PathBuf::from(&p.item)]);
        d.made.insert(p.item.clone(), made);
        // (with its size)
        d.update_files(root);
        let channel = d.channel;
        self.update_send_dialogs(cx, channel);
    }
}

//! Dragging from other programs onto the windows on Windows: an OLE `IDropTarget` per window
//! (`RegisterDragDrop`). It takes files (`CF_HDROP`) and text (`CF_UNICODETEXT`, `CF_TEXT`)
//! and reports where the mouse is while dragging, which winit's own drop handling does not.
//!
//! The target's methods run on the thread of the windows (OLE's apartment) while its messages
//! are dispatched; they only queue what happened (`take_events`) and wake the event loop. The
//! answer to the source (copy or nothing) is the one the program gave for the last position
//! (`set_accepted`); OLE asks again at every move and periodically while the mouse rests.
//!
//! The program is a drag source too: `drag_text` drags text out (`DragTextU`), offered as
//! `CF_UNICODETEXT` and `CF_TEXT`, to be copied only. While it runs, the event loop waits in
//! `DoDragDrop`; over its own windows the targets then ask the caller's judge at once instead
//! of answering from the last position.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::ffi::c_void;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

type HResult = i32;
const S_OK: HResult = 0;
const E_NOINTERFACE: HResult = 0x8000_4002_u32 as i32;
const E_POINTER: HResult = 0x8000_4003_u32 as i32;
const E_NOTIMPL: HResult = 0x8000_4001_u32 as i32;
const E_OUTOFMEMORY: HResult = 0x8007_000E_u32 as i32;
const DV_E_FORMATETC: HResult = 0x8004_0064_u32 as i32;
const OLE_E_ADVISENOTSUPPORTED: HResult = 0x8004_0003_u32 as i32;
const DATA_S_SAMEFORMATETC: HResult = 0x0004_0130;
const DRAGDROP_S_DROP: HResult = 0x0004_0100;
const DRAGDROP_S_CANCEL: HResult = 0x0004_0101;
const DRAGDROP_S_USEDEFAULTCURSORS: HResult = 0x0004_0102;
const MK_LBUTTON: u32 = 1;
const DATADIR_GET: u32 = 1;
const GMEM_MOVEABLE: u32 = 2;

const DROPEFFECT_NONE: u32 = 0;
const DROPEFFECT_COPY: u32 = 1;

const CF_TEXT: u16 = 1;
const CF_UNICODETEXT: u16 = 13;
const CF_HDROP: u16 = 15;
const DVASPECT_CONTENT: u32 = 1;
const TYMED_HGLOBAL: u32 = 1;

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
struct Guid {
    d1: u32,
    d2: u16,
    d3: u16,
    d4: [u8; 8],
}

const IID_IUNKNOWN: Guid = Guid { d1: 0, d2: 0, d3: 0, d4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46] };
const IID_IDROPTARGET: Guid = Guid { d1: 0x122, d2: 0, d3: 0, d4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46] };
const IID_IDATAOBJECT: Guid = Guid { d1: 0x10E, d2: 0, d3: 0, d4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46] };
const IID_IDROPSOURCE: Guid = Guid { d1: 0x121, d2: 0, d3: 0, d4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46] };

#[repr(C)]
#[derive(Clone, Copy)]
struct PointL {
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FormatEtc {
    cf_format: u16,
    ptd: *mut c_void,
    aspect: u32,
    lindex: i32,
    tymed: u32,
}

#[repr(C)]
struct StgMedium {
    tymed: u32,
    handle: *mut c_void,
    unk_for_release: *mut c_void,
}

/// The part of `IDataObject` used here.
#[repr(C)]
struct DataObjectVtbl {
    query_interface: usize,
    add_ref: usize,
    release: usize,
    get_data:
        unsafe extern "system" fn(*mut DataObject, *const FormatEtc, *mut StgMedium) -> HResult,
    get_data_here: usize,
    query_get_data: unsafe extern "system" fn(*mut DataObject, *const FormatEtc) -> HResult,
}

#[repr(C)]
struct DataObject {
    vtbl: *const DataObjectVtbl,
}

#[repr(C)]
struct TargetVtbl {
    query_interface:
        unsafe extern "system" fn(*mut Target, *const Guid, *mut *mut c_void) -> HResult,
    add_ref: unsafe extern "system" fn(*mut Target) -> u32,
    release: unsafe extern "system" fn(*mut Target) -> u32,
    drag_enter:
        unsafe extern "system" fn(*mut Target, *mut DataObject, u32, PointL, *mut u32) -> HResult,
    drag_over: unsafe extern "system" fn(*mut Target, u32, PointL, *mut u32) -> HResult,
    drag_leave: unsafe extern "system" fn(*mut Target) -> HResult,
    drop: unsafe extern "system" fn(*mut Target, *mut DataObject, u32, PointL, *mut u32) -> HResult,
}

/// The `IDropTarget` of one window.
#[repr(C)]
struct Target {
    vtbl: *const TargetVtbl,
    refs: Cell<u32>,
    hwnd: isize,
    /// The data dragged has files or text.
    usable: Cell<bool>,
    /// The data dragged has text.
    text: Cell<bool>,
}

static VTBL: TargetVtbl = TargetVtbl {
    query_interface,
    add_ref,
    release,
    drag_enter,
    drag_over,
    drag_leave,
    drop: drop_data,
};

#[link(name = "ole32")]
unsafe extern "system" {
    fn OleInitialize(reserved: *mut c_void) -> HResult;
    fn RegisterDragDrop(hwnd: isize, target: *mut Target) -> HResult;
    fn RevokeDragDrop(hwnd: isize) -> HResult;
    fn ReleaseStgMedium(medium: *mut StgMedium);
    fn DoDragDrop(
        data: *mut c_void,
        source: *mut c_void,
        ok_effects: u32,
        effect: *mut u32,
    ) -> HResult;
}

#[link(name = "shell32")]
unsafe extern "system" {
    fn DragQueryFileW(drop: *mut c_void, file: u32, name: *mut u16, len: u32) -> u32;
    fn SHCreateStdEnumFmtEtc(n: u32, formats: *const FormatEtc, out: *mut *mut c_void) -> HResult;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GlobalLock(mem: *mut c_void) -> *mut c_void;
    fn GlobalUnlock(mem: *mut c_void) -> i32;
    fn GlobalSize(mem: *mut c_void) -> usize;
    fn GlobalAlloc(flags: u32, bytes: usize) -> *mut c_void;
    fn GlobalFree(mem: *mut c_void) -> *mut c_void;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn ScreenToClient(hwnd: isize, p: *mut PointL) -> i32;
}

/// What happened during a drag over a window; positions in physical pixels of its client
/// area.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DragEvent {
    /// Something usable is dragged over (`x`, `y`); `text`: it has text.
    Over { x: i32, y: i32, text: bool },
    /// The drag has left the window or was cancelled.
    Leave,
    /// Something was dropped at (`x`, `y`): its files (none if it has none) and its text.
    Dropped { x: i32, y: i32, files: Vec<PathBuf>, text: Option<String> },
}

/// What the program's own drag asks of the program while `drag_text` runs: on the thread of
/// the windows, inside `DoDragDrop`, while the event loop waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragCall {
    /// Over the window (`HWND`) at a point in physical pixels of its client area, the data
    /// with text or not: whether the window takes a drop there (`IDropTarget.DragOver`).
    Over { hwnd: isize, x: i32, y: i32, text: bool },
    /// The drag has left the window (`IDropTarget.DragLeave`).
    Left { hwnd: isize },
    /// After every move over any window (`IDropSource.GiveFeedback`): the time to draw what
    /// has changed meanwhile.
    Feedback,
}

/// Answers the program's own drag (`DragCall`); the answer counts for `DragCall::Over`.
pub type Judge<'a> = dyn FnMut(DragCall) -> bool + 'a;

thread_local! {
    static EVENTS: RefCell<VecDeque<(isize, DragEvent)>> = const { RefCell::new(VecDeque::new()) };
    static ACCEPTED: Cell<bool> = const { Cell::new(false) };
    static WAKE: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
    /// The judge of the program's own drag while `drag_text` runs.
    static JUDGE: Cell<Option<*mut Judge<'static>>> = const { Cell::new(None) };
}

/// The judge's answer during the program's own drag; `None` outside one.
fn judged(call: DragCall) -> Option<bool> {
    let judge = JUDGE.with(Cell::get)?;
    // SAFETY: `drag_text` sets the judge for the time of its `DoDragDrop`, which calls the
    // targets and the source (and so this) on this thread; nothing else uses it meanwhile
    Some(unsafe { (*judge)(call) })
}

/// What wakes the event loop when something was queued.
pub fn set_waker(wake: impl Fn() + 'static) {
    WAKE.with(|w| *w.borrow_mut() = Some(Box::new(wake)));
}

/// The events since the last call, with the window (`HWND`) of each.
pub fn take_events() -> Vec<(isize, DragEvent)> {
    EVENTS.with(|e| e.borrow_mut().drain(..).collect())
}

/// Whether the program takes a drop at the last position reported (`DROPEFFECT_COPY`).
pub fn set_accepted(on: bool) {
    ACCEPTED.with(|a| a.set(on));
}

fn push(hwnd: isize, e: DragEvent) {
    EVENTS.with(|q| q.borrow_mut().push_back((hwnd, e)));
    WAKE.with(|w| {
        if let Some(w) = w.borrow().as_ref() {
            w();
        }
    });
}

fn client(hwnd: isize, pt: PointL) -> (i32, i32) {
    let mut p = pt;
    // SAFETY: a valid out pointer; the window is the target's
    unsafe { ScreenToClient(hwnd, &mut p) };
    (p.x, p.y)
}

/// The effect for the source: copy if the program takes it and the source allows it.
fn effect(allowed: u32, accepted: bool) -> u32 {
    if accepted && allowed & DROPEFFECT_COPY != 0 { DROPEFFECT_COPY } else { DROPEFFECT_NONE }
}

unsafe extern "system" fn query_interface(
    this: *mut Target,
    iid: *const Guid,
    out: *mut *mut c_void,
) -> HResult {
    if out.is_null() || iid.is_null() {
        return E_POINTER;
    }
    // SAFETY: OLE passes valid pointers
    unsafe {
        if *iid == IID_IUNKNOWN || *iid == IID_IDROPTARGET {
            add_ref(this);
            *out = this.cast();
            S_OK
        } else {
            *out = std::ptr::null_mut();
            E_NOINTERFACE
        }
    }
}

unsafe extern "system" fn add_ref(this: *mut Target) -> u32 {
    // SAFETY: `this` is a live target (its count is above zero)
    let t = unsafe { &*this };
    t.refs.set(t.refs.get() + 1);
    t.refs.get()
}

unsafe extern "system" fn release(this: *mut Target) -> u32 {
    // SAFETY: `this` is a live target made by `register` with `Box::into_raw`
    unsafe {
        let n = (*this).refs.get() - 1;
        (*this).refs.set(n);
        if n == 0 {
            drop(Box::from_raw(this));
        }
        n
    }
}

/// Whether `data` offers `format` in global memory.
fn offers(data: *mut DataObject, format: u16) -> bool {
    let f = FormatEtc {
        cf_format: format,
        ptd: std::ptr::null_mut(),
        aspect: DVASPECT_CONTENT,
        lindex: -1,
        tymed: TYMED_HGLOBAL,
    };
    // SAFETY: `data` is the IDataObject OLE passed for this call
    unsafe { ((*(*data).vtbl).query_get_data)(data, &f) == S_OK }
}

/// Reads `format` of `data` with `read` over its locked global memory.
fn read<T>(data: *mut DataObject, format: u16, read: impl FnOnce(*mut c_void) -> T) -> Option<T> {
    let f = FormatEtc {
        cf_format: format,
        ptd: std::ptr::null_mut(),
        aspect: DVASPECT_CONTENT,
        lindex: -1,
        tymed: TYMED_HGLOBAL,
    };
    let mut m =
        StgMedium { tymed: 0, handle: std::ptr::null_mut(), unk_for_release: std::ptr::null_mut() };
    // SAFETY: `data` is the IDataObject OLE passed for this call; the medium is released
    unsafe {
        if ((*(*data).vtbl).get_data)(data, &f, &mut m) != S_OK {
            return None;
        }
        let out = (m.tymed == TYMED_HGLOBAL && !m.handle.is_null()).then(|| read(m.handle));
        ReleaseStgMedium(&mut m);
        out
    }
}

fn files(data: *mut DataObject) -> Option<Vec<PathBuf>> {
    read(data, CF_HDROP, |h| {
        // SAFETY: `h` is an HDROP; each name is read into a buffer of its length
        unsafe {
            let n = DragQueryFileW(h, u32::MAX, std::ptr::null_mut(), 0);
            (0..n)
                .filter_map(|i| {
                    let len = DragQueryFileW(h, i, std::ptr::null_mut(), 0);
                    let mut buf = vec![0u16; len as usize + 1];
                    let got = DragQueryFileW(h, i, buf.as_mut_ptr(), len + 1) as usize;
                    (got > 0).then(|| PathBuf::from(std::ffi::OsString::from_wide(&buf[..got])))
                })
                .collect()
        }
    })
    .filter(|f: &Vec<PathBuf>| !f.is_empty())
}

/// The text of global memory up to its first NUL; `wide`: UTF-16, else code page 1252.
fn global_text(h: *mut c_void, wide: bool) -> String {
    // SAFETY: `h` is a global memory handle of `size` bytes, locked while it is read
    unsafe {
        let size = GlobalSize(h);
        let p = GlobalLock(h);
        if p.is_null() {
            return String::new();
        }
        let text = if wide {
            let units = std::slice::from_raw_parts(p.cast::<u16>(), size / 2);
            let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
            String::from_utf16_lossy(&units[..end])
        } else {
            let bytes = std::slice::from_raw_parts(p.cast::<u8>(), size);
            let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
            encoding_rs::WINDOWS_1252.decode_without_bom_handling(&bytes[..end]).0.into_owned()
        };
        GlobalUnlock(h);
        text
    }
}

fn text(data: *mut DataObject) -> Option<String> {
    read(data, CF_UNICODETEXT, |h| global_text(h, true))
        .or_else(|| read(data, CF_TEXT, |h| global_text(h, false)))
        .filter(|t| !t.is_empty())
}

unsafe extern "system" fn drag_enter(
    this: *mut Target,
    data: *mut DataObject,
    _keys: u32,
    pt: PointL,
    effect_out: *mut u32,
) -> HResult {
    if effect_out.is_null() || data.is_null() {
        return E_POINTER;
    }
    // SAFETY: OLE passes valid pointers; `this` is live
    unsafe {
        let t = &*this;
        let text = offers(data, CF_UNICODETEXT) || offers(data, CF_TEXT);
        let usable = text || offers(data, CF_HDROP);
        t.usable.set(usable);
        t.text.set(text);
        set_accepted(false);
        let allowed = *effect_out;
        *effect_out = DROPEFFECT_NONE;
        if usable {
            let (x, y) = client(t.hwnd, pt);
            match judged(DragCall::Over { hwnd: t.hwnd, x, y, text }) {
                Some(on) => *effect_out = effect(allowed, on),
                None => push(t.hwnd, DragEvent::Over { x, y, text }),
            }
        }
    }
    S_OK
}

unsafe extern "system" fn drag_over(
    this: *mut Target,
    _keys: u32,
    pt: PointL,
    effect_out: *mut u32,
) -> HResult {
    if effect_out.is_null() {
        return E_POINTER;
    }
    // SAFETY: OLE passes valid pointers; `this` is live
    unsafe {
        let t = &*this;
        if !t.usable.get() {
            *effect_out = DROPEFFECT_NONE;
            return S_OK;
        }
        let (x, y) = client(t.hwnd, pt);
        let text = t.text.get();
        match judged(DragCall::Over { hwnd: t.hwnd, x, y, text }) {
            Some(on) => *effect_out = effect(*effect_out, on),
            None => {
                *effect_out = effect(*effect_out, ACCEPTED.with(Cell::get));
                push(t.hwnd, DragEvent::Over { x, y, text });
            }
        }
    }
    S_OK
}

unsafe extern "system" fn drag_leave(this: *mut Target) -> HResult {
    // SAFETY: `this` is live
    let t = unsafe { &*this };
    // the program's own drag: answered at once, else afterwards as an event
    if t.usable.replace(false) && judged(DragCall::Left { hwnd: t.hwnd }).is_none() {
        push(t.hwnd, DragEvent::Leave);
    }
    set_accepted(false);
    S_OK
}

unsafe extern "system" fn drop_data(
    this: *mut Target,
    data: *mut DataObject,
    _keys: u32,
    pt: PointL,
    effect_out: *mut u32,
) -> HResult {
    if effect_out.is_null() || data.is_null() {
        return E_POINTER;
    }
    // SAFETY: OLE passes valid pointers; `this` is live
    unsafe {
        let t = &*this;
        t.usable.set(false);
        let (x, y) = client(t.hwnd, pt);
        // the files and the text: the program decides by the place which it takes
        let (files, text) = (files(data).unwrap_or_default(), text(data));
        let event = (!files.is_empty() || text.is_some()).then_some(DragEvent::Dropped {
            x,
            y,
            files,
            text,
        });
        // only ever copied, never moved: the source keeps its text
        *effect_out = if event.is_some() { effect(*effect_out, true) } else { DROPEFFECT_NONE };
        match event {
            Some(e) => push(t.hwnd, e),
            None => push(t.hwnd, DragEvent::Leave),
        }
    }
    set_accepted(false);
    S_OK
}

/// The drop target of a window while it exists; revoked when dropped (before the window is
/// destroyed).
pub struct Registration {
    hwnd: isize,
    target: *mut Target,
}

impl Drop for Registration {
    fn drop(&mut self) {
        // SAFETY: the window still exists; the target holds our reference
        unsafe {
            RevokeDragDrop(self.hwnd);
            release(self.target);
        }
    }
}

/// Makes `hwnd` a drop target (on the thread of the window). None if OLE refuses.
pub fn register(hwnd: isize) -> Option<Registration> {
    // SAFETY: OleInitialize may be called more than once on a thread (counted)
    let init = unsafe { OleInitialize(std::ptr::null_mut()) };
    if init < 0 {
        return None;
    }
    let target = Box::into_raw(Box::new(Target {
        vtbl: &VTBL,
        refs: Cell::new(1),
        hwnd,
        usable: Cell::new(false),
        text: Cell::new(false),
    }));
    // SAFETY: a valid window of this thread and a live target
    if unsafe { RegisterDragDrop(hwnd, target) } < 0 {
        // SAFETY: our reference, the only one
        unsafe { release(target) };
        return None;
    }
    Some(Registration { hwnd, target })
}

/// A COM object of the program's own drag: its vtable, reference count and data.
#[repr(C)]
struct Com<V: 'static, T> {
    vtbl: &'static V,
    refs: Cell<u32>,
    data: T,
}

/// The interface a vtable stands for.
trait Interface {
    const IID: Guid;
}

impl<V: Interface, T> Com<V, T> {
    /// A new object with one reference (the caller's).
    fn create(vtbl: &'static V, data: T) -> *mut Self {
        Box::into_raw(Box::new(Com { vtbl, refs: Cell::new(1), data }))
    }
}

unsafe extern "system" fn com_query<V: Interface, T>(
    this: *mut Com<V, T>,
    iid: *const Guid,
    out: *mut *mut c_void,
) -> HResult {
    if out.is_null() || iid.is_null() {
        return E_POINTER;
    }
    // SAFETY: OLE passes valid pointers; `this` is live
    unsafe {
        if *iid == IID_IUNKNOWN || *iid == V::IID {
            com_add_ref(this);
            *out = this.cast();
            S_OK
        } else {
            *out = std::ptr::null_mut();
            E_NOINTERFACE
        }
    }
}

unsafe extern "system" fn com_add_ref<V, T>(this: *mut Com<V, T>) -> u32 {
    // SAFETY: `this` is live (its count is above zero)
    let o = unsafe { &*this };
    o.refs.set(o.refs.get() + 1);
    o.refs.get()
}

unsafe extern "system" fn com_release<V, T>(this: *mut Com<V, T>) -> u32 {
    // SAFETY: `this` is live, made by `Com::create` with `Box::into_raw`
    unsafe {
        let n = (*this).refs.get() - 1;
        (*this).refs.set(n);
        if n == 0 {
            drop(Box::from_raw(this));
        }
        n
    }
}

/// The text dragged: UTF-16 and code page 1252, each with its NUL.
struct DragData {
    wide: Vec<u16>,
    ansi: Vec<u8>,
}

impl DragData {
    fn new(text: &str) -> DragData {
        let wide = text.encode_utf16().chain([0]).collect();
        let ansi = text.chars().map(ansi_byte).chain([0]).collect();
        DragData { wide, ansi }
    }

    /// The bytes of `format`, if it is one of the data's.
    fn bytes(&self, f: &FormatEtc) -> Option<&[u8]> {
        if f.aspect != DVASPECT_CONTENT || f.tymed & TYMED_HGLOBAL == 0 {
            return None;
        }
        match f.cf_format {
            // SAFETY: the u16 units viewed as their bytes
            CF_UNICODETEXT => Some(unsafe {
                std::slice::from_raw_parts(self.wide.as_ptr().cast(), self.wide.len() * 2)
            }),
            CF_TEXT => Some(&self.ansi),
            _ => None,
        }
    }
}

/// A character in code page 1252, '?' where it has none.
fn ansi_byte(c: char) -> u8 {
    let mut buf = [0; 4];
    let (bytes, _, unmappable) = encoding_rs::WINDOWS_1252.encode(c.encode_utf8(&mut buf));
    if unmappable || bytes.len() != 1 { b'?' } else { bytes[0] }
}

/// The formats offered, Unicode first.
const DRAG_FORMATS: [FormatEtc; 2] = [
    FormatEtc {
        cf_format: CF_UNICODETEXT,
        ptd: std::ptr::null_mut(),
        aspect: DVASPECT_CONTENT,
        lindex: -1,
        tymed: TYMED_HGLOBAL,
    },
    FormatEtc {
        cf_format: CF_TEXT,
        ptd: std::ptr::null_mut(),
        aspect: DVASPECT_CONTENT,
        lindex: -1,
        tymed: TYMED_HGLOBAL,
    },
];

type SourceData = Com<SourceDataVtbl, DragData>;

/// `IDataObject` of the text dragged.
#[repr(C)]
struct SourceDataVtbl {
    query_interface:
        unsafe extern "system" fn(*mut SourceData, *const Guid, *mut *mut c_void) -> HResult,
    add_ref: unsafe extern "system" fn(*mut SourceData) -> u32,
    release: unsafe extern "system" fn(*mut SourceData) -> u32,
    get_data:
        unsafe extern "system" fn(*mut SourceData, *const FormatEtc, *mut StgMedium) -> HResult,
    get_data_here:
        unsafe extern "system" fn(*mut SourceData, *const FormatEtc, *mut StgMedium) -> HResult,
    query_get_data: unsafe extern "system" fn(*mut SourceData, *const FormatEtc) -> HResult,
    get_canonical_format_etc:
        unsafe extern "system" fn(*mut SourceData, *const FormatEtc, *mut FormatEtc) -> HResult,
    set_data: unsafe extern "system" fn(
        *mut SourceData,
        *const FormatEtc,
        *mut StgMedium,
        i32,
    ) -> HResult,
    enum_format_etc: unsafe extern "system" fn(*mut SourceData, u32, *mut *mut c_void) -> HResult,
    d_advise: unsafe extern "system" fn(
        *mut SourceData,
        *const FormatEtc,
        u32,
        *mut c_void,
        *mut u32,
    ) -> HResult,
    d_unadvise: unsafe extern "system" fn(*mut SourceData, u32) -> HResult,
    enum_d_advise: unsafe extern "system" fn(*mut SourceData, *mut *mut c_void) -> HResult,
}

impl Interface for SourceDataVtbl {
    const IID: Guid = IID_IDATAOBJECT;
}

static SOURCE_DATA_VTBL: SourceDataVtbl = SourceDataVtbl {
    query_interface: com_query,
    add_ref: com_add_ref,
    release: com_release,
    get_data: data_get,
    get_data_here: data_get_here,
    query_get_data: data_query,
    get_canonical_format_etc: data_canonical,
    set_data: data_set,
    enum_format_etc: data_enum,
    d_advise: data_advise,
    d_unadvise: data_unadvise,
    enum_d_advise: data_enum_advise,
};

/// The data in new global memory, for the receiver (it frees it with `ReleaseStgMedium`).
unsafe extern "system" fn data_get(
    this: *mut SourceData,
    format: *const FormatEtc,
    medium: *mut StgMedium,
) -> HResult {
    if format.is_null() || medium.is_null() {
        return E_POINTER;
    }
    // SAFETY: OLE passes valid pointers; `this` is live; the memory is `bytes.len()` long
    unsafe {
        *medium = StgMedium {
            tymed: 0,
            handle: std::ptr::null_mut(),
            unk_for_release: std::ptr::null_mut(),
        };
        let Some(bytes) = (*this).data.bytes(&*format) else { return DV_E_FORMATETC };
        let h = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
        if h.is_null() {
            return E_OUTOFMEMORY;
        }
        let p = GlobalLock(h);
        if p.is_null() {
            GlobalFree(h);
            return E_OUTOFMEMORY;
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), p.cast::<u8>(), bytes.len());
        GlobalUnlock(h);
        (*medium).tymed = TYMED_HGLOBAL;
        (*medium).handle = h;
    }
    S_OK
}

unsafe extern "system" fn data_get_here(
    _: *mut SourceData,
    _: *const FormatEtc,
    _: *mut StgMedium,
) -> HResult {
    E_NOTIMPL
}

unsafe extern "system" fn data_query(this: *mut SourceData, format: *const FormatEtc) -> HResult {
    if format.is_null() {
        return E_POINTER;
    }
    // SAFETY: OLE passes a valid pointer; `this` is live
    let ok = unsafe { (*this).data.bytes(&*format).is_some() };
    if ok { S_OK } else { DV_E_FORMATETC }
}

unsafe extern "system" fn data_canonical(
    _: *mut SourceData,
    format: *const FormatEtc,
    out: *mut FormatEtc,
) -> HResult {
    if format.is_null() || out.is_null() {
        return E_POINTER;
    }
    // SAFETY: OLE passes valid pointers
    unsafe {
        *out = *format;
        (*out).ptd = std::ptr::null_mut();
    }
    DATA_S_SAMEFORMATETC
}

unsafe extern "system" fn data_set(
    _: *mut SourceData,
    _: *const FormatEtc,
    _: *mut StgMedium,
    _: i32,
) -> HResult {
    E_NOTIMPL
}

unsafe extern "system" fn data_enum(
    _: *mut SourceData,
    direction: u32,
    out: *mut *mut c_void,
) -> HResult {
    if out.is_null() {
        return E_POINTER;
    }
    // SAFETY: a valid out pointer; the shell copies the formats
    unsafe {
        *out = std::ptr::null_mut();
        if direction != DATADIR_GET {
            return E_NOTIMPL;
        }
        SHCreateStdEnumFmtEtc(DRAG_FORMATS.len() as u32, DRAG_FORMATS.as_ptr(), out)
    }
}

unsafe extern "system" fn data_advise(
    _: *mut SourceData,
    _: *const FormatEtc,
    _: u32,
    _: *mut c_void,
    connection: *mut u32,
) -> HResult {
    if !connection.is_null() {
        // SAFETY: a valid out pointer
        unsafe { *connection = 0 };
    }
    OLE_E_ADVISENOTSUPPORTED
}

unsafe extern "system" fn data_unadvise(_: *mut SourceData, _: u32) -> HResult {
    OLE_E_ADVISENOTSUPPORTED
}

unsafe extern "system" fn data_enum_advise(_: *mut SourceData, out: *mut *mut c_void) -> HResult {
    if !out.is_null() {
        // SAFETY: a valid out pointer
        unsafe { *out = std::ptr::null_mut() };
    }
    OLE_E_ADVISENOTSUPPORTED
}

type DropSource = Com<DropSourceVtbl, ()>;

/// `IDropSource` of the program's own drag.
#[repr(C)]
struct DropSourceVtbl {
    query_interface:
        unsafe extern "system" fn(*mut DropSource, *const Guid, *mut *mut c_void) -> HResult,
    add_ref: unsafe extern "system" fn(*mut DropSource) -> u32,
    release: unsafe extern "system" fn(*mut DropSource) -> u32,
    query_continue_drag: unsafe extern "system" fn(*mut DropSource, i32, u32) -> HResult,
    give_feedback: unsafe extern "system" fn(*mut DropSource, u32) -> HResult,
}

impl Interface for DropSourceVtbl {
    const IID: Guid = IID_IDROPSOURCE;
}

static DROP_SOURCE_VTBL: DropSourceVtbl = DropSourceVtbl {
    query_interface: com_query,
    add_ref: com_add_ref,
    release: com_release,
    query_continue_drag: source_continue,
    give_feedback: source_feedback,
};

/// What the drag does next: Escape cancels it, releasing the left button drops.
fn continue_drag(escape: bool, keys: u32) -> HResult {
    if escape {
        DRAGDROP_S_CANCEL
    } else if keys & MK_LBUTTON == 0 {
        DRAGDROP_S_DROP
    } else {
        S_OK
    }
}

unsafe extern "system" fn source_continue(_: *mut DropSource, escape: i32, keys: u32) -> HResult {
    continue_drag(escape != 0, keys)
}

unsafe extern "system" fn source_feedback(_: *mut DropSource, _: u32) -> HResult {
    judged(DragCall::Feedback);
    DRAGDROP_S_USEDEFAULTCURSORS
}

/// Drags `text` out of the program (only to be copied) and returns after the drop or the
/// cancellation; whether it was dropped somewhere that took it. Over the program's own windows
/// `judge` decides at once whether a drop is taken and hears when the drag leaves them (their
/// drops arrive as events afterwards); after every move it may draw (`DragCall`).
pub fn drag_text(text: &str, judge: &mut Judge<'_>) -> bool {
    // SAFETY: OleInitialize may be called more than once on a thread (counted)
    if unsafe { OleInitialize(std::ptr::null_mut()) } < 0 {
        return false;
    }
    let data = SourceData::create(&SOURCE_DATA_VTBL, DragData::new(text));
    let source = DropSource::create(&DROP_SOURCE_VTBL, ());
    let judge: *mut Judge<'_> = judge;
    // SAFETY: only the lifetime is changed; the judge is used only until DoDragDrop returns,
    // and is taken away again before this function returns
    let judge: *mut Judge<'static> = unsafe { std::mem::transmute(judge) };
    let before = JUDGE.with(|j| j.replace(Some(judge)));
    let mut chosen = DROPEFFECT_NONE;
    // SAFETY: live objects with one reference each (ours), released after
    let result = unsafe { DoDragDrop(data.cast(), source.cast(), DROPEFFECT_COPY, &mut chosen) };
    JUDGE.with(|j| j.set(before));
    // SAFETY: our references; a target may keep its own to the data
    unsafe {
        com_release(data);
        com_release(source);
    }
    result == DRAGDROP_S_DROP && chosen != DROPEFFECT_NONE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dragged_text_in_both_formats() {
        let d = DragData::new("Grüße €ж");
        let f = |cf: u16| FormatEtc { cf_format: cf, ..DRAG_FORMATS[0] };
        let wide: Vec<u16> = "Grüße €ж\0".encode_utf16().collect();
        let wide_bytes: Vec<u8> = wide.iter().flat_map(|u| u.to_le_bytes()).collect();
        assert_eq!(d.bytes(&f(CF_UNICODETEXT)), Some(&wide_bytes[..]));
        assert_eq!(d.bytes(&f(CF_TEXT)), Some(&b"Gr\xfc\xdfe \x80?\0"[..]));
        assert_eq!(d.bytes(&f(CF_HDROP)), None);
        assert_eq!(d.bytes(&FormatEtc { tymed: 4, ..f(CF_TEXT) }), None);
    }

    #[test]
    fn the_drag_drops_on_release_and_ends_on_escape() {
        assert_eq!(continue_drag(false, MK_LBUTTON), S_OK);
        assert_eq!(continue_drag(false, 0), DRAGDROP_S_DROP);
        assert_eq!(continue_drag(true, MK_LBUTTON), DRAGDROP_S_CANCEL);
    }

    #[test]
    fn the_data_object_answers_as_idataobject() {
        let data = SourceData::create(&SOURCE_DATA_VTBL, DragData::new("73"));
        // SAFETY: a live object; the medium is released as a receiver does
        unsafe {
            let mut out = std::ptr::null_mut();
            assert_eq!(com_query(data, &IID_IDATAOBJECT, &mut out), S_OK);
            assert_eq!(com_query(data, &IID_IDROPTARGET, &mut out), E_NOINTERFACE);
            assert_eq!(data_query(data, &DRAG_FORMATS[1]), S_OK);
            let mut m = StgMedium {
                tymed: 0,
                handle: std::ptr::null_mut(),
                unk_for_release: std::ptr::null_mut(),
            };
            assert_eq!(data_get(data, &DRAG_FORMATS[0], &mut m), S_OK);
            assert_eq!(global_text(m.handle, true), "73");
            ReleaseStgMedium(&mut m);
            assert_eq!(com_release(data), 1);
            assert_eq!(com_release(data), 0);
        }
    }

    #[test]
    fn copy_only_where_accepted_and_allowed() {
        assert_eq!(effect(DROPEFFECT_COPY | 2, true), DROPEFFECT_COPY);
        assert_eq!(effect(2, true), DROPEFFECT_NONE);
        assert_eq!(effect(DROPEFFECT_COPY, false), DROPEFFECT_NONE);
    }

    #[test]
    fn events_are_queued_and_taken() {
        let woken = std::rc::Rc::new(Cell::new(0));
        let w = woken.clone();
        set_waker(move || w.set(w.get() + 1));
        let over = DragEvent::Over { x: 1, y: 2, text: true };
        let text = DragEvent::Dropped { x: 1, y: 2, files: Vec::new(), text: Some("73".into()) };
        push(7, over.clone());
        push(7, text.clone());
        assert_eq!(woken.get(), 2);
        assert_eq!(take_events(), vec![(7, over), (7, text)]);
        assert!(take_events().is_empty());
    }
}

//! The few Windows API pieces the window uses, declared by hand (no crates).

#![allow(clippy::upper_case_acronyms, non_snake_case, dead_code)]

use std::ffi::c_void;

pub type HWND = isize;
pub type WPARAM = usize;
pub type LPARAM = isize;
pub type LRESULT = isize;

#[repr(C)]
pub struct WNDCLASSEXW {
    pub cb_size: u32,
    pub style: u32,
    pub wnd_proc: extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
    pub cls_extra: i32,
    pub wnd_extra: i32,
    pub instance: isize,
    pub icon: isize,
    pub cursor: isize,
    pub background: isize,
    pub menu_name: *const u16,
    pub class_name: *const u16,
    pub icon_small: isize,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct POINT {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct RECT {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
#[derive(Default)]
pub struct MSG {
    pub hwnd: HWND,
    pub message: u32,
    pub wparam: WPARAM,
    pub lparam: LPARAM,
    pub time: u32,
    pub pt: POINT,
    pub private: u32,
}

#[repr(C)]
pub struct ACCEL {
    pub virt: u8,
    pub key: u16,
    pub cmd: u16,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct CHARRANGE {
    pub min: i32,
    pub max: i32,
}

#[repr(C)]
pub struct CHARFORMATW {
    pub cb_size: u32,
    pub mask: u32,
    pub effects: u32,
    pub height: i32,
    pub offset: i32,
    pub color: u32,
    pub charset: u8,
    pub pitch_family: u8,
    pub face: [u16; 32],
}

#[repr(C)]
pub struct GETTEXTEX {
    pub cb: u32,
    pub flags: u32,
    pub codepage: u32,
    pub default_char: *const u8,
    pub used_default: *mut i32,
}

#[repr(C)]
pub struct GETTEXTLENGTHEX {
    pub flags: u32,
    pub codepage: u32,
}

#[repr(C)]
pub struct OPENFILENAMEW {
    pub struct_size: u32,
    pub owner: HWND,
    pub instance: isize,
    pub filter: *const u16,
    pub custom_filter: *mut u16,
    pub max_cust_filter: u32,
    pub filter_index: u32,
    pub file: *mut u16,
    pub max_file: u32,
    pub file_title: *mut u16,
    pub max_file_title: u32,
    pub initial_dir: *const u16,
    pub title: *const u16,
    pub flags: u32,
    pub file_offset: u16,
    pub file_extension: u16,
    pub def_ext: *const u16,
    pub cust_data: LPARAM,
    pub hook: *const c_void,
    pub template_name: *const u16,
    pub reserved_p: *mut c_void,
    pub reserved: u32,
    pub flags_ex: u32,
}

#[repr(C)]
pub struct ACTCTXW {
    pub cb_size: u32,
    pub flags: u32,
    pub source: *const u16,
    pub processor_architecture: u16,
    pub lang_id: u16,
    pub assembly_directory: *const u16,
    pub resource_name: *const u16,
    pub application_name: *const u16,
    pub module: isize,
}

#[repr(C)]
pub struct GUID {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

#[repr(C)]
pub struct INITCOMMONCONTROLSEX {
    pub size: u32,
    pub icc: u32,
}

#[repr(C)]
pub struct NMHDR {
    pub hwnd_from: HWND,
    pub id_from: usize,
    pub code: u32,
}

#[repr(C)]
pub struct NMLISTVIEW {
    pub hdr: NMHDR,
    pub item: i32,
    pub sub_item: i32,
    pub new_state: u32,
    pub old_state: u32,
    pub changed: u32,
    pub action: POINT,
    pub lparam: LPARAM,
}

#[repr(C)]
pub struct LVCOLUMNW {
    pub mask: u32,
    pub fmt: i32,
    pub cx: i32,
    pub text: *const u16,
    pub text_max: i32,
    pub sub_item: i32,
    pub image: i32,
    pub order: i32,
    pub cx_min: i32,
    pub cx_default: i32,
    pub cx_ideal: i32,
}

#[repr(C)]
pub struct LVITEMW {
    pub mask: u32,
    pub item: i32,
    pub sub_item: i32,
    pub state: u32,
    pub state_mask: u32,
    pub text: *const u16,
    pub text_max: i32,
    pub image: i32,
    pub lparam: LPARAM,
    pub indent: i32,
    pub group_id: i32,
    pub columns: u32,
    pub pu_columns: *mut u32,
    pub col_fmt: *mut i32,
    pub group: i32,
}

#[repr(C)]
pub struct TCITEMW {
    pub mask: u32,
    pub state: u32,
    pub state_mask: u32,
    pub text: *const u16,
    pub text_max: i32,
    pub image: i32,
    pub lparam: LPARAM,
}

#[link(name = "user32")]
extern "system" {
    pub fn RegisterClassExW(wc: *const WNDCLASSEXW) -> u16;
    pub fn CreateWindowExW(ex: u32, class: *const u16, title: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: HWND, menu: isize, inst: isize, param: *mut c_void) -> HWND;
    pub fn DefWindowProcW(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT;
    pub fn GetMessageW(msg: *mut MSG, h: HWND, min: u32, max: u32) -> i32;
    pub fn TranslateMessage(msg: *const MSG) -> i32;
    pub fn DispatchMessageW(msg: *const MSG) -> LRESULT;
    pub fn TranslateAcceleratorW(h: HWND, acc: isize, msg: *mut MSG) -> i32;
    pub fn CreateAcceleratorTableW(a: *const ACCEL, n: i32) -> isize;
    pub fn PostQuitMessage(code: i32);
    pub fn SendMessageW(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT;
    pub fn MoveWindow(h: HWND, x: i32, y: i32, w: i32, hh: i32, repaint: i32) -> i32;
    pub fn SetWindowTextW(h: HWND, s: *const u16) -> i32;
    pub fn GetWindowTextW(h: HWND, s: *mut u16, n: i32) -> i32;
    pub fn GetWindowTextLengthW(h: HWND) -> i32;
    pub fn MessageBoxW(h: HWND, text: *const u16, caption: *const u16, t: u32) -> i32;
    pub fn CreateMenu() -> isize;
    pub fn CreatePopupMenu() -> isize;
    pub fn AppendMenuW(m: isize, flags: u32, id: usize, s: *const u16) -> i32;
    pub fn LoadCursorW(inst: isize, name: *const u16) -> isize;
    pub fn LoadIconW(inst: isize, name: *const u16) -> isize;
    pub fn DestroyWindow(h: HWND) -> i32;
    pub fn SetFocus(h: HWND) -> HWND;
    pub fn GetFocus() -> HWND;
    pub fn ShowWindow(h: HWND, cmd: i32) -> i32;
    pub fn EnableWindow(h: HWND, enable: i32) -> i32;
    pub fn UpdateWindow(h: HWND) -> i32;
    pub fn SetProcessDPIAware() -> i32;
    pub fn GetDC(h: HWND) -> isize;
    pub fn ReleaseDC(h: HWND, dc: isize) -> i32;
    pub fn GetClientRect(h: HWND, r: *mut RECT) -> i32;
    pub fn InvalidateRect(h: HWND, r: *const RECT, erase: i32) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    pub fn GetModuleHandleW(name: *const u16) -> isize;
    pub fn LoadLibraryW(name: *const u16) -> isize;
    pub fn CreateActCtxW(a: *const ACTCTXW) -> isize;
    pub fn ActivateActCtx(h: isize, cookie: *mut usize) -> i32;
    pub fn GetSystemDirectoryW(buf: *mut u16, n: u32) -> u32;
    pub fn FreeConsole() -> i32;
    pub fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
}

#[link(name = "gdi32")]
extern "system" {
    pub fn CreateFontW(h: i32, w: i32, esc: i32, orient: i32, weight: i32, italic: u32, underline: u32, strike: u32, charset: u32, out_prec: u32, clip_prec: u32, quality: u32, pitch: u32, face: *const u16) -> isize;
    pub fn GetDeviceCaps(dc: isize, index: i32) -> i32;
}

#[link(name = "comdlg32")]
extern "system" {
    pub fn GetOpenFileNameW(o: *mut OPENFILENAMEW) -> i32;
    pub fn GetSaveFileNameW(o: *mut OPENFILENAMEW) -> i32;
}

#[link(name = "comctl32")]
extern "system" {
    pub fn InitCommonControlsEx(i: *const INITCOMMONCONTROLSEX) -> i32;
}

#[link(name = "winmm")]
extern "system" {
    pub fn PlaySoundW(sound: *const u16, module: isize, flags: u32) -> i32;
}

#[link(name = "ole32")]
extern "system" {
    pub fn OleInitialize(reserved: *mut c_void) -> i32;
}

// window styles
pub const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
pub const WS_CHILD: u32 = 0x4000_0000;
pub const WS_VISIBLE: u32 = 0x1000_0000;
pub const WS_CLIPSIBLINGS: u32 = 0x0400_0000;
pub const WS_VSCROLL: u32 = 0x0020_0000;
pub const WS_HSCROLL: u32 = 0x0010_0000;
pub const WS_TABSTOP: u32 = 0x0001_0000;
pub const WS_EX_CLIENTEDGE: u32 = 0x200;
pub const ES_MULTILINE: u32 = 0x4;
pub const ES_AUTOVSCROLL: u32 = 0x40;
pub const ES_AUTOHSCROLL: u32 = 0x80;
pub const ES_NOHIDESEL: u32 = 0x100;
pub const ES_READONLY: u32 = 0x800;
pub const ES_WANTRETURN: u32 = 0x1000;
pub const BS_AUTOCHECKBOX: u32 = 0x3;
pub const SS_CENTERIMAGE: u32 = 0x200;
pub const LVS_REPORT: u32 = 0x1;
pub const LVS_SINGLESEL: u32 = 0x4;
pub const LVS_SHOWSELALWAYS: u32 = 0x8;
pub const CW_USEDEFAULT: i32 = 0x8000_0000u32 as i32;
pub const SW_HIDE: i32 = 0;
pub const SW_SHOW: i32 = 5;

// messages
pub const WM_DESTROY: u32 = 0x2;
pub const WM_SIZE: u32 = 0x5;
pub const WM_SETFOCUS: u32 = 0x7;
pub const WM_SETREDRAW: u32 = 0xB;
pub const WM_CLOSE: u32 = 0x10;
pub const WM_SETFONT: u32 = 0x30;
pub const WM_NOTIFY: u32 = 0x4E;
pub const WM_COMMAND: u32 = 0x111;
pub const WM_CUT: u32 = 0x300;
pub const WM_COPY: u32 = 0x301;
pub const WM_PASTE: u32 = 0x302;
pub const WM_UNDO: u32 = 0x304;
pub const EM_SETSEL: u32 = 0xB1;
pub const EM_SCROLLCARET: u32 = 0xB7;
pub const EM_EMPTYUNDOBUFFER: u32 = 0xCD;
pub const EM_SETMARGINS: u32 = 0xD3;
pub const BM_GETCHECK: u32 = 0xF0;
pub const EM_EXGETSEL: u32 = 0x434;
pub const EM_EXLIMITTEXT: u32 = 0x435;
pub const EM_EXSETSEL: u32 = 0x437;
pub const EM_GETOLEINTERFACE: u32 = 0x43C;
pub const EM_PASTESPECIAL: u32 = 0x440;
pub const EM_SETCHARFORMAT: u32 = 0x444;
pub const EM_SETEVENTMASK: u32 = 0x445;
pub const EM_SETTARGETDEVICE: u32 = 0x448;
pub const EM_REDO: u32 = 0x454;
pub const EM_GETTEXTEX: u32 = 0x45E;
pub const EM_GETTEXTLENGTHEX: u32 = 0x45F;
pub const EM_GETSCROLLPOS: u32 = 0x4DD;
pub const EM_SETSCROLLPOS: u32 = 0x4DE;
pub const EN_CHANGE: usize = 0x300;
pub const ENM_CHANGE: isize = 0x1;
pub const SCF_SELECTION: usize = 0x1;
pub const SCF_ALL: usize = 0x4;
pub const CFM_BOLD: u32 = 0x1;
pub const CFM_ITALIC: u32 = 0x2;
pub const CFM_UNDERLINE: u32 = 0x4;
pub const CFM_STRIKEOUT: u32 = 0x8;
pub const CFM_FACE: u32 = 0x2000_0000;
pub const CFM_COLOR: u32 = 0x4000_0000;
pub const CFM_SIZE: u32 = 0x8000_0000;
pub const CFE_BOLD: u32 = 0x1;
pub const CFE_ITALIC: u32 = 0x2;
pub const CF_UNICODETEXT: usize = 13;

// list views and tabs
pub const LVM_DELETEALLITEMS: u32 = 0x1009;
pub const LVM_GETNEXTITEM: u32 = 0x100C;
pub const LVM_ENSUREVISIBLE: u32 = 0x1013;
pub const LVM_SETITEMSTATE: u32 = 0x102B;
pub const LVM_SETEXTENDEDLISTVIEWSTYLE: u32 = 0x1036;
pub const LVM_INSERTITEMW: u32 = 0x104D;
pub const LVM_INSERTCOLUMNW: u32 = 0x1061;
pub const LVM_SETITEMTEXTW: u32 = 0x1074;
pub const LVNI_SELECTED: isize = 0x2;
pub const LVIS_SELECTED: u32 = 0x2;
pub const LVIS_FOCUSED: u32 = 0x1;
pub const LVIF_TEXT: u32 = 0x1;
pub const LVIF_STATE: u32 = 0x8;
pub const LVCF_FMT: u32 = 0x1;
pub const LVCF_WIDTH: u32 = 0x2;
pub const LVCF_TEXT: u32 = 0x4;
pub const LVCFMT_RIGHT: i32 = 0x1;
pub const LVS_EX_GRIDLINES: isize = 0x1;
pub const LVS_EX_FULLROWSELECT: isize = 0x20;
pub const LVN_ITEMCHANGED: u32 = (-101i32) as u32;
pub const NM_DBLCLK: u32 = (-3i32) as u32;
pub const NM_SETFOCUS: u32 = (-7i32) as u32;
pub const TCM_GETCURSEL: u32 = 0x130B;
pub const TCM_SETCURSEL: u32 = 0x130C;
pub const TCM_INSERTITEMW: u32 = 0x133E;
pub const TCN_SELCHANGE: u32 = (-551i32) as u32;
pub const TCIF_TEXT: u32 = 0x1;
pub const ICC_LISTVIEW_CLASSES: u32 = 0x1;
pub const ICC_TAB_CLASSES: u32 = 0x8;

// menus, keys, boxes, dialogs, sound
pub const MF_STRING: u32 = 0x0;
pub const MF_POPUP: u32 = 0x10;
pub const MF_SEPARATOR: u32 = 0x800;
pub const FVIRTKEY: u8 = 1;
pub const FSHIFT: u8 = 4;
pub const FCONTROL: u8 = 8;
pub const MB_OK: u32 = 0x0;
pub const MB_YESNO: u32 = 0x4;
pub const MB_YESNOCANCEL: u32 = 0x3;
pub const MB_ICONQUESTION: u32 = 0x20;
pub const MB_ICONWARNING: u32 = 0x30;
pub const MB_ICONERROR: u32 = 0x10;
pub const MB_ICONINFORMATION: u32 = 0x40;
pub const IDYES: i32 = 6;
pub const IDNO: i32 = 7;
pub const OFN_OVERWRITEPROMPT: u32 = 0x2;
pub const OFN_NOCHANGEDIR: u32 = 0x8;
pub const OFN_PATHMUSTEXIST: u32 = 0x800;
pub const OFN_FILEMUSTEXIST: u32 = 0x1000;
pub const SND_ASYNC: u32 = 0x1;
pub const SND_NODEFAULT: u32 = 0x2;
pub const SND_MEMORY: u32 = 0x4;

pub fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub unsafe fn send(h: HWND, m: u32, wp: usize, lp: isize) -> isize {
    SendMessageW(h, m, wp, lp)
}

pub unsafe fn window_text(h: HWND) -> String {
    let n = GetWindowTextLengthW(h).max(0) as usize;
    let mut buf = vec![0u16; n + 1];
    let got = GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32).max(0) as usize;
    String::from_utf16_lossy(&buf[..got])
}

pub unsafe fn message(owner: HWND, text: &str, title: &str, kind: u32) -> i32 {
    MessageBoxW(owner, w(text).as_ptr(), w(title).as_ptr(), kind)
}

/// A file dialog. `filter` pairs are "label", "pattern"; `name` is the
/// suggested file name (saving); `dir` the folder to start in.
pub unsafe fn file_dialog(owner: HWND, save: bool, filter: &[(&str, &str)], ext: &str, name: Option<&str>, dir: Option<&std::path::Path>) -> Option<std::path::PathBuf> {
    let mut f = String::new();
    for (label, pat) in filter {
        f.push_str(label);
        f.push('\0');
        f.push_str(pat);
        f.push('\0');
    }
    f.push('\0');
    let filter_w: Vec<u16> = f.encode_utf16().collect();
    let mut file = vec![0u16; 1024];
    if let Some(name) = name {
        for (i, c) in name.encode_utf16().take(1000).enumerate() {
            file[i] = c;
        }
    }
    let dir_w = dir.map(|d| w(&d.to_string_lossy()));
    let ext_w = w(ext);
    let mut o = OPENFILENAMEW {
        struct_size: std::mem::size_of::<OPENFILENAMEW>() as u32,
        owner,
        instance: 0,
        filter: filter_w.as_ptr(),
        custom_filter: std::ptr::null_mut(),
        max_cust_filter: 0,
        filter_index: 1,
        file: file.as_mut_ptr(),
        max_file: file.len() as u32,
        file_title: std::ptr::null_mut(),
        max_file_title: 0,
        initial_dir: dir_w.as_ref().map(|d| d.as_ptr()).unwrap_or(std::ptr::null()),
        title: std::ptr::null(),
        flags: OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST | if save { OFN_OVERWRITEPROMPT } else { OFN_FILEMUSTEXIST },
        file_offset: 0,
        file_extension: 0,
        def_ext: ext_w.as_ptr(),
        cust_data: 0,
        hook: std::ptr::null(),
        template_name: std::ptr::null(),
        reserved_p: std::ptr::null_mut(),
        reserved: 0,
        flags_ex: 0,
    };
    let ok = if save { GetSaveFileNameW(&mut o) } else { GetOpenFileNameW(&mut o) };
    if ok == 0 {
        return None;
    }
    let n = file.iter().position(|&c| c == 0).unwrap_or(file.len());
    Some(std::path::PathBuf::from(String::from_utf16_lossy(&file[..n])))
}

//! ELCOMPILER's window, with two tabs:
//! - Compile: write or open a BASIC program (coloured as you type), compile
//!   it, see the result or the error, and choose where the ROM goes.
//! - Voice ROM: see, play and edit the prompts of a voice ROM.
//!
//! It uses only the controls Windows itself has (RichEdit, list views, a tab
//! strip), so it needs no other crates. `elcompiler` opens it when started
//! with no arguments; `elcompiler-gui` always opens it, without a console.

mod voice_tab;
mod win32;

use crate::highlight::{self, Kind};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use win32::*;

// command ids (menu items, buttons and keys share them)
const ID_NEW: u16 = 1;
const ID_OPEN: u16 = 2;
const ID_SAVE: u16 = 3;
const ID_SAVE_AS: u16 = 4;
const ID_EXIT: u16 = 5;
const ID_UNDO: u16 = 10;
const ID_REDO: u16 = 11;
const ID_CUT: u16 = 12;
const ID_COPY: u16 = 13;
const ID_PASTE: u16 = 14;
const ID_SELECT_ALL: u16 = 15;
const ID_COMPILE: u16 = 20;
const ID_LISTING: u16 = 21;
const ID_ROM_CHOOSE: u16 = 22;
const ID_ROM_EDIT: u16 = 23;
const ID_V94: u16 = 24;
const ID_STOCK: u16 = 25;
const ID_NO_STOCK: u16 = 26;
const ID_ABOUT: u16 = 30;
const ID_EDITOR: u16 = 100;
const ID_OUTPUT: u16 = 101;
const ID_TABS: u16 = 102;

/// Bytes of ROM a program may use: 6500h to DFFFh.
const ROOM: usize = 0xE000 - 0x6500;

const STARTER: &str = "' A new ELCOMPILER program. Press Compile (F5) to make its ROM.\r\n\r\nPRINT \"HELLO\"\r\n";

const TAB_COMPILE: usize = 0;
const TAB_VOICE: usize = 1;

#[derive(Default)]
struct App {
    main: HWND,
    tabs: HWND,
    tab: usize,
    dpi: i32,
    ui_font: isize,
    // the Compile tab
    edit: HWND,
    out: HWND,
    buttons: Vec<(HWND, i32)>,
    listing: HWND,
    rom_label: HWND,
    rom_edit: HWND,
    rom_choose: HWND,
    /// The user picked the ROM file (else it goes next to the .bas).
    rom_chosen: bool,
    /// The stock PCM 05.04.04 dump whose start-up code compiled ROMs begin with.
    stock: Option<PathBuf>,
    /// ITextDocument of the editor, for freezing and undo-free colouring.
    tom: usize,
    path: Option<PathBuf>,
    dirty: bool,
    /// The file had Windows line ends (CR LF); saved the same way.
    crlf: bool,
    /// The text as last coloured, to colour only the lines that changed.
    prev: Vec<u16>,
    // the Voice ROM tab
    voice: voice_tab::Voice,
}

thread_local! {
    static APP: RefCell<App> = RefCell::new(App::default());
    /// Set while the program changes a control's text itself.
    static BUSY: Cell<bool> = const { Cell::new(false) };
}

/// Short access to the window's state. Never call Windows inside `f`: it
/// could send a message back here while the state is borrowed.
fn app<R>(f: impl FnOnce(&mut App) -> R) -> R {
    APP.with(|a| f(&mut a.borrow_mut()))
}

fn busy() -> bool {
    BUSY.with(|b| b.get())
}

fn set_busy(v: bool) {
    BUSY.with(|b| b.set(v));
}

fn rgb(r: u32, g: u32, b: u32) -> u32 {
    r | (g << 8) | (b << 16)
}

fn scale(v: i32) -> i32 {
    v * app(|a| a.dpi.max(96)) / 96
}

/// A child control of the main window, with the usual font.
unsafe fn child(ex: u32, class: &str, text: &str, style: u32, id: u16) -> HWND {
    let (main, font) = app(|a| (a.main, a.ui_font));
    let h = CreateWindowExW(ex, w(class).as_ptr(), w(text).as_ptr(), WS_CHILD | WS_VISIBLE | style, 0, 0, 10, 10, main, id as isize, GetModuleHandleW(null()), null_mut());
    send(h, WM_SETFONT, font as usize, 1);
    h
}

// ---- colouring ----

fn format(kind: Option<Kind>) -> CHARFORMATW {
    let mut face = [0u16; 32];
    for (i, c) in "Consolas".encode_utf16().enumerate() {
        face[i] = c;
    }
    let (color, effects) = match kind {
        None => (rgb(30, 30, 30), 0),
        Some(Kind::Keyword) => (rgb(0, 0, 205), CFE_BOLD),
        Some(Kind::Phone) => (rgb(150, 0, 170), CFE_BOLD),
        Some(Kind::Function) => (rgb(0, 120, 150), 0),
        Some(Kind::Text) => (rgb(170, 40, 20), 0),
        Some(Kind::Number) => (rgb(10, 130, 80), 0),
        Some(Kind::Comment) => (rgb(0, 128, 0), CFE_ITALIC),
        Some(Kind::Label) => (rgb(190, 95, 0), CFE_BOLD),
    };
    CHARFORMATW {
        cb_size: std::mem::size_of::<CHARFORMATW>() as u32,
        mask: CFM_COLOR | CFM_BOLD | CFM_ITALIC | CFM_UNDERLINE | CFM_STRIKEOUT | CFM_FACE | CFM_SIZE,
        effects,
        height: 220, // 11 pt, in twips
        offset: 0,
        color,
        charset: 0,
        pitch_family: 0,
        face,
    }
}

/// Call one ITextDocument method that takes (long, long*) or (long*).
unsafe fn tom_call(tom: usize, slot: usize, arg: Option<i32>) {
    if tom == 0 {
        return;
    }
    let vtbl = *(tom as *const *const usize);
    let f = *vtbl.add(slot);
    match arg {
        Some(a) => {
            let f: extern "system" fn(usize, i32, *mut i32) -> i32 = std::mem::transmute(f);
            f(tom, a, null_mut());
        }
        None => {
            let f: extern "system" fn(usize, *mut i32) -> i32 = std::mem::transmute(f);
            f(tom, null_mut());
        }
    }
}
const TOM_FREEZE: usize = 18;
const TOM_UNFREEZE: usize = 19;
const TOM_UNDO: usize = 22;
const TOM_SUSPEND: i32 = -9_999_995;
const TOM_RESUME: i32 = -9_999_994;

unsafe fn text16(edit: HWND, crlf: bool) -> Vec<u16> {
    let len = GETTEXTLENGTHEX { flags: 2 | 8 | crlf as u32, codepage: 1200 };
    let n = send(edit, EM_GETTEXTLENGTHEX, &len as *const _ as usize, 0).max(0) as usize;
    let mut buf = vec![0u16; n + 1];
    let get = GETTEXTEX { cb: (buf.len() * 2) as u32, flags: crlf as u32, codepage: 1200, default_char: null(), used_default: null_mut() };
    let got = send(edit, EM_GETTEXTEX, &get as *const _ as usize, buf.as_mut_ptr() as isize).max(0) as usize;
    buf.truncate(got.min(n));
    buf
}

fn is_eol(c: u16) -> bool {
    c == 10 || c == 13
}

/// Colour the lines that changed since the last time (or all of them).
unsafe fn recolour(all: bool) {
    let (edit, tom) = app(|a| (a.edit, a.tom));
    let text = text16(edit, false);
    let prev = app(|a| std::mem::take(&mut a.prev));
    let (from, to) = if all {
        (0, text.len())
    } else {
        let p = text.iter().zip(&prev).take_while(|(a, b)| a == b).count();
        let room = text.len().min(prev.len()) - p;
        let s = text.iter().rev().zip(prev.iter().rev()).take(room).take_while(|(a, b)| a == b).count();
        (p, text.len() - s)
    };
    let ls = text[..from].iter().rposition(|&c| is_eol(c)).map(|i| i + 1).unwrap_or(0);
    let le = text[to..].iter().position(|&c| is_eol(c)).map(|i| to + i).unwrap_or(text.len());
    let spans = highlight::spans(&String::from_utf16_lossy(&text[ls..le]));
    app(|a| a.prev = text);

    set_busy(true);
    let mut sel = CHARRANGE::default();
    send(edit, EM_EXGETSEL, 0, &mut sel as *mut _ as isize);
    let mut scroll = POINT::default();
    send(edit, EM_GETSCROLLPOS, 0, &mut scroll as *mut _ as isize);
    let mask = send(edit, EM_SETEVENTMASK, 0, 0);
    if tom != 0 {
        tom_call(tom, TOM_FREEZE, None);
        tom_call(tom, TOM_UNDO, Some(TOM_SUSPEND));
    } else {
        send(edit, WM_SETREDRAW, 0, 0);
    }
    let paint = |s: usize, e: usize, kind: Option<Kind>| {
        let r = CHARRANGE { min: s as i32, max: e as i32 };
        send(edit, EM_EXSETSEL, 0, &r as *const _ as isize);
        let f = format(kind);
        send(edit, EM_SETCHARFORMAT, SCF_SELECTION, &f as *const _ as isize);
    };
    paint(ls, le, None);
    for s in &spans {
        paint(ls + s.start, ls + s.start + s.len, Some(s.kind));
    }
    send(edit, EM_EXSETSEL, 0, &sel as *const _ as isize);
    send(edit, EM_SETSCROLLPOS, 0, &mut scroll as *mut _ as isize);
    if tom != 0 {
        tom_call(tom, TOM_UNDO, Some(TOM_RESUME));
        tom_call(tom, TOM_UNFREEZE, None);
    } else {
        send(edit, WM_SETREDRAW, 1, 0);
        InvalidateRect(edit, null(), 0);
    }
    send(edit, EM_SETEVENTMASK, 0, mask);
    set_busy(false);
}

// ---- the program's file and its ROM ----

fn title_name() -> String {
    app(|a| a.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Untitled".into()))
}

unsafe fn update_title() {
    let (main, dirty) = app(|a| (a.main, a.dirty));
    let t = format!("{}{} - ELCOMPILER", title_name(), if dirty { " *" } else { "" });
    SetWindowTextW(main, w(&t).as_ptr());
}

unsafe fn set_text(h: HWND, text: &str) {
    let t = text.replace("\r\n", "\n").replace('\n', "\r\n");
    set_busy(true);
    SetWindowTextW(h, w(&t).as_ptr());
    set_busy(false);
}

unsafe fn say(text: &str) {
    set_text(app(|a| a.out), text);
}

/// Where the ROM goes unless the user chose one: next to the .bas file.
unsafe fn default_rom() {
    let (edit, path, chosen) = app(|a| (a.rom_edit, a.path.clone(), a.rom_chosen));
    if !chosen {
        let t = path.map(|p| p.with_extension("bin").to_string_lossy().into_owned()).unwrap_or_default();
        set_text(edit, &t);
    }
}

unsafe fn set_program(text: &str, path: Option<PathBuf>) {
    let edit = app(|a| a.edit);
    let crlf = text.contains("\r\n") || !text.contains('\n');
    set_busy(true);
    SetWindowTextW(edit, w(text).as_ptr());
    send(edit, EM_SETSEL, 0, 0);
    set_busy(false);
    app(|a| {
        a.path = path;
        a.crlf = crlf;
        a.dirty = false;
        a.rom_chosen = false;
    });
    recolour(true);
    send(edit, EM_EMPTYUNDOBUFFER, 0, 0);
    update_title();
    default_rom();
}

/// The examples folder, looked for beside the program and above it.
fn examples_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    exe.ancestors().skip(1).take(4).map(|d| d.join("examples")).find(|d| d.is_dir())
}

const BAS_FILTER: &[(&str, &str)] = &[("BASIC programs (*.bas)", "*.bas"), ("All files (*.*)", "*.*")];

unsafe fn bas_dialog(save: bool) -> Option<PathBuf> {
    let (main, path) = app(|a| (a.main, a.path.clone()));
    let name = if save { Some(path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "program.bas".into())) } else { None };
    let dir = path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf)).or_else(examples_dir);
    file_dialog(main, save, BAS_FILTER, "bas", name.as_deref(), dir.as_deref())
}

unsafe fn open_path(p: &Path) {
    match std::fs::read(p) {
        Ok(b) => {
            set_program(&String::from_utf8_lossy(&b), Some(p.to_path_buf()));
            say(&format!("Opened {}. Press Compile (F5) to make its ROM.", p.display()));
        }
        Err(e) => {
            message(app(|a| a.main), &format!("Can't open {}:\n{}", p.display(), e), "ELCOMPILER", MB_OK | MB_ICONERROR);
        }
    }
}

/// Save to `to`, or to the current file, or ask where. False if not saved.
unsafe fn save(to: Option<PathBuf>) -> bool {
    let (edit, main, crlf, path) = app(|a| (a.edit, a.main, a.crlf, a.path.clone()));
    let Some(p) = to.or(path).or_else(|| bas_dialog(true)) else {
        return false;
    };
    let mut text = String::from_utf16_lossy(&text16(edit, true));
    if !crlf {
        text = text.replace("\r\n", "\n");
    }
    if let Err(e) = std::fs::write(&p, text) {
        message(main, &format!("Can't save {}:\n{}", p.display(), e), "ELCOMPILER", MB_OK | MB_ICONERROR);
        return false;
    }
    app(|a| {
        a.path = Some(p);
        a.dirty = false;
    });
    update_title();
    default_rom();
    true
}

/// Ask to save unsaved changes to the program. False means: don't go on.
unsafe fn may_discard() -> bool {
    let (main, dirty) = app(|a| (a.main, a.dirty));
    if !dirty {
        return true;
    }
    show_tab(TAB_COMPILE);
    match message(main, &format!("Save the changes to {}?", title_name()), "ELCOMPILER", MB_YESNOCANCEL | MB_ICONQUESTION) {
        IDYES => save(None),
        IDNO => true,
        _ => false,
    }
}

/// Where the window remembers the stock ROM: %APPDATA%\ELCOMPILER\stock-rom.txt.
fn stock_setting_file() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("ELCOMPILER").join("stock-rom.txt"))
}

fn load_stock_setting() -> Option<PathBuf> {
    let f = stock_setting_file()?;
    let s = std::fs::read_to_string(f).ok()?;
    let p = PathBuf::from(s.trim());
    if p.is_file() {
        Some(p)
    } else {
        None
    }
}

fn save_stock_setting(p: Option<&Path>) {
    if let Some(f) = stock_setting_file() {
        match p {
            Some(p) => {
                if let Some(d) = f.parent() {
                    let _ = std::fs::create_dir_all(d);
                }
                let _ = std::fs::write(&f, p.to_string_lossy().as_bytes());
            }
            None => {
                let _ = std::fs::remove_file(&f);
            }
        }
    }
}

/// Pick the stock PCM 05.04.04 dump whose start-up code ROMs begin with.
unsafe fn choose_stock() {
    let (main, current) = app(|a| (a.main, a.stock.clone()));
    let dir = current.as_ref().and_then(|p| p.parent().map(Path::to_path_buf));
    let Some(p) = file_dialog(main, false, &[("Program ROM dumps (*.bin)", "*.bin"), ("All files (*.*)", "*.*")], "bin", None, dir.as_deref()) else {
        return;
    };
    match std::fs::read(&p).map_err(|e| e.to_string()).and_then(|b| crate::stock_start_check(&b)) {
        Ok(()) => {
            save_stock_setting(Some(&p));
            say(&format!("Compiled ROMs now start with the stock firmware's own start-up code, copied from {} when you compile. (Build menu: ELCOMPILER's own start-up to go back.)", p.display()));
            app(|a| a.stock = Some(p));
        }
        Err(e) => say(&format!("{}: {}", p.display(), e)),
    }
}

unsafe fn choose_rom() {
    let (main, edit, path) = app(|a| (a.main, a.rom_edit, a.path.clone()));
    let current = window_text(edit);
    let current = if current.trim().is_empty() { None } else { Some(PathBuf::from(current.trim())) };
    let name = current
        .as_ref()
        .or(path.as_ref().map(|p| p.with_extension("bin")).as_ref())
        .and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "program.bin".into());
    let dir = current.as_ref().and_then(|p| p.parent().map(Path::to_path_buf)).or_else(|| path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf)));
    if let Some(p) = file_dialog(main, true, &[("ROM files (*.bin)", "*.bin"), ("All files (*.*)", "*.*")], "bin", Some(&name), dir.as_deref()) {
        set_text(edit, &p.to_string_lossy());
        app(|a| a.rom_chosen = true);
        say(&format!("The ROM will be written to {}", p.display()));
    }
}

// ---- compiling ----

/// Make a PNM program file (.V94) next to the program: the program as an
/// upgrade image the stock PCM 05.04.04 EPROM runs in place of its lower half.
unsafe fn compile_v94() {
    show_tab(TAB_COMPILE);
    if !save(None) {
        say("Save the program first: the update file is named after it.");
        return;
    }
    let (edit, path) = app(|a| (a.edit, a.path.clone().unwrap()));
    let text = text16(edit, false);
    let src = String::from_utf16_lossy(&text).replace('\r', "\n");
    let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "PROGRAM".into());
    let file = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    crate::codegen::set_source_folder(path.parent().map(|p| p.to_path_buf()));
    let made = crate::compile_upgrade(&src, &name).and_then(|(image, asm, _, free)| crate::v94_file(&image).map(|f| (image, f, free, crate::upgrade_warning(&asm))));
    match made {
        Ok((image, v94, free, warning)) => {
            let out = path.with_extension("v94");
            let img = path.with_extension("upgrade.bin");
            for (p, b) in [(&out, &v94), (&img, &image)] {
                if let Err(e) = std::fs::write(p, b) {
                    say(&format!("Made the update for {}, but can't write {}: {}", file, p.display(), e));
                    return;
                }
            }
            say(&format!(
                "Made the update file for {}: {} ({} bytes), with {} bytes of the 32 KB image still free.\nThe image itself: {}\nSend the .V94 with PNM Plus or the Payphone Network Manager (Download Program) to a phone running the stock PCM 05.04.04 EPROM. It runs the program after it starts again; holding the program button while it starts goes back to the stock firmware.\n{}",
                file,
                out.display(),
                v94.len(),
                free,
                img.display(),
                warning.unwrap_or("To change the program later, call the phone and send it another update the same way.")
            ));
        }
        Err(e) => say(&format!("{}: {}", file, e)),
    }
}

unsafe fn compile() {
    show_tab(TAB_COMPILE);
    if !save(None) {
        say("Save the program first: the ROM is named after it.");
        return;
    }
    let (edit, path, listing, rom_edit) = app(|a| (a.edit, a.path.clone().unwrap(), a.listing, a.rom_edit));
    let text = text16(edit, false);
    let src = String::from_utf16_lossy(&text).replace('\r', "\n");
    let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "PROGRAM".into());
    let file = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let chosen = window_text(rom_edit);
    let bin = if chosen.trim().is_empty() { path.with_extension("bin") } else { PathBuf::from(chosen.trim()) };
    let stock = app(|a| a.stock.clone());
    crate::codegen::set_source_folder(path.parent().map(|p| p.to_path_buf()));
    let made = match &stock {
        Some(s) => match std::fs::read(s) {
            Ok(b) => crate::compile_stock_start(&src, &name, &b),
            Err(e) => Err(format!("can't read the stock ROM {}: {}", s.display(), e)),
        },
        None => crate::compile(&src, &name),
    };
    match made {
        Ok((image, _asm, list, code)) => {
            if let Err(e) = std::fs::write(&bin, &image) {
                say(&format!("Compiled {}, but can't write {}: {}", file, bin.display(), e));
                return;
            }
            let mut msg = format!("Compiled {}: {} of {} bytes of program ROM used.\nROM written to {}\n", file, code, ROOM, bin.display());
            if send(listing, BM_GETCHECK, 0, 0) == 1 {
                let lst = bin.with_extension("lst");
                match std::fs::write(&lst, list) {
                    Ok(()) => msg += &format!("Listing written to {}\n", lst.display()),
                    Err(e) => msg += &format!("Can't write {}: {}\n", lst.display(), e),
                }
            }
            if let Some(s) = &stock {
                msg += &format!("It starts with the stock firmware's start-up code from {}.\n", s.display());
            }
            msg += "Put the ROM in the emulator's rom folder, or open it from its FW ROM tab.";
            say(&msg);
        }
        Err(e) => {
            say(&format!("{}: {}", file, e));
            // "line N: ..." errors point at the program: select that line
            if let Some(n) = e.strip_prefix("line ").and_then(|r| r.split(':').next()).and_then(|n| n.trim().parse::<usize>().ok()) {
                let starts: Vec<usize> = std::iter::once(0).chain(text.iter().enumerate().filter(|(_, &c)| c == 13).map(|(i, _)| i + 1)).collect();
                if let Some(&s) = starts.get(n.saturating_sub(1)) {
                    let e = starts.get(n).map(|&x| x - 1).unwrap_or(text.len());
                    let r = CHARRANGE { min: s as i32, max: e as i32 };
                    send(edit, EM_EXSETSEL, 0, &r as *const _ as isize);
                    send(edit, EM_SCROLLCARET, 0, 0);
                }
            }
            SetFocus(edit);
        }
    }
}

// ---- the window ----

unsafe fn compile_controls() -> Vec<HWND> {
    app(|a| {
        let mut v: Vec<HWND> = a.buttons.iter().map(|b| b.0).collect();
        v.extend([a.listing, a.rom_label, a.rom_edit, a.rom_choose, a.edit, a.out]);
        v
    })
}

/// Switch tabs: show one tab's controls and hide the other's.
unsafe fn show_tab(t: usize) {
    let (tabs, current) = app(|a| (a.tabs, a.tab));
    if send(tabs, TCM_GETCURSEL, 0, 0) != t as isize {
        send(tabs, TCM_SETCURSEL, t, 0);
    }
    app(|a| a.tab = t);
    let (show, hide) = if t == TAB_COMPILE { (compile_controls(), voice_tab::controls()) } else { (voice_tab::controls(), compile_controls()) };
    for h in hide {
        ShowWindow(h, SW_HIDE);
    }
    for h in show {
        ShowWindow(h, SW_SHOW);
    }
    if t != current || t == TAB_COMPILE {
        if t == TAB_COMPILE {
            SetFocus(app(|a| a.edit));
        } else {
            voice_tab::focus();
        }
    }
}

unsafe fn layout() {
    let (main, tabs, edit, out, buttons, listing, rom) = app(|a| (a.main, a.tabs, a.edit, a.out, a.buttons.clone(), a.listing, (a.rom_label, a.rom_edit, a.rom_choose)));
    if edit == 0 {
        return;
    }
    let s = scale;
    let mut r = RECT::default();
    GetClientRect(main, &mut r);
    let (wd, ht) = (r.right, r.bottom);
    let pad = s(6);
    let bh = s(28);
    MoveWindow(tabs, pad, pad, (wd - 2 * pad).max(0), s(28), 1);
    let top = pad + s(28) + pad;

    let mut x = pad;
    for (b, bw) in &buttons {
        MoveWindow(*b, x, top, s(*bw), bh, 1);
        x += s(*bw) + pad;
    }
    MoveWindow(listing, x + s(8), top, s(220), bh, 1);
    let y2 = top + bh + pad;
    MoveWindow(rom.0, pad, y2, s(70), bh, 1);
    MoveWindow(rom.2, wd - pad - s(90), y2, s(90), bh, 1);
    MoveWindow(rom.1, pad + s(74), y2 + s(2), (wd - 3 * pad - s(74) - s(90)).max(0), bh - s(4), 1);
    let y3 = y2 + bh + pad;
    let out_h = s(110).min((ht - y3) / 2).max(0);
    MoveWindow(edit, 0, y3, wd, (ht - y3 - out_h - pad).max(0), 1);
    MoveWindow(out, 0, ht - out_h, wd, out_h, 1);

    voice_tab::layout(top, wd, ht);
}

unsafe fn command(id: u16) {
    let (main, edit, out, rom_edit, tab) = app(|a| (a.main, a.edit, a.out, a.rom_edit, a.tab));
    if voice_tab::command(id) {
        return;
    }
    // edit commands go to the box being typed in
    let focus = GetFocus();
    let plain = if focus == out || focus == rom_edit { Some(focus) } else { None };
    let in_editor = focus == edit;
    match id {
        ID_NEW | ID_OPEN | ID_SAVE | ID_SAVE_AS if tab == TAB_VOICE => {
            // Ctrl+O and Ctrl+S on the Voice ROM tab work on the voice ROM
            voice_tab::file_key(id);
            return;
        }
        ID_NEW => {
            if may_discard() {
                set_program(STARTER, None);
                say("A new program. Save it with a name ending in .bas, then press Compile (F5).");
            }
        }
        ID_OPEN => {
            if may_discard() {
                if let Some(p) = bas_dialog(false) {
                    open_path(&p);
                }
            }
        }
        ID_SAVE => {
            save(None);
        }
        ID_SAVE_AS => {
            if let Some(p) = bas_dialog(true) {
                save(Some(p));
            }
        }
        ID_EXIT => {
            send(main, WM_CLOSE, 0, 0);
            return;
        }
        ID_UNDO | ID_REDO | ID_CUT | ID_COPY | ID_PASTE | ID_SELECT_ALL => {
            if let Some(h) = plain {
                let m = match id {
                    ID_UNDO => WM_UNDO,
                    ID_CUT => WM_CUT,
                    ID_COPY => WM_COPY,
                    ID_PASTE => WM_PASTE,
                    ID_SELECT_ALL => EM_SETSEL,
                    _ => return,
                };
                send(h, m, 0, if m == EM_SETSEL { -1 } else { 0 });
            } else if in_editor {
                match id {
                    ID_UNDO => send(edit, WM_UNDO, 0, 0),
                    ID_REDO => send(edit, EM_REDO, 0, 0),
                    ID_CUT => send(edit, WM_CUT, 0, 0),
                    ID_COPY => send(edit, WM_COPY, 0, 0),
                    // as plain text, so pasted fonts and colours don't come along
                    ID_PASTE => send(edit, EM_PASTESPECIAL, CF_UNICODETEXT, 0),
                    _ => send(edit, EM_SETSEL, 0, -1),
                };
            }
            return;
        }
        ID_COMPILE => compile(),
        ID_V94 => compile_v94(),
        ID_STOCK => choose_stock(),
        ID_NO_STOCK => {
            app(|a| a.stock = None);
            save_stock_setting(None);
            say("Compiled ROMs start with ELCOMPILER's own start-up (the stock firmware's steps, written out).");
        }
        ID_ROM_CHOOSE => choose_rom(),
        ID_LISTING => return,
        ID_ABOUT => {
            let t = "ELCOMPILER: BASIC for the Elcotel Series 5 payphone.\n\n\
                     Compile tab: write a program, save it as a .bas file and press Compile (F5). \
                     The 64 KB ROM is written next to it as a .bin file (or where you choose), ready for the \
                     emulator's FW ROM tab.\n\n\
                     Voice ROM tab: open the phone's voice ROM (27C010) to see, play, replace, export and \
                     add the prompts that SAY plays, then save it as a new file.\n\n\
                     README.md describes the language.";
            message(main, t, "About ELCOMPILER", MB_OK | MB_ICONINFORMATION);
        }
        _ => return,
    }
    if GetFocus() != out && app(|a| a.tab) == TAB_COMPILE {
        SetFocus(edit);
    }
}

extern "system" fn wnd_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_SIZE => {
                layout();
                0
            }
            WM_SETFOCUS => {
                let (edit, tab) = app(|a| (a.edit, a.tab));
                if edit != 0 {
                    if tab == TAB_COMPILE {
                        SetFocus(edit);
                    } else {
                        voice_tab::focus();
                    }
                }
                0
            }
            WM_COMMAND => {
                let id = (wp & 0xFFFF) as u16;
                let code = (wp >> 16) & 0xFFFF;
                if id == ID_EDITOR {
                    if code == EN_CHANGE && !busy() {
                        let was = app(|a| std::mem::replace(&mut a.dirty, true));
                        recolour(false);
                        if !was {
                            update_title();
                        }
                    }
                } else if id == ID_ROM_EDIT {
                    if code == EN_CHANGE && !busy() {
                        app(|a| a.rom_chosen = true);
                    }
                } else if id == ID_OUTPUT {
                } else if lp == 0 || code == 0 {
                    // a menu item, a key, or a button click
                    command(id);
                }
                0
            }
            WM_NOTIFY => {
                let hdr = &*(lp as *const NMHDR);
                let tabs = app(|a| a.tabs);
                if hdr.hwnd_from == tabs && hdr.code == TCN_SELCHANGE {
                    show_tab(send(tabs, TCM_GETCURSEL, 0, 0).max(0) as usize);
                } else {
                    voice_tab::notify(lp);
                }
                0
            }
            WM_CLOSE => {
                if may_discard() && voice_tab::may_discard() {
                    voice_tab::stop();
                    DestroyWindow(h);
                }
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(h, m, wp, lp),
        }
    }
}

/// Use the themed (comctl32 version 6) look for buttons, lists and tabs.
unsafe fn themed_controls() {
    let mut dir = vec![0u16; 260];
    let n = GetSystemDirectoryW(dir.as_mut_ptr(), dir.len() as u32) as usize;
    if n == 0 || n >= dir.len() {
        return;
    }
    let sys = String::from_utf16_lossy(&dir[..n]);
    let source = w(&format!("{}\\shell32.dll", sys));
    let dir_w = w(&sys);
    let ctx = ACTCTXW {
        cb_size: std::mem::size_of::<ACTCTXW>() as u32,
        flags: 0x4 | 0x8, // assembly directory and resource name given
        source: source.as_ptr(),
        processor_architecture: 0,
        lang_id: 0,
        assembly_directory: dir_w.as_ptr(),
        resource_name: 124 as *const u16,
        application_name: null(),
        module: 0,
    };
    let h = CreateActCtxW(&ctx);
    if h != -1 {
        let mut cookie = 0usize;
        ActivateActCtx(h, &mut cookie);
    }
}

/// When `elcompiler` was double-clicked, Windows gave it a console window of
/// its own: close it, the window is what the user wants.
pub fn hide_own_console() {
    unsafe {
        let mut pids = [0u32; 4];
        if GetConsoleProcessList(pids.as_mut_ptr(), pids.len() as u32) == 1 {
            FreeConsole();
        }
    }
}

/// Open the window. A `.bas` file (or any other text) opens in the Compile
/// tab; a `.bin` or `.rom` file opens in the Voice ROM tab.
pub fn run(file: Option<PathBuf>) {
    unsafe {
        SetProcessDPIAware();
        themed_controls();
        OleInitialize(null_mut());
        let icc = INITCOMMONCONTROLSEX { size: 8, icc: ICC_LISTVIEW_CLASSES | ICC_TAB_CLASSES };
        InitCommonControlsEx(&icc);
        LoadLibraryW(w("Msftedit.dll").as_ptr());
        let inst = GetModuleHandleW(null());
        let dc = GetDC(0);
        let dpi = GetDeviceCaps(dc, 90).max(96); // LOGPIXELSY
        ReleaseDC(0, dc);
        app(|a| a.dpi = dpi);
        let s = |v: i32| v * dpi / 96;

        let class = w("ElcompilerWindow");
        let wc = WNDCLASSEXW {
            cb_size: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            wnd_proc,
            cls_extra: 0,
            wnd_extra: 0,
            instance: inst,
            icon: LoadIconW(0, 32512 as *const u16),
            cursor: LoadCursorW(0, 32512 as *const u16),
            background: 16, // COLOR_BTNFACE + 1
            menu_name: null(),
            class_name: class.as_ptr(),
            icon_small: 0,
        };
        RegisterClassExW(&wc);

        // menus
        let menu = CreateMenu();
        let add = |m: isize, id: u16, text: &str| {
            if text.is_empty() {
                AppendMenuW(m, MF_SEPARATOR, 0, null());
            } else {
                AppendMenuW(m, MF_STRING, id as usize, w(text).as_ptr());
            }
        };
        let file_m = CreatePopupMenu();
        add(file_m, ID_NEW, "&New program\tCtrl+N");
        add(file_m, ID_OPEN, "&Open program...\tCtrl+O");
        add(file_m, ID_SAVE, "&Save program\tCtrl+S");
        add(file_m, ID_SAVE_AS, "Save program &As...\tCtrl+Shift+S");
        add(file_m, 0, "");
        add(file_m, ID_EXIT, "E&xit");
        let edit_m = CreatePopupMenu();
        add(edit_m, ID_UNDO, "&Undo\tCtrl+Z");
        add(edit_m, ID_REDO, "&Redo\tCtrl+Y");
        add(edit_m, 0, "");
        add(edit_m, ID_CUT, "Cu&t\tCtrl+X");
        add(edit_m, ID_COPY, "&Copy\tCtrl+C");
        add(edit_m, ID_PASTE, "&Paste\tCtrl+V");
        add(edit_m, 0, "");
        add(edit_m, ID_SELECT_ALL, "Select &All\tCtrl+A");
        let build = CreatePopupMenu();
        add(build, ID_COMPILE, "&Compile\tF5");
        add(build, ID_V94, "Make an &update file (.V94)");
        add(build, 0, "");
        add(build, ID_STOCK, "Start ROMs with the &stock firmware's start-up...");
        add(build, ID_NO_STOCK, "Start ROMs with ELCOMPILER's own start-up");
        add(build, ID_ROM_CHOOSE, "Choose where the &ROM goes...");
        let voice_m = voice_tab::menu();
        let help = CreatePopupMenu();
        add(help, ID_ABOUT, "&About ELCOMPILER");
        AppendMenuW(menu, MF_POPUP, file_m as usize, w("&File").as_ptr());
        AppendMenuW(menu, MF_POPUP, edit_m as usize, w("&Edit").as_ptr());
        AppendMenuW(menu, MF_POPUP, build as usize, w("&Build").as_ptr());
        AppendMenuW(menu, MF_POPUP, voice_m as usize, w("&Voice ROM").as_ptr());
        AppendMenuW(menu, MF_POPUP, help as usize, w("&Help").as_ptr());

        let main = CreateWindowExW(0, class.as_ptr(), w("ELCOMPILER").as_ptr(), WS_OVERLAPPEDWINDOW, CW_USEDEFAULT, CW_USEDEFAULT, s(960), s(720), 0, menu, inst, null_mut());
        let ui_font = CreateFontW(-(9 * dpi / 72), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, w("Segoe UI").as_ptr());
        let mono_font = CreateFontW(-(10 * dpi / 72), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, w("Consolas").as_ptr());
        app(|a| {
            a.main = main;
            a.stock = load_stock_setting();
            a.ui_font = ui_font;
        });

        // the tab strip
        let tabs = child(0, "SysTabControl32", "", WS_CLIPSIBLINGS | WS_TABSTOP, ID_TABS);
        for (i, t) in ["Compile", "Voice ROM"].iter().enumerate() {
            let text = w(t);
            let item = TCITEMW { mask: TCIF_TEXT, state: 0, state_mask: 0, text: text.as_ptr(), text_max: 0, image: 0, lparam: 0 };
            send(tabs, TCM_INSERTITEMW, i, &item as *const _ as isize);
        }

        // the Compile tab
        let mut buttons = Vec::new();
        for (id, text, bw) in [(ID_NEW, "New", 70), (ID_OPEN, "Open...", 80), (ID_SAVE, "Save", 70), (ID_SAVE_AS, "Save As...", 90), (ID_COMPILE, "Compile (F5)", 110), (ID_V94, "Make update (.V94)", 140)] {
            buttons.push((child(0, "BUTTON", text, WS_TABSTOP, id), bw));
        }
        let listing = child(0, "BUTTON", "Also write the listing (.lst)", WS_TABSTOP | BS_AUTOCHECKBOX, ID_LISTING);
        let rom_label = child(0, "STATIC", "ROM file:", SS_CENTERIMAGE, 0);
        let rom_edit = child(WS_EX_CLIENTEDGE, "EDIT", "", WS_TABSTOP | ES_AUTOHSCROLL, ID_ROM_EDIT);
        let rom_choose = child(0, "BUTTON", "Choose...", WS_TABSTOP, ID_ROM_CHOOSE);

        let edit = child(
            WS_EX_CLIENTEDGE,
            "RICHEDIT50W",
            "",
            WS_VSCROLL | WS_HSCROLL | WS_TABSTOP | ES_MULTILINE | ES_AUTOVSCROLL | ES_AUTOHSCROLL | ES_WANTRETURN | ES_NOHIDESEL,
            ID_EDITOR,
        );
        if edit == 0 {
            message(main, "This version of Windows has no RichEdit control (Msftedit.dll), which the editor needs.", "ELCOMPILER", MB_OK | MB_ICONERROR);
            return;
        }
        send(edit, EM_EXLIMITTEXT, 0, 0x7FFF_FFFF);
        send(edit, EM_SETTARGETDEVICE, 0, 1); // no word wrap
        send(edit, EM_SETMARGINS, 3, (s(6) | (s(6) << 16)) as isize);
        let plain = format(None);
        send(edit, EM_SETCHARFORMAT, SCF_ALL, &plain as *const _ as isize);
        send(edit, EM_SETCHARFORMAT, 0, &plain as *const _ as isize); // the format for typing
        send(edit, EM_SETEVENTMASK, 0, ENM_CHANGE);
        // the text object model, to colour without filling the undo list
        let mut ole: usize = 0;
        let mut tom: usize = 0;
        if send(edit, EM_GETOLEINTERFACE, 0, &mut ole as *mut usize as isize) != 0 && ole != 0 {
            let iid = GUID { data1: 0x8CC4_97C0, data2: 0xA1DF, data3: 0x11CE, data4: [0x80, 0x98, 0x00, 0xAA, 0x00, 0x47, 0xBE, 0x5D] };
            let vtbl = *(ole as *const *const usize);
            let qi: extern "system" fn(usize, *const GUID, *mut usize) -> i32 = std::mem::transmute(*vtbl);
            let release: extern "system" fn(usize) -> u32 = std::mem::transmute(*vtbl.add(2));
            if qi(ole, &iid, &mut tom) != 0 {
                tom = 0;
            }
            release(ole);
        }
        let out = child(WS_EX_CLIENTEDGE, "EDIT", "", WS_VSCROLL | WS_TABSTOP | ES_MULTILINE | ES_AUTOVSCROLL | ES_READONLY, ID_OUTPUT);
        send(out, WM_SETFONT, mono_font as usize, 1);

        app(|a| {
            a.tabs = tabs;
            a.edit = edit;
            a.out = out;
            a.buttons = buttons;
            a.listing = listing;
            a.rom_label = rom_label;
            a.rom_edit = rom_edit;
            a.rom_choose = rom_choose;
            a.tom = tom;
        });

        // the Voice ROM tab
        voice_tab::create(mono_font);

        set_program(STARTER, None);
        say("Write a BASIC program above, save it and press Compile (F5). The ROM is written next to the .bas file unless you choose another place.");
        show_tab(TAB_COMPILE);
        match file {
            Some(p) if p.extension().map(|e| e.eq_ignore_ascii_case("bin") || e.eq_ignore_ascii_case("rom")).unwrap_or(false) => {
                show_tab(TAB_VOICE);
                voice_tab::open_path(&p);
            }
            Some(p) => open_path(&p),
            None => {}
        }
        layout();

        let keys = [
            (FCONTROL, b'N' as u16, ID_NEW),
            (FCONTROL, b'O' as u16, ID_OPEN),
            (FCONTROL, b'S' as u16, ID_SAVE),
            (FCONTROL | FSHIFT, b'S' as u16, ID_SAVE_AS),
            (FCONTROL, b'Z' as u16, ID_UNDO),
            (FCONTROL, b'Y' as u16, ID_REDO),
            (FCONTROL, b'X' as u16, ID_CUT),
            (FCONTROL, b'C' as u16, ID_COPY),
            (FCONTROL, b'V' as u16, ID_PASTE),
            (FCONTROL, b'A' as u16, ID_SELECT_ALL),
            (0, 0x74, ID_COMPILE), // F5
        ];
        let accel: Vec<ACCEL> = keys.iter().map(|&(m, key, cmd)| ACCEL { virt: FVIRTKEY | m, key, cmd }).collect();
        let haccel = CreateAcceleratorTableW(accel.as_ptr(), accel.len() as i32);

        ShowWindow(main, 1);
        UpdateWindow(main);
        if app(|a| a.tab) == TAB_COMPILE {
            SetFocus(edit);
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, 0, 0, 0) > 0 {
            if TranslateAcceleratorW(main, haccel, &mut msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}

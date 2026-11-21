//! The Voice ROM tab: the prompts of both pages side by side, playing them,
//! and replacing, exporting, clearing and adding prompts. Edits happen on a
//! copy in memory; "Save as..." writes a new 128 KB file and never replaces
//! the opened one without asking.

use super::win32::*;
use super::{app, child, message, scale, set_text, show_tab, TAB_VOICE};
use crate::voice::{self, Slot, VoiceRom, MAX_ENTRIES, PAGE};
use std::path::{Path, PathBuf};
use std::ptr::null;

const ID_V_OPEN: u16 = 40;
const ID_V_SAVE: u16 = 41;
const ID_V_PLAY: u16 = 42;
const ID_V_STOP: u16 = 43;
const ID_V_REPLACE: u16 = 44;
const ID_V_EXPORT: u16 = 45;
const ID_V_CLEAR: u16 = 46;
const ID_V_ADD: u16 = 47;
const ID_V_LIST: u16 = 50; // and 51

const ROM_FILTER: &[(&str, &str)] = &[("Voice ROMs (*.bin;*.rom)", "*.bin;*.rom"), ("All files (*.*)", "*.*")];
const WAV_FILTER: &[(&str, &str)] = &[("WAV sound (*.wav)", "*.wav"), ("All files (*.*)", "*.*")];

#[derive(Default)]
pub(super) struct Voice {
    rom: Option<VoiceRom>,
    path: Option<PathBuf>,
    dirty: bool,
    buttons: Vec<(HWND, i32)>,
    file_label: HWND,
    headers: [HWND; 2],
    lists: [HWND; 2],
    usage: [HWND; 2],
    status: HWND,
    /// The list last picked from.
    active: usize,
    /// The WAV being played; it must stay alive while Windows plays it.
    sound: Vec<u8>,
}

fn v<R>(f: impl FnOnce(&mut Voice) -> R) -> R {
    app(|a| f(&mut a.voice))
}

fn grouped(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// How SAY plays prompt n of a page.
fn say_name(page: usize, n: usize) -> String {
    if page == 0 {
        format!("SAY &H{:02X} ({})", n, n)
    } else {
        format!("SAY &H{:02X}, 1 ({}, 1)", n, n)
    }
}

pub(super) fn menu() -> isize {
    unsafe {
        let m = CreatePopupMenu();
        for (id, text) in [
            (ID_V_OPEN, "&Open voice ROM...\t(Ctrl+O on its tab)"),
            (ID_V_SAVE, "&Save voice ROM as...\t(Ctrl+S on its tab)"),
            (0, ""),
            (ID_V_PLAY, "&Play prompt\tEnter"),
            (ID_V_STOP, "S&top playing"),
            (0, ""),
            (ID_V_REPLACE, "&Replace prompt with a WAV..."),
            (ID_V_EXPORT, "&Export prompt to a WAV..."),
            (ID_V_CLEAR, "&Clear prompt"),
            (ID_V_ADD, "&Add a prompt from a WAV..."),
        ] {
            if text.is_empty() {
                AppendMenuW(m, MF_SEPARATOR, 0, null());
            } else {
                AppendMenuW(m, MF_STRING, id as usize, w(text).as_ptr());
            }
        }
        m
    }
}

pub(super) unsafe fn create(mono_font: isize) {
    let mut buttons = Vec::new();
    for (id, text, bw) in [
        (ID_V_OPEN, "Open voice ROM...", 130),
        (ID_V_SAVE, "Save as...", 90),
        (ID_V_PLAY, "Play", 60),
        (ID_V_STOP, "Stop", 60),
        (ID_V_REPLACE, "Replace with WAV...", 140),
        (ID_V_EXPORT, "Export WAV...", 105),
        (ID_V_CLEAR, "Clear", 60),
        (ID_V_ADD, "Add WAV...", 95),
    ] {
        buttons.push((child(0, "BUTTON", text, WS_TABSTOP, id), bw));
    }
    let file_label = child(0, "STATIC", "", SS_CENTERIMAGE, 0);
    let headers = [child(0, "STATIC", "Page 0: SAY n", SS_CENTERIMAGE, 0), child(0, "STATIC", "Page 1: SAY n, 1", SS_CENTERIMAGE, 0)];
    let mut lists = [0; 2];
    for (page, list) in lists.iter_mut().enumerate() {
        let l = child(WS_EX_CLIENTEDGE, "SysListView32", "", WS_TABSTOP | LVS_REPORT | LVS_SINGLESEL | LVS_SHOWSELALWAYS, ID_V_LIST + page as u16);
        send(l, LVM_SETEXTENDEDLISTVIEWSTYLE, 0, LVS_EX_FULLROWSELECT | LVS_EX_GRIDLINES);
        for (i, (title, width, right)) in [(if page == 0 { "SAY n" } else { "SAY n, 1" }, 125, false), ("Address", 70, false), ("Bytes", 65, true), ("Seconds", 70, true)].iter().enumerate() {
            let t = w(title);
            let col = LVCOLUMNW {
                mask: LVCF_FMT | LVCF_WIDTH | LVCF_TEXT,
                fmt: if *right { LVCFMT_RIGHT } else { 0 },
                cx: scale(*width),
                text: t.as_ptr(),
                text_max: 0,
                sub_item: i as i32,
                image: 0,
                order: 0,
                cx_min: 0,
                cx_default: 0,
                cx_ideal: 0,
            };
            send(l, LVM_INSERTCOLUMNW, i, &col as *const _ as isize);
        }
        *list = l;
    }
    let usage = [child(0, "STATIC", "", 0, 0), child(0, "STATIC", "", 0, 0)];
    let status = child(WS_EX_CLIENTEDGE, "EDIT", "", WS_VSCROLL | WS_TABSTOP | ES_MULTILINE | ES_AUTOVSCROLL | ES_READONLY, 0);
    send(status, WM_SETFONT, mono_font as usize, 1);
    v(|vo| {
        vo.buttons = buttons;
        vo.file_label = file_label;
        vo.headers = headers;
        vo.lists = lists;
        vo.usage = usage;
        vo.status = status;
    });
    refresh(None);
    say("Open a voice ROM (27C010, 128 KB; smaller dumps repeat to fill it) to see its prompts. \
         Double-click a prompt or press Enter to play it.");
}

pub(super) fn controls() -> Vec<HWND> {
    v(|vo| {
        let mut c: Vec<HWND> = vo.buttons.iter().map(|b| b.0).collect();
        c.push(vo.file_label);
        c.extend(vo.headers);
        c.extend(vo.lists);
        c.extend(vo.usage);
        c.push(vo.status);
        c
    })
}

pub(super) unsafe fn focus() {
    let (list, n) = v(|vo| (vo.lists[vo.active], vo.lists[0]));
    SetFocus(if list != 0 { list } else { n });
}

pub(super) unsafe fn layout(top: i32, wd: i32, ht: i32) {
    let (buttons, file_label, headers, lists, usage, status) = v(|vo| (vo.buttons.clone(), vo.file_label, vo.headers, vo.lists, vo.usage, vo.status));
    if status == 0 {
        return;
    }
    let s = scale;
    let pad = s(6);
    let bh = s(28);
    let mut x = pad;
    for (b, bw) in &buttons {
        MoveWindow(*b, x, top, s(*bw), bh, 1);
        x += s(*bw) + pad;
    }
    let y = top + bh + pad;
    MoveWindow(file_label, pad, y, (wd - 2 * pad).max(0), s(22), 1);
    let y = y + s(22) + pad;
    let col = ((wd - 3 * pad) / 2).max(0);
    let status_h = s(90).min((ht - y) / 3).max(0);
    let usage_h = s(20);
    let list_h = (ht - y - s(22) - usage_h - status_h - 3 * pad).max(0);
    for p in 0..2 {
        let x = pad + p as i32 * (col + pad);
        MoveWindow(headers[p], x, y, col, s(22), 1);
        MoveWindow(lists[p], x, y + s(22), col, list_h, 1);
        MoveWindow(usage[p], x, y + s(22) + list_h + s(4), col, usage_h, 1);
    }
    MoveWindow(status, 0, ht - status_h, wd, status_h, 1);
}

unsafe fn say(text: &str) {
    set_text(v(|vo| vo.status), text);
}

/// Fill both lists from the ROM; select `pick` (page, slot) if given.
unsafe fn refresh(pick: Option<(usize, usize)>) {
    let (rom, path, dirty, lists, usage, file_label) = v(|vo| (vo.rom.clone(), vo.path.clone(), vo.dirty, vo.lists, vo.usage, vo.file_label));
    let label = match (&rom, &path) {
        (Some(_), Some(p)) => format!("{}{}", p.display(), if dirty { "   (changed: use Save as... to keep the changes)" } else { "" }),
        _ => "No voice ROM open.".to_string(),
    };
    set_text(file_label, &label);
    for page in 0..2 {
        let list = lists[page];
        send(list, LVM_DELETEALLITEMS, 0, 0);
        let Some(rom) = &rom else {
            set_text(usage[page], "");
            continue;
        };
        let pg = &rom.pages[page];
        for n in 0..pg.entries.len() {
            let (addr, bytes, secs) = match pg.slot(n) {
                Slot::Empty => (String::new(), "empty".to_string(), String::new()),
                Slot::Prompt(s, l) => (format!("{:04X}", s), grouped(l), format!("{:.2}", voice::seconds(l))),
                Slot::Bad(s, l) => (format!("{:04X}", s), format!("bad ({})", l), String::new()),
            };
            let first = w(&say_name(page, n));
            let item = LVITEMW {
                mask: LVIF_TEXT,
                item: n as i32,
                sub_item: 0,
                state: 0,
                state_mask: 0,
                text: first.as_ptr(),
                text_max: 0,
                image: 0,
                lparam: 0,
                indent: 0,
                group_id: 0,
                columns: 0,
                pu_columns: std::ptr::null_mut(),
                col_fmt: std::ptr::null_mut(),
                group: 0,
            };
            let row = send(list, LVM_INSERTITEMW, 0, &item as *const _ as isize);
            for (i, t) in [addr, bytes, secs].iter().enumerate() {
                let t = w(t);
                let sub = LVITEMW { sub_item: i as i32 + 1, text: t.as_ptr(), ..item };
                send(list, LVM_SETITEMTEXTW, row as usize, &sub as *const _ as isize);
            }
        }
        let used = pg.used();
        let free = pg.free();
        set_text(
            usage[page],
            &format!(
                "{} of {} bytes used ({}%), {} free = {:.1} s; {} of {} slots",
                grouped(used),
                grouped(PAGE),
                used * 100 / PAGE,
                grouped(free),
                voice::seconds(free),
                pg.entries.len(),
                MAX_ENTRIES
            ),
        );
    }
    if let Some((page, n)) = pick {
        select(page, n);
    }
    update_buttons();
}

unsafe fn select(page: usize, n: usize) {
    let list = v(|vo| {
        vo.active = page;
        vo.lists[page]
    });
    let item = LVITEMW {
        mask: LVIF_STATE,
        item: n as i32,
        sub_item: 0,
        state: LVIS_SELECTED | LVIS_FOCUSED,
        state_mask: LVIS_SELECTED | LVIS_FOCUSED,
        text: null(),
        text_max: 0,
        image: 0,
        lparam: 0,
        indent: 0,
        group_id: 0,
        columns: 0,
        pu_columns: std::ptr::null_mut(),
        col_fmt: std::ptr::null_mut(),
        group: 0,
    };
    send(list, LVM_SETITEMSTATE, n, &item as *const _ as isize);
    send(list, LVM_ENSUREVISIBLE, n, 0);
}

/// The slot picked in the list last used: (page, slot).
unsafe fn selected() -> Option<(usize, usize)> {
    let (lists, active) = v(|vo| (vo.lists, vo.active));
    for page in [active, 1 - active] {
        let n = send(lists[page], LVM_GETNEXTITEM, usize::MAX, LVNI_SELECTED);
        if n >= 0 {
            return Some((page, n as usize));
        }
    }
    None
}

unsafe fn update_buttons() {
    let (has_rom, buttons) = v(|vo| (vo.rom.is_some(), vo.buttons.clone()));
    let sel = selected();
    let has_prompt = sel.map(|(p, n)| v(|vo| vo.rom.as_ref().map(|r| r.pages[p].prompt(n).is_some()).unwrap_or(false))).unwrap_or(false);
    // in the order the buttons were made: open, save, play, stop, replace, export, clear, add
    let enable = [true, has_rom, has_prompt, true, has_rom && sel.is_some(), has_prompt, has_prompt, has_rom];
    for ((b, _), on) in buttons.iter().zip(enable) {
        EnableWindow(*b, on as i32);
    }
}

// ---- files ----

pub(super) unsafe fn open_path(p: &Path) {
    let main = app(|a| a.main);
    let bytes = match std::fs::read(p) {
        Ok(b) => b,
        Err(e) => {
            message(main, &format!("Can't open {}:\n{}", p.display(), e), "ELCOMPILER", MB_OK | MB_ICONERROR);
            return;
        }
    };
    match VoiceRom::load(&bytes) {
        Ok(rom) => {
            stop();
            let n = bytes.len();
            v(|vo| {
                vo.rom = Some(rom);
                vo.path = Some(p.to_path_buf());
                vo.dirty = false;
            });
            refresh(None);
            let (c0, c1) = v(|vo| vo.rom.as_ref().map(|r| (count(&r.pages[0]), count(&r.pages[1]))).unwrap_or((0, 0)));
            let mut msg = format!("Opened {} ({} KB): {} prompts on page 0, {} on page 1.", p.display(), n / 1024, c0, c1);
            if n < voice::ROM_SIZE {
                msg += &format!("\nThe file is smaller than 128 KB, so it repeats to fill the ROM, as on the board{}.", if n <= PAGE { ": both pages are the same" } else { "" });
            }
            say(&msg);
            if c0 + c1 > 0 {
                select(if c0 > 0 { 0 } else { 1 }, 0);
            }
            focus();
        }
        Err(e) => {
            message(main, &format!("{} isn't a voice ROM:\n{}", p.display(), e), "ELCOMPILER", MB_OK | MB_ICONERROR);
        }
    }
}

fn count(p: &voice::Page) -> usize {
    (0..p.entries.len()).filter(|&n| p.prompt(n).is_some()).count()
}

unsafe fn open() {
    if !may_discard() {
        return;
    }
    let main = app(|a| a.main);
    let path = v(|vo| vo.path.clone());
    let dir = path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf));
    if let Some(p) = file_dialog(main, false, ROM_FILTER, "bin", None, dir.as_deref()) {
        open_path(&p);
    }
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

/// Save the edited ROM as a 128 KB file. False if not saved.
unsafe fn save_as() -> bool {
    let main = app(|a| a.main);
    let (rom, path) = v(|vo| (vo.rom.clone(), vo.path.clone()));
    let Some(rom) = rom else {
        return false;
    };
    let name = path
        .as_ref()
        .and_then(|p| p.file_stem())
        .map(|s| {
            let s = s.to_string_lossy();
            if s.ends_with("-edited") {
                format!("{}.bin", s)
            } else {
                format!("{}-edited.bin", s)
            }
        })
        .unwrap_or_else(|| "voice-edited.bin".into());
    let dir = path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf));
    let Some(to) = file_dialog(main, true, ROM_FILTER, "bin", Some(&name), dir.as_deref()) else {
        return false;
    };
    if let Some(opened) = &path {
        if same_file(&to, opened)
            && message(
                main,
                &format!("{} is the voice ROM you opened.\n\nReplace it with the edited ROM? The original can't be brought back.", to.display()),
                "ELCOMPILER",
                MB_YESNO | MB_ICONWARNING,
            ) != IDYES
        {
            return false;
        }
    }
    match std::fs::write(&to, rom.to_bytes()) {
        Ok(()) => {
            v(|vo| {
                vo.path = Some(to.clone());
                vo.dirty = false;
            });
            refresh(selected());
            say(&format!("Saved the voice ROM (128 KB) as {}", to.display()));
            true
        }
        Err(e) => {
            message(main, &format!("Can't save {}:\n{}", to.display(), e), "ELCOMPILER", MB_OK | MB_ICONERROR);
            false
        }
    }
}

/// Ask what to do with unsaved voice ROM changes. False means: don't go on.
pub(super) unsafe fn may_discard() -> bool {
    let (dirty, path) = v(|vo| (vo.dirty, vo.path.clone()));
    if !dirty {
        return true;
    }
    show_tab(TAB_VOICE);
    let name = path.and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_default();
    match message(app(|a| a.main), &format!("The voice ROM {} has changes that aren't saved.\n\nSave it as a new file?", name), "ELCOMPILER", MB_YESNOCANCEL | MB_ICONQUESTION) {
        IDYES => save_as(),
        IDNO => true,
        _ => false,
    }
}

// ---- prompts ----

unsafe fn play() {
    let Some((page, n)) = selected() else {
        return;
    };
    let Some(data) = v(|vo| vo.rom.as_ref().and_then(|r| r.pages[page].prompt(n).map(|d| d.to_vec()))) else {
        say(&format!("{} is empty: nothing to play.", say_name(page, n)));
        return;
    };
    stop();
    let wav = voice::prompt_to_wav(&data);
    let ptr = v(|vo| {
        vo.sound = wav;
        vo.sound.as_ptr()
    });
    PlaySoundW(ptr as *const u16, 0, SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
    say(&format!("Playing {} on page {}: {:.2} s, {} bytes.", say_name(page, n), page, voice::seconds(data.len()), grouped(data.len())));
}

pub(super) fn stop() {
    unsafe {
        PlaySoundW(null(), 0, 0);
    }
}

unsafe fn wav_dialog(save: bool, name: Option<&str>) -> Option<PathBuf> {
    let main = app(|a| a.main);
    let dir = v(|vo| vo.path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf)));
    file_dialog(main, save, WAV_FILTER, "wav", name, dir.as_deref())
}

/// A WAV file made into prompt bytes, or a message saying why not.
unsafe fn read_prompt(p: &Path) -> Option<Vec<u8>> {
    let main = app(|a| a.main);
    let result = std::fs::read(p).map_err(|e| e.to_string()).and_then(|b| voice::wav_to_prompt(&b));
    match result {
        Ok(d) => Some(d),
        Err(e) => {
            message(main, &format!("Can't use {}:\n{}", p.display(), e), "ELCOMPILER", MB_OK | MB_ICONERROR);
            None
        }
    }
}

/// Put a WAV file's sound in slot n of a page, if it fits.
unsafe fn put(page: usize, n: usize, wav: &Path, what: &str) {
    let Some(data) = read_prompt(wav) else {
        return;
    };
    stop();
    let result = v(|vo| {
        let rom = vo.rom.as_mut().unwrap();
        let mut copy = rom.pages[page].clone();
        copy.set_prompt(n, &data).map(|()| rom.pages[page] = copy)
    });
    match result {
        Ok(()) => {
            v(|vo| vo.dirty = true);
            refresh(Some((page, n)));
            say(&format!(
                "{} {} on page {} with {}: {:.2} s, {} bytes (19,200 Hz CVSD, loudness evened out). Not saved yet: use Save as...",
                what,
                say_name(page, n),
                page,
                wav.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default(),
                voice::seconds(data.len()),
                grouped(data.len())
            ));
        }
        Err(e) => {
            message(app(|a| a.main), &format!("{} on page {} wasn't changed: {}", say_name(page, n), page, e), "ELCOMPILER", MB_OK | MB_ICONWARNING);
        }
    }
}

unsafe fn replace() {
    let Some((page, n)) = selected() else {
        say("Pick a prompt in one of the lists first.");
        return;
    };
    if let Some(p) = wav_dialog(false, None) {
        put(page, n, &p, if v(|vo| vo.rom.as_ref().unwrap().pages[page].prompt(n).is_some()) { "Replaced" } else { "Filled" });
    }
}

unsafe fn add() {
    let page = selected().map(|s| s.0).unwrap_or(v(|vo| vo.active));
    let Some(n) = v(|vo| vo.rom.as_ref().and_then(|r| r.pages[page].free_slot())) else {
        message(app(|a| a.main), &format!("Page {} has no free slot: all {} are used. Clear one or replace one instead.", page, MAX_ENTRIES), "ELCOMPILER", MB_OK | MB_ICONWARNING);
        return;
    };
    if let Some(p) = wav_dialog(false, None) {
        put(page, n, &p, "Added");
    }
}

unsafe fn export() {
    let Some((page, n)) = selected() else {
        return;
    };
    let Some(data) = v(|vo| vo.rom.as_ref().and_then(|r| r.pages[page].prompt(n).map(|d| d.to_vec()))) else {
        return;
    };
    let name = format!("prompt-page{}-{:02X}.wav", page, n);
    if let Some(p) = wav_dialog(true, Some(&name)) {
        match std::fs::write(&p, voice::prompt_to_wav(&data)) {
            Ok(()) => say(&format!("Exported {} on page {} to {} (16-bit, 19,200 Hz, as the emulator plays it).", say_name(page, n), page, p.display())),
            Err(e) => {
                message(app(|a| a.main), &format!("Can't write {}:\n{}", p.display(), e), "ELCOMPILER", MB_OK | MB_ICONERROR);
            }
        }
    }
}

unsafe fn clear() {
    let Some((page, n)) = selected() else {
        return;
    };
    if v(|vo| vo.rom.as_ref().unwrap().pages[page].prompt(n).is_none()) {
        return;
    }
    let q = format!("Clear {} on page {}? Its sound is removed from the ROM; the slot stays, empty.", say_name(page, n), page);
    if message(app(|a| a.main), &q, "ELCOMPILER", MB_YESNO | MB_ICONQUESTION) != IDYES {
        return;
    }
    stop();
    let result = v(|vo| vo.rom.as_mut().unwrap().pages[page].clear(n));
    match result {
        Ok(()) => {
            v(|vo| vo.dirty = true);
            refresh(Some((page, n)));
            say(&format!("Cleared {} on page {}. Not saved yet: use Save as...", say_name(page, n), page));
        }
        Err(e) => say(&e),
    }
}

/// Handle a voice command; false if `id` isn't one.
pub(super) unsafe fn command(id: u16) -> bool {
    if !(ID_V_OPEN..=ID_V_ADD).contains(&id) {
        return false;
    }
    show_tab(TAB_VOICE);
    let has_rom = v(|vo| vo.rom.is_some());
    match id {
        ID_V_OPEN => open(),
        ID_V_SAVE if has_rom => {
            save_as();
        }
        ID_V_PLAY => play(),
        ID_V_STOP => {
            stop();
            say("Stopped.");
        }
        ID_V_REPLACE if has_rom => replace(),
        ID_V_EXPORT => export(),
        ID_V_CLEAR => clear(),
        ID_V_ADD if has_rom => add(),
        _ => say("Open a voice ROM first."),
    }
    update_buttons();
    true
}

/// Ctrl+O / Ctrl+S while the Voice ROM tab is showing.
pub(super) unsafe fn file_key(id: u16) {
    match id {
        2 => {
            command(ID_V_OPEN);
        }
        3 | 4 => {
            command(ID_V_SAVE);
        }
        _ => {}
    }
}

const NM_RETURN: u32 = (-4i32) as u32;

pub(super) unsafe fn notify(lp: LPARAM) {
    let hdr = &*(lp as *const NMHDR);
    let lists = v(|vo| vo.lists);
    let Some(page) = lists.iter().position(|&l| l == hdr.hwnd_from && l != 0) else {
        return;
    };
    match hdr.code {
        LVN_ITEMCHANGED => {
            let nm = &*(lp as *const NMLISTVIEW);
            if nm.new_state & LVIS_SELECTED != 0 && nm.old_state & LVIS_SELECTED == 0 {
                v(|vo| vo.active = page);
                // one pick at a time across both pages
                let other = lists[1 - page];
                let none = LVITEMW {
                    mask: LVIF_STATE,
                    item: 0,
                    sub_item: 0,
                    state: 0,
                    state_mask: LVIS_SELECTED,
                    text: null(),
                    text_max: 0,
                    image: 0,
                    lparam: 0,
                    indent: 0,
                    group_id: 0,
                    columns: 0,
                    pu_columns: std::ptr::null_mut(),
                    col_fmt: std::ptr::null_mut(),
                    group: 0,
                };
                send(other, LVM_SETITEMSTATE, usize::MAX, &none as *const _ as isize);
            }
            update_buttons();
        }
        NM_SETFOCUS => v(|vo| vo.active = page),
        NM_DBLCLK | NM_RETURN => {
            v(|vo| vo.active = page);
            play();
            update_buttons();
        }
        _ => {}
    }
}

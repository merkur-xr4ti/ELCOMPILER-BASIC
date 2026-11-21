//! ELCOMPILER's window without a console: the Compile tab (write BASIC with
//! syntax colouring and compile it) and the Voice ROM tab (see, play and edit
//! voice ROMs). A file given on the command line (or dropped on the program)
//! opens in it: a .bas in the Compile tab, a .bin or .rom in the Voice ROM tab.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    eprintln!("elcompiler-gui runs on Windows. Use elcompiler on the command line instead.");
    std::process::exit(1);
}

#[cfg(windows)]
fn main() {
    elcompiler::gui::run(std::env::args_os().nth(1).map(std::path::PathBuf::from));
}

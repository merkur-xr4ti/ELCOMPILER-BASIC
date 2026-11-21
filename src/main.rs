//! ELCOMPILER: compiles BASIC programs into a 64 KB program ROM for the
//! Elcotel Series 5 payphone board (Z180), to run in the emulator or burn
//! to a 27C512.

use elcompiler::compile;
use std::path::{Path, PathBuf};

fn usage() {
    println!("ELCOMPILER - BASIC for the Elcotel Series 5 payphone");
    println!();
    println!("  elcompiler program.bas [-o program.bin] [--list]");
    println!();
    println!("Writes a 64 KB program ROM (program.bin next to program.bas unless -o");
    println!("says otherwise). Put it in the emulator's rom folder, or open it from the");
    println!("FW ROM tab. --list also writes program.lst: the assembly with addresses.");
    #[cfg(windows)]
    {
        println!();
        println!("Started with nothing after it (or double-clicked), elcompiler opens its");
        println!("window: a Compile tab and a Voice ROM tab to see and edit voice ROMs.");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    // no arguments (double-clicked, say): open the window
    #[cfg(windows)]
    if args.len() == 1 {
        elcompiler::gui::hide_own_console();
        elcompiler::gui::run(None);
        return;
    }
    let mut input: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut list = false;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "-o" if i + 1 < args.len() => {
                output = Some(PathBuf::from(&args[i + 1]));
                i += 1;
            }
            "--list" => list = true,
            "-h" | "--help" => {
                usage();
                return;
            }
            a if input.is_none() && !a.starts_with('-') => input = Some(PathBuf::from(a)),
            a => {
                eprintln!("Don't know what {} means.", a);
                usage();
                std::process::exit(2);
            }
        }
        i += 1;
    }
    let Some(input) = input else {
        usage();
        // options but no program: say what's needed
        std::process::exit(2);
    };
    let ok = run(&input, output, list);
    if !ok {
        std::process::exit(1);
    }
}

fn run(input: &Path, output: Option<PathBuf>, list: bool) -> bool {
    let src = match std::fs::read(input) {
        Ok(b) => String::from_utf8_lossy(&b).into_owned(),
        Err(e) => {
            eprintln!("Can't read {}: {}", input.display(), e);
            return false;
        }
    };
    let name = input.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "PROGRAM".into());
    match compile(&src, &name) {
        Ok((image, _asm, listing, code)) => {
            let out = output.unwrap_or_else(|| input.with_extension("bin"));
            if let Err(e) = std::fs::write(&out, &image) {
                eprintln!("Can't write {}: {}", out.display(), e);
                return false;
            }
            println!("{}: {} bytes of program, ROM written to {}", input.display(), code, out.display());
            if list {
                let lst = out.with_extension("lst");
                if let Err(e) = std::fs::write(&lst, listing) {
                    eprintln!("Can't write {}: {}", lst.display(), e);
                    return false;
                }
                println!("Listing written to {}", lst.display());
            }
            true
        }
        Err(e) => {
            eprintln!("{}: {}", input.display(), e);
            false
        }
    }
}

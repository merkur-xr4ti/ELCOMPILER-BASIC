//! ELCOMPILER: compiles BASIC programs into a 64 KB program ROM for the
//! Elcotel Series 5 payphone board (Z180), to run in the emulator or burn
//! to a 27C512.

use elcompiler::compile;
use std::path::{Path, PathBuf};

fn usage() {
    println!("ELCOMPILER - BASIC for the Elcotel Series 5 payphone");
    println!();
    println!("  elcompiler program.bas [-o program.bin] [--list] [--stock stock.bin]");
    println!("  elcompiler program.bas --v94 [--version 05.02.00] [-o program.v94] [--list]");
    println!();
    println!("Writes a 64 KB program ROM (program.bin next to program.bas unless -o");
    println!("says otherwise). Put it in the emulator's rom folder, or open it from the");
    println!("FW ROM tab. --list also writes program.lst: the assembly with addresses.");
    println!("--stock names your dump of the stock PCM 05.04.04 EPROM: the ROM then");
    println!("starts with the stock firmware's own start-up code (copied from it), and");
    println!("runs the program after it.");
    println!();
    println!("--v94 writes a PNM program file (a firmware update) instead: PNM Plus or");
    println!("the Payphone Network Manager sends it to a phone running the stock");
    println!("PCM 05.04.04 EPROM, which then runs the program in place of the EPROM's");
    println!("lower half. It also writes program.upgrade.bin, the 32 KB image itself.");
    println!("--version picks the version it claims, 05.01.07 to 05.02.02 (05.02.00 if");
    println!("not given): what the stock EPROM runs without Elcotel's page checks and");
    println!("what PNM and the Payphone Network Manager handle as one window.");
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
    let mut v94 = false;
    let mut stock: Option<PathBuf> = None;
    let mut version = elcompiler::UPGRADE_VERSION.to_string();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "-o" if i + 1 < args.len() => {
                output = Some(PathBuf::from(&args[i + 1]));
                i += 1;
            }
            "--list" => list = true,
            "--stock" if i + 1 < args.len() => {
                stock = Some(PathBuf::from(&args[i + 1]));
                i += 1;
            }
            "--v94" => v94 = true,
            "--version" if i + 1 < args.len() => {
                version = args[i + 1].clone();
                i += 1;
            }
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
    let ok = if v94 { run_v94(&input, output, list, &version) } else { run(&input, output, list, stock.as_deref()) };
    if !ok {
        std::process::exit(1);
    }
}

fn run(input: &Path, output: Option<PathBuf>, list: bool, stock: Option<&Path>) -> bool {
    let src = match std::fs::read(input) {
        Ok(b) => String::from_utf8_lossy(&b).into_owned(),
        Err(e) => {
            eprintln!("Can't read {}: {}", input.display(), e);
            return false;
        }
    };
    let name = input.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "PROGRAM".into());
    let stock_rom = match stock {
        Some(s) => match std::fs::read(s) {
            Ok(b) => Some(b),
            Err(e) => {
                eprintln!("Can't read the stock ROM {}: {}", s.display(), e);
                return false;
            }
        },
        None => None,
    };
    elcompiler::set_source_folder(input.parent().map(|p| p.to_path_buf()));
    let made = match &stock_rom {
        Some(b) => elcompiler::compile_stock_start(&src, &name, b),
        None => compile(&src, &name),
    };
    match made {
        Ok((image, _asm, listing, code)) => {
            let out = output.unwrap_or_else(|| input.with_extension("bin"));
            if let Err(e) = std::fs::write(&out, &image) {
                eprintln!("Can't write {}: {}", out.display(), e);
                return false;
            }
            println!("{}: {} bytes of program, ROM written to {}", input.display(), code, out.display());
            if let Some(s) = stock {
                println!("It starts with the stock firmware's start-up code from {}", s.display());
            }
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

/// --v94: a PNM program file carrying the program as an upgrade image.
fn run_v94(input: &Path, output: Option<PathBuf>, list: bool, version: &str) -> bool {
    let src = match std::fs::read(input) {
        Ok(b) => String::from_utf8_lossy(&b).into_owned(),
        Err(e) => {
            eprintln!("Can't read {}: {}", input.display(), e);
            return false;
        }
    };
    let name = input.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "PROGRAM".into());
    elcompiler::set_source_folder(input.parent().map(|p| p.to_path_buf()));
    let (image, asm, listing, free) = match elcompiler::compile_upgrade_as(&src, &name, version) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{}: {}", input.display(), e);
            return false;
        }
    };
    let file = match elcompiler::v94_file(&image) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("{}: {}", input.display(), e);
            return false;
        }
    };
    let out = output.unwrap_or_else(|| input.with_extension("v94"));
    let img = out.with_extension("upgrade.bin");
    for (path, bytes) in [(&out, &file), (&img, &image)] {
        if let Err(e) = std::fs::write(path, bytes) {
            eprintln!("Can't write {}: {}", path.display(), e);
            return false;
        }
    }
    println!(
        "{}: program file written to {} ({} bytes; the image claims PCM {}, {} bytes of it still free), image to {}",
        input.display(),
        out.display(),
        file.len(),
        String::from_utf8_lossy(&image[0x9C..0xA4]),
        free,
        img.display()
    );
    if let Some(w) = elcompiler::upgrade_warning(&asm) {
        println!("{}", w);
    }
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
//! ELCOMPILER: compiles BASIC programs into a 64 KB program ROM for the
//! Elcotel Series 5 payphone board (Z180), to run in the emulator or burn
//! to a 27C512. Shared by the command line (`elcompiler`) and the editor
//! (`elcompiler-gui`).

mod asm;
mod basic;
mod codegen;
#[cfg(windows)]
pub mod gui;
pub mod highlight;
pub mod voice;

const RUNTIME: &str = include_str!("runtime.asm");

/// Compile BASIC source into a ROM image, with the assembly and listing.
pub fn compile(src: &str, name: &str) -> Result<(Vec<u8>, String, String, usize), String> {
    let stmts = basic::parse(src)?;
    let program = codegen::Gen::new().program(&stmts, name)?;
    let full = format!("{}\n; ---- the compiled program ----\n{}", RUNTIME, program);
    let out = asm::assemble(&full)?;
    let end = (codegen::CODE_START as usize..out.used.len()).rev().find(|&a| out.used[a]).map(|a| a + 1).unwrap_or(codegen::CODE_START as usize);
    if end > 0xE000 {
        return Err(format!("the program is too big: it needs {} bytes of ROM and has {}", end - codegen::CODE_START as usize, 0xE000 - codegen::CODE_START));
    }
    Ok((out.image, full, out.listing, end - codegen::CODE_START as usize))
}

#[cfg(test)]
mod tests {
    use super::compile;

    #[test]
    fn examples_compile() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
        let mut n = 0;
        for f in std::fs::read_dir(dir).unwrap() {
            let p = f.unwrap().path();
            if p.extension().map(|e| e == "bas").unwrap_or(false) {
                let src = std::fs::read_to_string(&p).unwrap();
                compile(&src, "TEST").unwrap_or_else(|e| panic!("{}: {}", p.display(), e));
                n += 1;
            }
        }
        assert!(n > 0);
    }

    #[test]
    fn errors_name_the_line() {
        let e = compile("X = 1\nGOTO 50\n", "T").unwrap_err();
        assert!(e.contains("line 2") && e.contains("50"), "{}", e);
        let e = compile("FOR I = 1 TO 3\nPRINT I\n", "T").unwrap_err();
        assert!(e.contains("FOR without NEXT"), "{}", e);
        let e = compile("A$ = 5\n", "T").unwrap_err();
        assert!(e.contains("line 1"), "{}", e);
    }

    #[test]
    fn quiz_voice_rom_has_the_quiz_prompts() {
        // examples/quiz.bas plays SAY 0-17 and SAY 0-4, 1 from examples/quiz-voice.bin
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
        let rom = crate::voice::VoiceRom::load(&std::fs::read(dir.join("quiz-voice.bin")).unwrap()).unwrap();
        for (page, count) in [(0, 18), (1, 5)] {
            for n in 0..count {
                let p = rom.pages[page].prompt(n).unwrap_or_else(|| panic!("no prompt {} on page {}", n, page));
                assert!(crate::voice::seconds(p.len()) > 0.2, "prompt {} on page {} is too short", n, page);
            }
        }
        // and each recording is there to rebuild it from
        let wavs = std::fs::read_dir(dir.join("quiz-voice")).unwrap().filter(|e| e.as_ref().unwrap().path().extension().map(|x| x == "wav").unwrap_or(false)).count();
        assert_eq!(wavs, 18 + 5);
    }

    #[test]
    fn rom_layout() {
        let (img, _, _, _) = compile("PRINT \"HI\"\n", "HELLO").unwrap();
        assert_eq!(img.len(), 0x10000);
        assert_eq!(&img[0x98..0xA2], b"ELCOMPILER");
        assert_eq!(&img[0xA4..0xA9], b"HELLO");
        assert_eq!(img[0], 0xF3); // DI
    }
}

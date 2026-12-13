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

/// Where the program being compiled is: PROMPT's WAV files are found there.
pub use codegen::set_source_folder;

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

/// The version an upgrade image claims unless another is asked for.
pub const UPGRADE_VERSION: &str = "05.02.00";

/// The versions an upgrade may claim: 05.01.07 to 05.02.02. The stock EPROM
/// (PCM 05.04.04) runs an image of its own major version 05 marked up to
/// 05.02.02 after its start-up check (from 05.02.03 on it also wants page
/// checks only a real Elcotel file can pass), and PNM Plus and the Payphone
/// Network Manager handle 05.01.07 to 05.02.02 as one window (for a phone in
/// it they write the phone's own version into the header).
pub const UPGRADE_LOWEST: &str = "05.01.07";
pub const UPGRADE_HIGHEST: &str = "05.02.02";

/// A version as an upgrade may claim it ("05.02.00"), or why it can't.
pub fn check_upgrade_version(v: &str) -> Result<String, String> {
    let v = v.trim();
    let ok_form = v.len() == 8 && v.as_bytes()[2] == b'.' && v.as_bytes()[5] == b'.' && v.bytes().enumerate().all(|(i, c)| i == 2 || i == 5 || c.is_ascii_digit());
    if !ok_form {
        return Err(format!("{} is not a version like 05.02.00", v));
    }
    if !(UPGRADE_LOWEST..=UPGRADE_HIGHEST).contains(&v) {
        return Err(format!(
            "an update must claim a version from {} to {}: the stock 05.04.04 EPROM refuses another major version and wants Elcotel's own page checks from 05.02.03 on, and PNM and the Payphone Network Manager treat {} to {} as one window ({} is outside it)",
            UPGRADE_LOWEST, UPGRADE_HIGHEST, UPGRADE_LOWEST, UPGRADE_HIGHEST, v
        ));
    }
    Ok(v.to_string())
}

/// An upgrade image's way back to the stock firmware when the line rings.
/// The stock firmware answers PNM (and can take the next program) exactly as
/// if no program had been downloaded; when it has been idle for a while it
/// switches the board off, and the next wake-up runs the program again, or
/// the new one. The last step runs in RAM: clearing latch bit 6 swaps the
/// EPROM's lower half in for this image.
const HANDOVER: &str = "; ---- a ring: the stock firmware takes the call ----
RT_HANDOVER:
        LD HL,RT_DRINGS
        CALL RT_DCOUNT
        LD HL,0E000h        ; the stock firmware's resume mark: it switched itself off cleanly
        CALL RT_NVPEEK
        LD A,L
        CP 0C3h
        JR NZ,RT_HANDOV1
        LD HL,RT_DCLEAN
        CALL RT_DCOUNT
RT_HANDOV1:
        LD HL,0F038h        ; the rings it has counted towards answering
        CALL RT_NVPEEK
        LD A,(RT_DSCOUNT)
        CP L
        JR NC,RT_HANDOV2
        LD A,L
        LD (RT_DSCOUNT),A
RT_HANDOV2:
        LD A,0A5h           ; the next start looks at what the stock firmware left
        LD (RT_DHAND),A
        CALL RT_REST
        LD HL,0E019h        ; the stock firmware's copy of the latch (3E019)
        LD E,02h
        CALL RT_NVPOKE
        DI                  ; (NVPOKE lets interrupts in again)
        LD HL,RT_STOCK
        LD DE,RT_RXBUF
        LD BC,RT_STOCKEND-RT_STOCK
        LDIR
        JP RT_RXBUF
RT_STOCK:                   ; runs in RAM, so only relative jumps
        LD A,01h
        OUT (0A4h),A        ; the board latch can be written
        LD A,02h
        LD (0005h),A        ; latch: bit 6 off, the EPROM's lower half is back
        XOR A
        OUT (0A4h),A
        LD A,(00A0h)        ; is it the PCM 05.04.04 whose start-up this knows?
        SUB 34h
        JR NZ,RT_STOCK1
        LD HL,(00A2h)
        LD DE,3430h
        SBC HL,DE
        JR NZ,RT_STOCK1
        JP 3156h            ; its start-up, from where it has no downloaded program to run
RT_STOCK1:
        JP 0000h            ; another EPROM: an ordinary start
RT_STOCKEND:
";

/// Where an upgrade image's program must end: the trampoline starts here.
const TRAMPOLINE: usize = 0x7FEA;

/// The runtime, changed for an upgrade image: the stock EPROM's start-up
/// check wants `PCM 05.xx.xx` at 98, `ELCOTEL,` at B6 (its bytes sum to 34h),
/// the trampoline at 7FEA and the word sum at 7FFE, and starts the image at
/// 0008. The image sits in the low RAM (20000-27FFF) and replaces the
/// EPROM's lower half, so the variables move to battery RAM 38000-39CFF: the
/// stock firmware only puts the start of a program download there (while it
/// runs itself), and keeps its call records from 39D00 on.
/// A ring during SLEEP hands the phone to the stock firmware, still whole in
/// the EPROM, so PNM can call it and send another program.
fn upgrade_runtime(version: &str) -> Result<String, String> {
    let mut r = RUNTIME.to_string();
    let swaps = [
        (
            "        ORG 98h\n        DB \"ELCOMPILER  \"\n",
            format!(
                "        ORG 98h\n        DB \"PCM {}\"\n        ORG 0A4h\n        DB \"ELCOMPILER\",0\n        ORG 0B6h\n        DB \"ELCOTEL,\"\n\n; the stock EPROM's trampoline starts an upgrade image at 0008\n        ORG 8\n        JP RT_INIT\n",
                version
            ),
        ),
        (
            "        LD A,12h\n        OUT0 (38h),A        ; CBR: E000 -> physical 20000 (low RAM)\n",
            "        LD A,2Ah\n        OUT0 (38h),A        ; CBR: E000 -> physical 38000 (battery RAM: the low RAM holds this program)\n".to_string(),
        ),
        (
            "        LD SP,0             ; stack at the top of RAM\n",
            "        LD SP,0FD00h        ; physical 39D00: the stock firmware's call records start there\n".to_string(),
        ),
        (
            "        LD BC,1F7Fh\n        LD (HL),0\n",
            "        LD BC,1C7Fh\n        LD (HL),0\n".to_string(),
        ),
        ("RT_RINGS:                   ; a ring while SLEEP looks: back to the program\n        RET\n", "RT_RINGS:                   ; a ring: the stock firmware takes the call\n        JP RT_HANDOVER\n".to_string()),
        ("; ---- the modem's registers ----\n", format!("{}\n; ---- the modem's registers ----\n", HANDOVER)),
        (
            "        LD A,02h            ; the latch value\n        LD (0005h),A        ; latch: the ordinary board lines (02, as stock at start)\n",
            "        LD A,60h            ; the latch value\n        LD (0005h),A        ; latch 60h, as stock when it runs a downloaded program (3169): bit 6 keeps this image in place of the EPROM's lower half\n".to_string(),
        ),
    ];
    for (from, to) in swaps {
        if !r.contains(from) {
            return Err("the runtime doesn't have the layout the upgrade image changes".into());
        }
        r = r.replacen(from, &to, 1);
    }
    // the stock EPROM's trampoline, the same instructions at the same place:
    // the start-up check jumps here in the EPROM, the latch then puts this
    // image in its place, and the same bytes carry on in the image
    r.push_str(
        "\n; ---- the trampoline (as in the stock EPROM at 7FEA) ----\n        ORG 7FEAh\n        LD A,01h\n        OUT (0A4h),A        ; the board latch can be written\n        LD A,40h\n        LD (0005h),A        ; latch bit 6: the low RAM replaces the EPROM's 0000-7FFF\n        LD (0E019h),A       ; the stock firmware's copy of the latch\n        SUB A\n        OUT (0A4h),A\n        JP 0008h\n",
    );
    Ok(r)
}

/// The parts of the stock PCM 05.04.04 program ROM a ROM built with
/// `compile_stock_start` runs at power-up, at their own addresses: its
/// reset entry (0000: NOP, DI, JP 2F3A), its first instructions (2F3A-2F64:
/// wait states, I = 0, IM 1, its memory map, the stack, the board latch) and
/// its hardware set-up routine (3369-33A1: refresh, the serial ports'
/// interrupts, the latches, IL 20h, ITC, the MSM6242 clock chip, ASCI1).
/// They are copied from the user's own stock ROM when the program is
/// compiled; none of the stock firmware is kept in this program.
const STOCK_PARTS: [(usize, usize); 3] = [(0x0000, 0x0005), (0x2F3A, 0x2F65), (0x3369, 0x33A2)];

/// Check a stock ROM is the PCM 05.04.04 these addresses are for.
fn check_stock(stock: &[u8]) -> Result<(), String> {
    if stock.len() != 0x10000 {
        return Err(format!("the stock ROM must be the 64 KB 27C512 dump ({} bytes given)", stock.len()));
    }
    if &stock[0x98..0xA4] != b"PCM 05.04.04" {
        let v: String = stock[0x98..0xA4].iter().map(|&b| if (32..127).contains(&b) { b as char } else { '.' }).collect();
        return Err(format!("the stock ROM must be PCM 05.04.04 (this one says {})", v.trim()));
    }
    let want: [(usize, &[u8]); 4] = [
        (0x0000, &[0x00, 0xF3, 0xC3, 0x3A, 0x2F]),
        (0x2F3A, &[0x3E, 0x7C, 0xED, 0x39, 0x32]),
        (0x2F65, &[0xDB, 0xA6]),
        (0x3369, &[0x97, 0xED, 0x39, 0x36]),
    ];
    for (at, bytes) in want {
        if &stock[at..at + bytes.len()] != bytes {
            return Err(format!("the stock ROM's start-up isn't where PCM 05.04.04 has it (at {:04X})", at));
        }
    }
    if stock[0x33A1] != 0xC9 {
        return Err("the stock ROM's hardware set-up (3369) doesn't end where PCM 05.04.04's does".into());
    }
    Ok(())
}

/// Whether a stock ROM dump can give a compiled ROM its start-up code.
pub fn stock_start_check(stock: &[u8]) -> Result<(), String> {
    check_stock(stock)
}

/// Compile BASIC into a 64 KB ROM that starts with the stock firmware's own
/// start-up code (copied from `stock`, the PCM 05.04.04 dump): at power-up
/// the Z180 runs the stock 0000 and 2F3A-2F64 as they are, then, where the
/// stock firmware would go on to check for an update, a jump to this
/// program, which calls the stock hardware set-up (3369), takes over the
/// memory map, clears its RAM and starts the compiled program.
pub fn compile_stock_start(src: &str, name: &str, stock: &[u8]) -> Result<(Vec<u8>, String, String, usize), String> {
    check_stock(stock)?;
    let entry = "        ORG 0\n        DI\n        JP RT_INIT\n";
    if !RUNTIME.contains(entry) {
        return Err("the runtime doesn't have the start the stock start-up replaces".into());
    }
    let glue = "
; ---- after the stock firmware's own start-up ----
; The stock 0000 (NOP, DI, JP 2F3A) and 2F3A-2F64 are copied in from the
; stock ROM: wait states, I = 0, IM 1, its memory map, its stack at FC52 and
; the board latch 02. Where the stock firmware then checks the program
; button and the update area, it comes here instead.
        ORG 2F65h
        JP RT_AFTER_STOCK
        ORG 2F70h
RT_AFTER_STOCK:
        CALL 3369h          ; the stock hardware set-up, copied in as it is
        LD A,0EEh
        OUT0 (3Ah),A        ; then this program's map: common area 1 from E000
        LD A,12h
        OUT0 (38h),A        ; CBR: E000 -> physical 20000 (low RAM)
        LD SP,0
        LD HL,0E000h        ; clear its RAM
        LD DE,0E001h
        LD BC,1FFFh
        LD (HL),0
        LDIR
        LD A,02h
        LD (RT_LATCH),A     ; the latch the stock start-up set
        LD (RT_LINE),A      ; not 0: RT_BOARD lets go of the line
        JP RT_INIT_OWN      ; the 10 ms tick, then the program
";
    let rt = format!("{}{}", RUNTIME.replacen(entry, "", 1), glue);
    let stmts = basic::parse(src)?;
    let program = codegen::Gen::new().program(&stmts, name)?;
    let full = format!("{}\n; ---- the compiled program ----\n{}", rt, program);
    let out = asm::assemble(&full)?;
    let mut image = out.image;
    for (from, to) in STOCK_PARTS {
        if let Some(a) = (from..to).find(|&a| out.used[a]) {
            return Err(format!("the program's ROM already uses {:04X}, where the stock start-up goes", a));
        }
        image[from..to].copy_from_slice(&stock[from..to]);
    }
    let end = (codegen::CODE_START as usize..out.used.len()).rev().find(|&a| out.used[a]).map(|a| a + 1).unwrap_or(codegen::CODE_START as usize);
    if end > 0xE000 {
        return Err(format!("the program is too big: it needs {} bytes of ROM and has {}", end - codegen::CODE_START as usize, 0xE000 - codegen::CODE_START));
    }
    Ok((image, full, out.listing, end - codegen::CODE_START as usize))
}

/// The start-up check's sum: the 16-bit little-endian words of 0000-7FFD.
pub fn upgrade_sum(img: &[u8]) -> u16 {
    img[..0x7FFE].chunks(2).fold(0u16, |a, w| a.wrapping_add(u16::from_le_bytes([w[0], w[1]])))
}

/// Compile BASIC source into a 32 KB upgrade image: the program in the
/// place of the stock EPROM's lower half, for a PNM program file (.V94).
/// Returns the image, the assembly, the listing and the bytes still free.
pub fn compile_upgrade(src: &str, name: &str) -> Result<(Vec<u8>, String, String, usize), String> {
    compile_upgrade_as(src, name, UPGRADE_VERSION)
}

/// compile_upgrade, claiming `version` (05.01.07 to 05.02.02).
pub fn compile_upgrade_as(src: &str, name: &str, version: &str) -> Result<(Vec<u8>, String, String, usize), String> {
    let version = check_upgrade_version(version)?;
    let stmts = basic::parse(src)?;
    let program = codegen::Gen::new().program_for(&stmts, name, true)?;
    let full = format!("{}\n; ---- the compiled program ----\n{}", upgrade_runtime(&version)?, program);
    let out = asm::assemble(&full).map_err(|e| {
        if e.contains("no room") || e.contains("already used") {
            "the program is too big for an upgrade file: it must fit in the 32 KB the phone's low RAM holds, with the runtime (about 24 KB for the program)".to_string()
        } else {
            e
        }
    })?;
    let past = (TRAMPOLINE + 18..0x10000).filter(|&a| out.used[a]).count();
    if past > 0 {
        return Err(format!("the program is too big for an upgrade file: {} bytes more than the 32 KB image holds", past));
    }
    // unused bytes 0: the program file's zero-run packing then shortens the call
    let mut img: Vec<u8> = (0..0x8000).map(|a| if out.used[a] { out.image[a] } else { 0 }).collect();
    let s = upgrade_sum(&img);
    img[0x7FFE] = s as u8;
    img[0x7FFF] = (s >> 8) as u8;
    let free = (0..TRAMPOLINE).filter(|&a| !out.used[a]).count();
    Ok((img, full, out.listing, free))
}

/// What to know before sending an update file made from this assembly
/// (`compile_upgrade`'s second part): without SLEEP the program never hands
/// a call to the stock firmware, so no other program can be sent after it.
pub fn upgrade_warning(asm: &str) -> Option<&'static str> {
    if asm.contains("CALL RT_SLEEP") {
        return None;
    }
    Some("Careful: this program has no SLEEP, so once it's on a phone you can't call the phone to send it another program. Put SLEEP in the loop that waits for the handset (DO WHILE ONHOOK / SLEEP / LOOP), as examples\\dial1234.bas does.")
}

/// The loader a program file brings. The stock firmware puts the file's
/// first 4 KB in battery RAM at 38000 and, once the rest has begun, calls
/// offset 100h (logical B100) after every block and once more when the last
/// byte is in. While bytes remain it keeps the board awake and hands the
/// block back to the firmware's receiver; at the end it answers the last
/// block, copies the image's first 256 bytes (kept at the start of this
/// part) into the low RAM at 20000 and restarts, and the EPROM's start-up
/// check then finds the program. The same as the Elcotel emulator's loader,
/// with which a whole download finishes there (Elcotel's own loader isn't
/// available).
const LOADER: &str = "
        ORG 0B100h
LD_ENTRY:
        LD HL,(0E02Ch)      ; bytes still to come
        LD A,H
        OR L
        JR Z,LD_DONE
        LD A,08h
        OUT0 (04h),A        ; ASCI0: receive interrupts only
        ; the firmware came here from inside its receiver (A947), just after
        ; staging and counting the block's last byte but before checking
        ; whether its 1 KB staging buffer (E03E) is full: go on at that check
        ; (A94D) with the receiver's stack as it is, so a full buffer is
        ; copied out before the next block comes
        LD HL,0A94Dh
        PUSH HL
        JP 35CEh            ; through the firmware's bank 25 restore
LD_DONE:
        DI
LD_TX:  IN0 A,(04h)
        AND 02h
        JR Z,LD_TX          ; wait for ASCI0 to take a byte
        LD A,06h
        OUT0 (06h),A        ; 06: the last block is in
        LD BC,0
LD_LET: DEC BC
        LD A,B
        OR C
        JR NZ,LD_LET        ; let it go out
        LD A,01h
        OUT (0A4h),A
        LD A,12h
        LD (0005h),A        ; latch bits 4 and 1: writing into the low RAM
        LD A,12h
        OUT0 (38h),A        ; CBR 12h: logical E000 = physical 20000
        LD HL,0B000h
        LD DE,0E000h
        LD BC,0100h
        LDIR                ; the image's first 256 bytes
        LD A,02h
        LD (0005h),A
        XOR A
        OUT (0A4h),A
        ; jumping to 0000 isn't a reset: the on-chip peripherals keep running,
        ; so stop DMA, the serial ports' interrupts and the timers first
        OUT0 (30h),A        ; DSTAT: both DMA channels off
        OUT0 (04h),A        ; STAT0: ASCI0 interrupts off
        OUT0 (05h),A        ; STAT1: ASCI1 interrupts off
        OUT0 (10h),A        ; TCR: both timers stopped, their interrupts off
        JP 0000h            ; start again: the start-up check finds it
";

/// PNM's zero-run packing: `00 n` is n zero bytes.
fn pack_zero_runs(body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(body.len());
    let mut zeros = 0u32;
    for &b in body {
        if b == 0 {
            zeros += 1;
            if zeros == 255 {
                out.extend_from_slice(&[0, 255]);
                zeros = 0;
            }
        } else {
            if zeros > 0 {
                out.extend_from_slice(&[0, zeros as u8]);
                zeros = 0;
            }
            out.push(b);
        }
    }
    if zeros > 0 {
        out.extend_from_slice(&[0, zeros as u8]);
    }
    out
}

/// A PNM program file (.V94) carrying an upgrade image: a 168-byte header
/// (byte 2 = 2: a program; byte 5 = 80h; bytes 8-9 the model, `LP` for the
/// Series 5; bytes 10-15 the version digits, whose `05` the firmware
/// compares with its own), then the body packed with zero runs: 4 KB for
/// battery RAM at 38000 (the image's first 256 bytes, then the loader at
/// 100h) and 7F00h bytes for the low RAM at 20100-27FFF.
pub fn v94_file(image: &[u8]) -> Result<Vec<u8>, String> {
    if image.len() != 0x8000 {
        return Err("an upgrade image is 32 KB".into());
    }
    let loader = asm::assemble(LOADER)?;
    let code: Vec<u8> = (0xB100..0xC000).take_while(|&a| loader.used[a]).map(|a| loader.image[a]).collect();
    let mut h = vec![0u8; 168];
    h[2] = 2;
    h[5] = 0x80;
    h[8] = b'L';
    h[9] = b'P';
    // the header's version digits are the image's own, so the two always agree
    let text = String::from_utf8_lossy(&image[0x9C..0xA4]).into_owned();
    let version = check_upgrade_version(&text).map_err(|e| format!("the image's version: {}", e))?;
    let digits: Vec<u8> = version.bytes().filter(|c| c.is_ascii_digit()).collect();
    h[10..16].copy_from_slice(&digits);
    let mut body = vec![0u8; 0x1000];
    body[..0x100].copy_from_slice(&image[..0x100]);
    body[0x100..0x100 + code.len()].copy_from_slice(&code);
    // the first part must not end in a run of zeros: when the switch to the
    // second part (AB44) comes inside one, the firmware's receiver stores one
    // zero twice, the image lands a byte late and the end is refused (19)
    body[0xFFF] = 0xFF;
    body.extend_from_slice(&image[0x100..0x8000]);
    let mut f = h;
    f.extend_from_slice(&pack_zero_runs(&body));
    Ok(f)
}

#[cfg(test)]
mod tests {
    use super::compile;

    #[test]
    fn examples_compile() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
        super::set_source_folder(Some(dir.clone())); // their PROMPT recordings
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

    /// Undo PNM's zero-run packing (00 n = n zeros), as the phone does.
    fn unpack(b: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < b.len() {
            if b[i] == 0 && i + 1 < b.len() {
                out.extend(std::iter::repeat_n(0, b[i + 1] as usize));
                i += 2;
            } else {
                out.push(b[i]);
                i += 1;
            }
        }
        out
    }

    #[test]
    fn upgrade_image_has_what_the_stock_eprom_checks() {
        let (img, _, _, free) = super::compile_upgrade("PRINT \"HI\"\nSAY 3\n", "T").unwrap();
        assert_eq!(img.len(), 0x8000);
        assert_eq!(&img[0x98..0xA4], b"PCM 05.02.00");
        assert_eq!(&img[0xB6..0xBE], b"ELCOTEL,");
        assert_eq!(img[0xB6..0xBE].iter().fold(0u8, |a, b| a.wrapping_add(*b)), 0x34);
        assert_eq!(img[8], 0xC3, "0008 jumps to the start");
        assert_eq!(&img[0x7FEA..0x7FFC], &[0x3E, 0x01, 0xD3, 0xA4, 0x3E, 0x40, 0x32, 0x05, 0x00, 0x32, 0x19, 0xE0, 0x97, 0xD3, 0xA4, 0xC3, 0x08, 0x00]);
        assert_eq!(super::upgrade_sum(&img), u16::from_le_bytes([img[0x7FFE], img[0x7FFF]]));
        assert!(img.windows(5).any(|w| w == [0x3E, 0x2A, 0xED, 0x39, 0x38]), "RAM moved to battery RAM (CBR 2Ah)");
        assert!(free > 20000, "{} bytes free", free);
        // SAY stays at 63A3, where the emulator watches for prompts
        let (rom, _, _, _) = super::compile("SAY 3\n", "T").unwrap();
        assert_eq!(&img[0x63A3..0x63B0], &rom[0x63A3..0x63B0]);
    }

    /// A stand-in for the stock PCM 05.04.04 dump (which isn't part of this
    /// project): its marks where the real one has them, other bytes made up.
    fn fake_stock() -> Vec<u8> {
        let mut s: Vec<u8> = (0..0x10000).map(|i| (i * 7 + 3) as u8).collect();
        s[0x98..0xA4].copy_from_slice(b"PCM 05.04.04");
        s[0..5].copy_from_slice(&[0x00, 0xF3, 0xC3, 0x3A, 0x2F]);
        s[0x2F3A..0x2F3F].copy_from_slice(&[0x3E, 0x7C, 0xED, 0x39, 0x32]);
        s[0x2F65..0x2F67].copy_from_slice(&[0xDB, 0xA6]);
        s[0x3369..0x336D].copy_from_slice(&[0x97, 0xED, 0x39, 0x36]);
        s[0x33A1] = 0xC9;
        s
    }

    #[test]
    fn a_rom_can_start_with_the_stock_start_up() {
        let stock = fake_stock();
        let (rom, _, _, _) = super::compile_stock_start("PRINT 1\n", "T", &stock).unwrap();
        for (from, to) in super::STOCK_PARTS {
            assert_eq!(&rom[from..to], &stock[from..to], "stock bytes {:04X}-{:04X}", from, to);
        }
        assert_eq!(rom[0x2F65], 0xC3, "the hand-over: JP");
        let to = u16::from_le_bytes([rom[0x2F66], rom[0x2F67]]) as usize;
        assert_eq!(&rom[to..to + 3], &[0xCD, 0x69, 0x33], "it calls the stock 3369 first");
        assert_eq!(&rom[0x98..0xA2], b"ELCOMPILER", "still shown as an ELCOMPILER program");
        // anything else is refused
        let mut other = stock.clone();
        other[0x9C..0xA4].copy_from_slice(b"05.09.00");
        assert!(super::compile_stock_start("PRINT 1\n", "T", &other).is_err());
        assert!(super::compile_stock_start("PRINT 1\n", "T", &stock[..0x8000]).is_err());
        // the firmware rewrite fits around it
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples").join("elcotel.bas");
        let src = std::fs::read_to_string(p).unwrap();
        assert!(super::compile_stock_start(&src, "ELCOTEL", &stock).is_ok());
    }

    #[test]
    fn the_assembler_refuses_what_the_z180_traps_on() {
        use super::asm::z180_has;
        // documented: kept
        for ok in [&[0x00u8][..], &[0xCB, 0x27], &[0xED, 0x39, 0x32], &[0xED, 0x4C], &[0xED, 0x76], &[0xDD, 0x21, 0, 0], &[0xDD, 0x7E, 5], &[0xDD, 0xCB, 2, 0x46], &[0xFD, 0xE9], &[0xED, 0xB0]] {
            assert!(z180_has(ok), "{:02X?}", ok);
        }
        // undocumented: a Z180 stops with a TRAP
        for bad in [&[0xCB, 0x30][..], &[0xCB, 0x37], &[0xDD, 0x24], &[0xFD, 0x7C], &[0xDD, 0x64], &[0xDD, 0xCB, 2, 0x00], &[0xDD, 0xCB, 2, 0x36], &[0xED, 0x54], &[0xED, 0x55], &[0xED, 0x4E], &[0xED, 0x70], &[0xED, 0x77], &[0xED, 0x7F], &[0xED, 0x02], &[0xDD, 0xED]] {
            assert!(!z180_has(bad), "{:02X?}", bad);
        }
    }

    #[test]
    fn start_up_does_what_the_stock_firmware_does_first() {        let has = |img: &[u8], b: &[u8]| img.windows(b.len()).any(|w| w == b);
        let (rom, _, _, _) = compile("PRINT 1\n", "T").unwrap();
        let (upg, _, _, _) = super::compile_upgrade("PRINT 1\n", "T").unwrap();
        for img in [&rom[..0x8000], &upg[..]] {
            assert!(has(img, &[0xF3, 0x3E, 0x7C, 0xED, 0x39, 0x32]), "DI, then DCNTL 7Ch");
            assert!(has(img, &[0xED, 0x56]), "IM 1");
            assert!(has(img, &[0x3E, 0x20, 0xED, 0x39, 0x33]), "IL 20h");
            assert!(has(img, &[0x3E, 0x02, 0xED, 0x39, 0x34]), "ITC: INT1 on");
            assert!(has(img, &[0x3E, 0x02, 0xD3, 0x8E]), "MSM6242 CE: 1/64 s interrupt");
            assert!(has(img, &[0x3E, 0x04, 0xD3, 0x8F]), "MSM6242 CF: 24-hour time");
            assert!(has(img, &[0x3E, 0x64, 0xED, 0x39, 0x01]), "CNTLA1 64h");
            // the INT1 vector at 0020h points at the clock chip's handler
            let v = u16::from_le_bytes([img[0x20], img[0x21]]) as usize;
            assert_eq!(&img[v..v + 2], &[0xF5, 0xE5], "PUSH AF, PUSH HL");
        }
        assert!(has(&rom, &[0x3E, 0x02, 0x32, 0x05, 0x00]), "a ROM sets the latch to 02");
        assert!(has(&upg, &[0x3E, 0x60, 0x32, 0x05, 0x00]), "an upgrade sets it to 60h, as stock for a downloaded program");
    }

    #[test]
    fn a_program_sets_the_boards_outputs_and_can_sleep() {
        let src = "DO WHILE ONHOOK\nSLEEP\nLOOP\n";
        let has = |img: &[u8], b: &[u8]| img.windows(b.len()).any(|w| w == b);
        let (rom, _, _, _) = compile(src, "T").unwrap();
        let (upg, _, _, _) = super::compile_upgrade(src, "T").unwrap();
        for img in [&rom[..0x8000], &upg[..]] {
            assert!(has(img, &[0x3E, 0x92, 0x32, 0x05, 0xE0, 0xD3, 0xA8]), "A8 = 92h, as stock at 3328");
            assert!(has(img, &[0x3E, 0xA1, 0x32, 0x09, 0xE0, 0xD3, 0x60]), "port 60 = A1h, as stock at 3404");
            assert!(has(img, &[0x3E, 0x0E, 0xD3, 0x8E]), "the clock chip to its hourly pulse");
        }
    }

    #[test]
    fn a_flickering_hook_switch_does_not_click_the_line() {
        let has = |img: &[u8], b: &[u8]| img.windows(b.len()).any(|w| w == b);
        let src = "DO WHILE ONHOOK\nSLEEP\nLOOP\n";
        let (rom, _, _, _) = compile(src, "T").unwrap();
        let (upg, _, _, _) = super::compile_upgrade(src, "T").unwrap();
        for img in [&rom[..0x8000], &upg[..]] {
            // LD A,(RT_HOOKHOLD) / OR A / JR NZ; INC (HL) / LD A,(HL) / CP 7
            assert!(has(img, &[0x3A, 0x37, 0xE0, 0xB7, 0x20]), "not believed just after the line goes on or off");
            assert!(has(img, &[0x34, 0x7E, 0xFE, 0x07]), "nor before 7 ticks in a row");
            let hold = [0x3E, 0x1E, 0x32, 0x37, 0xE0, 0xC9];
            let at = img.windows(6).position(|w| w == hold).expect("RT_HOLD") as u16;
            let call = [0xCD, at as u8, (at >> 8) as u8];
            for line in [&[0x3E, 0x01, 0x32, 0x1A, 0xE0, 0xDB, 0xB0][..], &[0xAF, 0x32, 0x1A, 0xE0, 0xDB, 0xA8]] {
                assert!(has(img, &[&call[..], line].concat()), "the line on and off start it");
            }
        }
    }

    #[test]
    fn sleep_switches_off_as_the_stock_firmware_does() {
        let src = "DO WHILE ONHOOK\nSLEEP\nLOOP\n";
        let at = |img: &[u8], b: &[u8]| img.windows(b.len()).position(|w| w == b);
        let (rom, _, _, _) = compile(src, "T").unwrap();
        let (upg, _, _, _) = super::compile_upgrade(src, "T").unwrap();
        for img in [&rom[..0x8000], &upg[..]] {
            // a start with nobody there looks before the RAM is cleared and
            // before anything on the board is switched on
            let start = at(img, &[0xF3, 0x3E, 0x7C, 0xED, 0x39, 0x32]).expect("RT_INIT");
            let call = start + at(&img[start..], &[0xCD]).expect("a call");
            let quiet = u16::from_le_bytes([img[call + 1], img[call + 2]]) as usize;
            assert_eq!(&img[quiet..quiet + 4], &[0x2A, 0x3E, 0xE0, 0x7D], "RT_QUIET first, keeping the ring input's rest level");
            assert!(!img[start..call].contains(&0xD3), "no output before it");
            // the power goes off from RAM with the latch at 02, as stock
            let off = at(img, &[0x3E, 0x01, 0xD3, 0xA4, 0x3E, 0x02, 0x32, 0x05, 0x00, 0xAF, 0xD3, 0xA4, 0x3E, 0x20, 0xED, 0x39, 0x3F]).expect("latch 02, ICR, then B8");
            assert_eq!(&img[off + 20..off + 24], &[0xDB, 0xB8, 0xDB, 0xA0], "B8 (stock 2DC1), and A0 for the watchdog");
            assert!(at(&img[off..off + 128], &[0xAF, 0xED, 0x39, 0x3F, 0xC3, 0x00, 0x00]).is_some(), "power that stays on: a start through the EPROM on a lift or a ring");
            assert!(at(img, &[0x21, 0xA5, 0x5A, 0x22, 0x32, 0xE0]).is_some(), "SLEEP leaves its mark");
            assert!(at(img, &[0xF5, 0xE5, 0xDB, 0xA0, 0xDB, 0x8D]).is_some(), "port A0 read at every clock tick, as stock at 3F8F");
        }        // only a ring that lasts hands the phone to the stock firmware, and only
        // one away from the level the ring input rests at, which is learned
        // (a board whose input rests high must not take every start for a call)
        for (img, then) in [(&rom[..0x8000], 0xC9), (&upg[..], 0xC3)] {
            // away looks count only once the input was seen at rest: a level
            // that has moved and stays isn't a ring (it clicked a real phone)
            assert!(at(img, &[0x7A, 0xFE, 0x03, 0x38]).is_some(), "the input seen at rest first");
            let j = at(img, &[0x79, 0xFE, 20, 0xD2]).expect("then 0.2 s of ringing");
            let rings = u16::from_le_bytes([img[j + 4], img[j + 5]]) as usize;
            assert_eq!(img[rings], then, "a ring: back to the program, or to the stock firmware");
            assert!(at(img, &[0xE5, 0x21, 0x3F, 0xE0, 0xDB, 0x60, 0xAE, 0xE6, 0x08, 0xE1, 0xC9]).is_some(), "ringing = away from the rest level");
            assert!(at(img, &[0x3A, 0x3F, 0xE0, 0xA8, 0xE6, 0x08]).is_some(), "RINGING and the tick too");
        }
    }

    #[test]
    fn the_board_keeps_count_of_what_it_did() {
        let has = |img: &[u8], b: &[u8]| img.windows(b.len()).any(|w| w == b);
        let src = "DO WHILE ONHOOK\nSLEEP\nLOOP\n";
        let (rom, _, _, _) = compile(src, "T").unwrap();
        let (upg, _, _, _) = super::compile_upgrade(src, "T").unwrap();
        for (img, end) in [(&rom[..0x8000], 0x1Fu8), (&upg[..], 0x1C)] {
            // the RAM clear leaves E060-E06F: E000-E05F, then E070 to the end
            assert!(has(img, &[0x21, 0x00, 0xE0, 0x11, 0x01, 0xE0, 0x01, 0x5F, 0x00, 0x36, 0x00, 0xED, 0xB0]), "E000-E05F");
            assert!(has(img, &[0x21, 0x80, 0xE0, 0x11, 0x81, 0xE0, 0x01, 0x7F, end, 0x36, 0x00, 0xED, 0xB0]), "E080 on");
            assert!(has(img, &[0x21, 0x62, 0xE0, 0x34, 0x20, 0x01, 0x35]), "every start counted");
            assert!(has(img, &[0x21, 0x66, 0xE0, 0x34, 0x20, 0x01, 0x35]), "a switch-off that didn't take counted");
        }
        assert!(has(&upg, &[0x21, 0x68, 0xE0, 0xCD]), "a ring handed to the stock firmware counted");
    }
    #[test]
    fn a_ring_that_woke_the_board_is_handed_over_in_its_first_burst() {
        let has = |img: &[u8], b: &[u8]| img.windows(b.len()).any(|w| w == b);
        let src = "DO WHILE ONHOOK\nSLEEP\nLOOP\n";
        let (rom, _, _, _) = compile(src, "T").unwrap();
        let (upg, _, _, _) = super::compile_upgrade(src, "T").unwrap();
        for img in [&rom[..0x8000], &upg[..]] {
            // a start from SLEEP marks RT_WOKE (E03D) ...
            assert!(has(img, &[0x32, 0x1A, 0xE0, 0xEE, 0x01, 0x32, 0x3D, 0xE0]), "woken: RT_LINE 0 -> RT_WOKE 1");
            // ... and its first SLEEP takes the input as seen at rest (D = 3)
            assert!(has(img, &[0x21, 0x3D, 0xE0, 0x7E, 0x71, 0xB7, 0x28, 0x02, 0x16, 0x03]), "the burst under way counts");
            // a lift turns it off
            assert!(has(img, &[0xAF, 0x32, 0x3D, 0xE0, 0x3E, 0xFF]), "not after a use of the phone");
        }
    }
    #[test]
    fn two_wakes_close_together_are_taken_as_a_ring() {
        let has = |img: &[u8], b: &[u8]| img.windows(b.len()).any(|w| w == b);
        let src = "DO WHILE ONHOOK\nSLEEP\nLOOP\n";
        let (rom, _, _, _) = compile(src, "T").unwrap();
        let (upg, _, _, _) = super::compile_upgrade(src, "T").unwrap();
        for img in [&rom[..0x8000], &upg[..]] {
            // the last wake with the handset down is kept (E069 marker, E06A seconds) ...
            assert!(has(img, &[0x3A, 0x69, 0xE0, 0xFE, 0xA5]), "a wake before this one?");
            assert!(has(img, &[0x22, 0x6A, 0xE0, 0x3E, 0xA5, 0x32, 0x69, 0xE0]), "this wake kept for the next");
            // ... and one less than 10 seconds after it goes to RT_RINGS
            assert!(has(img, &[0x7D, 0xFE, 0x0A, 0x30]), "under 10 seconds apart");
            // every ring of the call: the wake is kept, so the next one 6 seconds on goes too
            assert!(has(img, &[0xE1, 0x22, 0x6A, 0xE0, 0xCD]), "handed to the ring handler, the chain kept");
            // the inputs at each start are kept for a program to read with PEEK
            assert!(has(img, &[0xDB, 0x60, 0x21, 0x6E, 0xE0, 0xB6, 0x77]), "port 60 ORed in at the start");
        }
        // a hand-over notes the stock firmware's resume mark and ring count
        assert!(has(&upg, &[0x21, 0x00, 0xE0, 0xCD]) && has(&upg, &[0x21, 0x38, 0xF0, 0xCD]), "3E000 and 3F038 read");
    }
    #[test]
    fn a_program_carries_its_own_prompts() {
        // a half-second tone as the program's prompt 3, played with SAY 3, 2
        let dir = std::env::temp_dir().join(format!("elcompiler-prompt-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let tone: Vec<f32> = (0..4000).map(|i| (i as f32 * 0.2).sin() * 0.5).collect();
        let wav = crate::voice::write_wav(&tone, 8000);
        std::fs::write(dir.join("tone.wav"), &wav).unwrap();
        let data = crate::voice::wav_to_prompt(&wav).unwrap();
        let src = "PROMPT 3, \"tone.wav\"\nSAY 3, 2\n";
        let find = |img: &[u8], b: &[u8]| img.windows(b.len()).position(|w| w == b);
        super::set_source_folder(Some(dir.clone()));
        for (img, bank, top) in [
            (super::compile_upgrade(src, "T").unwrap().0, 2u16, 0x8000usize),
            (super::compile(src, "T").unwrap().0, 0u16, 0xE000usize),
        ] {
            let at = find(&img, &data).expect("the sound is in the image");
            assert!(at + data.len() <= top);
            // the table: 3 empty entries, then prompt 3's start, length and bank
            let mut entry = vec![0u8; 18];
            for w in [at as u16, data.len() as u16, bank] {
                entry.extend_from_slice(&w.to_le_bytes());
            }
            assert!(find(&img, &entry).is_some(), "prompt 3's table entry");
        }
        assert!(super::compile("PROMPT 3, \"none.wav\"\n", "T").unwrap_err().contains("line 1: PROMPT 3"));
        assert!(super::compile("PROMPT 1, \"tone.wav\"\nPROMPT 1, \"tone.wav\"\n", "T").unwrap_err().contains("twice"));
        super::set_source_folder(None);
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn hour_and_minute_come_from_the_clock_chip() {
        let has = |img: &[u8], b: &[u8]| img.windows(b.len()).any(|w| w == b);
        let src = "PRINT HOUR; MINUTE\n";
        let (rom, _, _, _) = compile(src, "T").unwrap();
        let (upg, _, _, _) = super::compile_upgrade(src, "T").unwrap();
        for img in [&rom[..0x8000], &upg[..]] {
            assert!(has(img, &[0x0E, 0x84, 0x18]), "HOUR: the digits at 84h/85h");
            assert!(has(img, &[0x0E, 0x82, 0x06, 0x00]), "MINUTE: the digits at 82h/83h");
            // read until two reads agree
            assert!(has(img, &[0x5F, 0xCD]) && has(img, &[0xBB, 0x20]), "read twice and compared");
            // tens digit (3 bits) x 10 + units digit
            assert!(has(img, &[0x0C, 0xED, 0x78, 0x0D, 0xE6, 0x07, 0x57, 0x87, 0x87, 0x82, 0x87, 0x57, 0xED, 0x78, 0xE6, 0x0F, 0x82, 0xC9]), "two BCD digits");
        }
        assert!(compile("HOUR = 3\n", "T").is_err(), "HOUR is a word of the language");
    }
    #[test]
    fn a_prompt_leaves_the_board_as_it_found_it() {
        let has = |img: &[u8], b: &[u8]| img.windows(b.len()).any(|w| w == b);
        let src = "SAY 1\n";
        let (rom, _, _, _) = compile(src, "T").unwrap();
        let (upg, _, _, _) = super::compile_upgrade(src, "T").unwrap();
        for img in [&rom[..0x8000], &upg[..]] {
            assert!(has(img, &[0x3A, 0x09, 0xE0, 0x32, 0x38, 0xE0, 0xE6, 0xFE, 0xF6, 0x24]), "port 60 kept before the prompt");
            assert!(has(img, &[0x3A, 0x38, 0xE0, 0x32, 0x09, 0xE0, 0xD3, 0x60]), "and put back after it");
            assert!(has(img, &[0xED, 0x38, 0x10, 0xE6, 0x11, 0xED, 0x39, 0x10]), "timer 1's output pin back to A18");
        }
    }
    #[test]
    fn a_lifted_handset_is_put_on_the_line() {
        let has = |img: &[u8], b: &[u8]| img.windows(b.len()).any(|w| w == b);
        let src = "DO WHILE ONHOOK\nSLEEP\nLOOP\n";
        let (rom, _, _, _) = compile(src, "T").unwrap();
        let (upg, _, _, _) = super::compile_upgrade(src, "T").unwrap();
        for img in [&rom[..0x8000], &upg[..]] {
            assert!(has(img, &[0x3E, 0x01, 0x32, 0x1A, 0xE0, 0xDB, 0xB0, 0xC9]), "reading B0 takes the line, as stock at 2BFC");
            assert!(has(img, &[0xAF, 0x32, 0x1A, 0xE0, 0xDB, 0xA8, 0xE5, 0x2A, 0x00, 0xE0, 0x22, 0x76, 0xE0]), "reading A8 lets go of it, as stock at 2C09");
            assert!(has(img, &[0x3E, 0x05, 0x32, 0x1B, 0xE0, 0xC9]), "50 ms after the handset is lifted");
        }
    }

    #[test]
    fn a_dialled_call_connects_the_mouthpiece() {
        let has = |img: &[u8], b: &[u8]| img.windows(b.len()).any(|w| w == b);
        let src = "DO WHILE ONHOOK\nLOOP\nDIAL \"5551234\"\n";
        let (rom, _, _, _) = compile(src, "T").unwrap();
        let (upg, _, _, _) = super::compile_upgrade(src, "T").unwrap();
        for img in [&rom[..0x8000], &upg[..]] {
            // LD A,(RT_A0) / OR 0Bh / LD (RT_A0),A / OUT (A0h),A: earpiece and
            // mouthpiece on the line, as stock 2C4C and 2C60 leave A0 in a call
            assert!(has(img, &[0x3A, 0x12, 0xE0, 0xF6, 0x0B, 0x32, 0x12, 0xE0, 0xD3, 0xA0]));
            // ... and port 60 bit 2, as its prompts leave it
            assert!(has(img, &[0x3A, 0x09, 0xE0, 0xF6, 0x04, 0x32, 0x09, 0xE0, 0xD3, 0x60]));
            // a key in a call doesn't take the earpiece off the line
            assert!(has(img, &[0xCB, 0x4F, 0x20, 0x07, 0xE6, 0xF7, 0x32, 0x12, 0xE0, 0xD3, 0xA0]));
        }
    }

    #[test]
    fn coins_are_moved_the_way_the_stock_firmware_does() {
        let has = |img: &[u8], b: &[u8]| img.windows(b.len()).any(|w| w == b);
        // LD A,1 / LD (RT_COINUSE),A: the relay is charged at every lift
        let coins = [0x3E, 0x01, 0x32, 0x1F, 0xE0];
        for src in ["IF CREDIT > 0 THEN COLLECT\n", "REFUND\n"] {
            let (rom, _, _, _) = compile(src, "T").unwrap();
            let (upg, _, _, _) = super::compile_upgrade(src, "T").unwrap();
            for img in [&rom[..0x8000], &upg[..]] {
                assert!(has(img, &coins), "{}", src);
                assert!(has(img, &[0xF6, 0x08, 0xD3, 0x60, 0x3E, 0x04, 0xD3, 0xA2]), "the charge starts: port 60 bit 3, A2 bit 2 (stock D389)");
                assert!(has(img, &[0xDB, 0x61, 0xE6, 0x01]), "then port 61 bit 0 says when it's done (stock D39B)");
            }
        }
        // a program without them gets dial tone straight away
        let (rom, _, _, _) = compile("PRINT \"HI\"\n", "T").unwrap();
        assert!(!has(&rom[..0x8000], &coins));
    }

    #[test]
    fn an_update_hands_a_ring_to_the_stock_firmware() {
        let has = |img: &[u8], b: &[u8]| img.windows(b.len()).any(|w| w == b);
        let src = "DO WHILE ONHOOK\nSLEEP\nLOOP\n";
        let to_stock = [0xC3, 0x56, 0x31]; // JP 3156h
        let (upg, asm, _, _) = super::compile_upgrade(src, "T").unwrap();
        assert!(has(&upg, &to_stock));
        assert!(has(&upg, &[0x3E, 0x02, 0x32, 0x05, 0x00, 0xAF, 0xD3, 0xA4]), "latch bit 6 off: the EPROM's lower half is back");
        assert!(has(&upg, &[0x3E, 0x2A, 0xED, 0x39, 0x38]), "variables at 38000 ...");
        assert!(has(&upg, &[0x31, 0x00, 0xFD]), "... and the stack below 39D00, where the stock firmware's call records start");
        assert_eq!(super::upgrade_warning(&asm), None);
        // a ROM of its own has no stock firmware to hand over to
        let (rom, _, _, _) = compile(src, "T").unwrap();
        assert!(!has(&rom[..0x8000], &to_stock));
        // and a program that can't be called says so
        let (_, asm, _, _) = super::compile_upgrade("PRINT \"HI\"\n", "T").unwrap();
        assert!(super::upgrade_warning(&asm).is_some());
        // the smaller RAM is checked
        assert!(super::compile_upgrade("DIM A(2900)\nA(1) = 1\n", "T").is_ok());
        assert!(super::compile_upgrade("DIM A(3200)\nA(1) = 1\n", "T").unwrap_err().contains("bytes of RAM"));
    }

    #[test]
    fn update_versions_stay_in_the_window_the_manager_and_eprom_allow() {
        use super::{check_upgrade_version, compile_upgrade_as, v94_file};
        for ok in ["05.01.07", "05.02.00", "05.02.02"] {
            let (img, _, _, _) = compile_upgrade_as("PRINT 1\n", "T", ok).unwrap();
            assert_eq!(&img[0x9C..0xA4], ok.as_bytes());
            let f = v94_file(&img).unwrap();
            let digits: String = ok.chars().filter(|c| c.is_ascii_digit()).collect();
            assert_eq!(&f[10..16], digits.as_bytes(), "header and image agree");
        }
        for bad in ["05.01.06", "05.02.03", "05.04.04", "06.02.00", "5.2.0", "05-02-00"] {
            assert!(check_upgrade_version(bad).is_err(), "{} should be refused", bad);
            assert!(compile_upgrade_as("PRINT 1\n", "T", bad).is_err());
        }
        // the default is inside the window
        assert!(check_upgrade_version(super::UPGRADE_VERSION).is_ok());
    }

    #[test]
    fn v94_file_is_laid_out_as_pnm_and_the_firmware_read_it() {        let (img, _, _, _) = super::compile_upgrade("PRINT \"HI\"\n", "T").unwrap();
        let f = super::v94_file(&img).unwrap();
        // the header, as the payphone manager's program_info reads it
        assert!(f.len() > 168);
        assert_ne!(f[0], 6, "not a rate file");
        assert_eq!((f[1] < 0x80, f[2], f[5]), (true, 2, 0x80));
        assert_eq!(&f[8..10], b"LP");
        assert_eq!(&f[10..16], b"050200");
        // the body: 4 KB (the image's first 256 bytes, then the loader at
        // 100h, entered at B100), then the image's 0100-7FFF
        let body = unpack(&f[168..]);
        assert_eq!(body.len(), 0x1000 + 0x7F00);
        assert_eq!(&body[..0x100], &img[..0x100]);
        assert_eq!(&body[0x100..0x103], &[0x2A, 0x2C, 0xE0], "LD HL,(E02C) first");
        assert_eq!(&body[0x1000..], &img[0x100..]);
        assert_eq!(body[0xFFF], 0xFF, "the first part doesn't end in zeros");
        let at = (0x100..0x200).find(|&i| body[i..i + 3] == [0x21, 0x4D, 0xA9]).expect("LD HL,A94D");
        assert_eq!(&body[at + 3..at + 7], &[0xE5, 0xC3, 0xCE, 0x35], "PUSH HL, JP 35CE: on at A94D");
    }

    #[test]
    fn the_firmware_rewrite_fits_an_upgrade_image() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples").join("elcotel.bas");
        let src = std::fs::read_to_string(p).unwrap();
        let (img, _, _, _) = super::compile_upgrade(&src, "ELCOTEL").unwrap_or_else(|e| panic!("{}", e));
        // the SAY block at 63A3 stays where the stock layout has it, whether
        // the program flows around it or ends before it
        let (rom, _, _, _) = super::compile("SAY 3\n", "T").unwrap();
        assert_eq!(&img[0x63A3..0x63B0], &rom[0x63A3..0x63B0]);
    }

    #[test]
    fn conditions_and_constants_take_the_short_forms() {
        let (_, full, _, _) = compile("DIM V(3)\nIF A < B AND A <> 0 THEN PRINT 1\nX = 2 * 3 + 1\nY = X + 1\nV(2) = Y AND 255\n", "T").unwrap();
        let prog = full.split("; ---- the compiled program ----").nth(1).unwrap();
        // the comparisons jump on flags, without making -1 / 0
        assert!(!prog.contains("CALL RT_LT") && !prog.contains("CALL RT_NE"), "{}", prog);
        assert!(prog.contains("CALL RT_SCMP") && prog.contains("JP Z,"), "{}", prog);
        // 2 * 3 + 1 is worked out now, + 1 is INC, V(2) is a plain address
        assert!(prog.contains("LD HL,7") && !prog.contains("RT_MUL"), "{}", prog);
        assert!(prog.contains("INC HL") && prog.contains("A_V+4") && !prog.contains("RT_IDX"), "{}", prog);
        // AND 255 keeps the low byte and clears the high one
        assert!(prog.contains("LD H,0") && !prog.contains("AND D"), "{}", prog);
        // too big a number is refused, also inside a comparison
        assert!(compile("IF A > -40000 THEN PRINT 1\n", "T").is_err());
    }

    #[test]
    fn fixed_values_and_loops_take_the_short_forms() {
        let src = "DIM V(3)\nBASE = &H1000\nLATE = 5\nPRINT BASE + 2\nFOR I = 1 TO 10\nPRINT I\nNEXT\n\
                   FOR J = 9 TO 0 STEP -3\nPRINT J\nNEXT\nIF A$ = \"X\" THEN PRINT 1\nIF NOT Z THEN PRINT 2\n\
                   IF IN(&H60) AND 8 THEN PRINT 3\nV(1) = 4\nLATE = 6\nPRINT LATE\n";
        let (_, full, _, _) = compile(src, "T").unwrap();
        let prog = full.split("; ---- the compiled program ----").nth(1).unwrap();
        // BASE is set once, before anything jumps: BASE + 2 is worked out now
        // and BASE needs no RAM; LATE is set twice, so it stays a variable
        assert!(prog.contains("LD HL,4098") && !prog.contains("V_BASE"), "{}", prog);
        assert!(prog.contains("V_LATE"), "{}", prog);
        // fixed limits and steps: no stored step, no RT_FORCHK
        assert!(!prog.contains("F_STEP") && !prog.contains("F_LIM") && !prog.contains("RT_FORCHK"), "{}", prog);
        assert!(prog.contains("LD HL,10") && prog.contains("LD DE,65533"), "{}", prog);
        // a text compared with a constant: straight into DE, jump on Z
        assert!(prog.contains("CALL RT_SEQ\n        JP NZ,"), "{}", prog);
        // NOT Z: one test of FFFFh; IN(&H60) AND 8: one bit
        assert!(prog.contains("INC A") && prog.contains("BIT 3,L"), "{}", prog);
        // V(1) = 4 is stored like a variable
        assert!(prog.contains("LD (A_V+2),HL"), "{}", prog);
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
        // (a copy without the quiz example has nothing to check)
        let Ok(bytes) = std::fs::read(dir.join("quiz-voice.bin")) else { return };
        let rom = crate::voice::VoiceRom::load(&bytes).unwrap();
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

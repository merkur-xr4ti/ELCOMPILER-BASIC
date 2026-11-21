//! Builds examples/quiz-voice.bin, the voice ROM for quiz.bas, from the WAV
//! files in examples/quiz-voice (p<page>-<number>-<what>.wav):
//!
//!     cargo run --release --example quiz_voice
//!
//! Each recording loses the silence at its ends, long pauses are shortened
//! (the ROM holds only about 27 seconds a page), and it is resampled to
//! 19,200 Hz, brought to a steady loudness and coded as CVSD, like the
//! Voice ROM tab's "Replace with WAV". Unused space is FF, as on a blank EPROM.

use elcompiler::voice::{self, VoiceRom, PAGE, RATE, ROM_SIZE};
use std::path::Path;

/// 10 ms frames quieter than this (of the loudest sample) count as silence.
const QUIET: f32 = 0.03;
/// Pauses inside a recording are kept to at most this many 10 ms frames.
const LONGEST_PAUSE: usize = 15;

/// Trim the silence at both ends and shorten long pauses.
fn tighten(s: &[f32]) -> Vec<f32> {
    let frame = RATE as usize / 100;
    let peak = s.iter().fold(0f32, |m, v| m.max(v.abs()));
    if peak == 0.0 {
        return Vec::new();
    }
    let frames: Vec<&[f32]> = s.chunks(frame).collect();
    let loud: Vec<bool> = frames.iter().map(|f| f.iter().any(|v| v.abs() > QUIET * peak)).collect();
    let (Some(first), Some(last)) = (loud.iter().position(|&l| l), loud.iter().rposition(|&l| l)) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut quiet_run = 0;
    for i in first.saturating_sub(1)..=(last + 1).min(frames.len() - 1) {
        if loud[i] {
            quiet_run = 0;
        } else {
            quiet_run += 1;
            if quiet_run > LONGEST_PAUSE {
                continue;
            }
        }
        out.extend_from_slice(frames[i]);
    }
    out
}

fn main() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
    let mut files: Vec<_> = std::fs::read_dir(examples.join("quiz-voice"))
        .expect("the examples/quiz-voice folder")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().map(|e| e.eq_ignore_ascii_case("wav")).unwrap_or(false))
        .collect();
    files.sort();

    let mut rom = VoiceRom::load(&vec![0xFFu8; ROM_SIZE]).unwrap();
    for f in &files {
        let name = f.file_stem().unwrap().to_string_lossy().into_owned();
        // p<page>-<number>-...
        let page: usize = name[1..2].parse().unwrap_or_else(|_| panic!("{}: the name must start p0- or p1-", name));
        let n: usize = name[3..5].parse().unwrap_or_else(|_| panic!("{}: the name must start p<page>-<two digits>-", name));
        let (samples, rate) = voice::read_wav(&std::fs::read(f).unwrap()).unwrap_or_else(|e| panic!("{}: {}", name, e));
        let mut s = tighten(&voice::resample(&samples, rate, RATE));
        let peak = s.iter().fold(0f32, |m, v| m.max(v.abs()));
        for v in &mut s {
            *v *= 0.9 / peak.max(1e-4);
        }
        let data = voice::encode(&s);
        if let Err(e) = rom.pages[page].set_prompt(n, &data) {
            panic!("{} doesn't fit as prompt {} on page {}: {}", name, n, page, e);
        }
        println!("page {} prompt {:2}: {:5.2} s  {}", page, n, voice::seconds(data.len()), name);
    }
    for (p, page) in rom.pages.iter().enumerate() {
        println!("page {}: {} of {} bytes used, {:.1} s free", p, page.used(), PAGE, voice::seconds(page.free()));
    }
    let out = examples.join("quiz-voice.bin");
    std::fs::write(&out, rom.to_bytes()).unwrap();
    println!("wrote {}", out.display());
}

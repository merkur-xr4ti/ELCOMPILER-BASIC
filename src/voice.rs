//! Elcotel Series 5 voice ROMs (27C010, 128 KB): reading the prompt index,
//! CVSD sound, WAV files, and editing prompts.
//!
//! The ROM has two 64 KB pages (`SAY n` plays page 0, `SAY n, 1` page 1).
//! Each page starts with an index of 4-byte entries: start offset in the page
//! and length in bytes, both 16-bit little-endian. The number of entries is
//! the first entry's start / 4 (at most 128); an entry (0, 0) ends the list
//! and a length under 2 means an empty slot. The runtime's `SAY` reads entry
//! n at page offset n*4 and plays `length` bytes from `start`, so that layout
//! is kept: when the index has to grow, the sound data moves and every start
//! offset is updated. Sound is 1-bit CVSD, least significant bit first, at
//! 19,200 bits (samples) per second.

pub const RATE: u32 = 19_200;
pub const PAGE: usize = 0x10000;
pub const ROM_SIZE: usize = 2 * PAGE;
pub const MAX_ENTRIES: usize = 128;
/// The longest prompt an entry's 16-bit length can hold.
pub const MAX_PROMPT: usize = 0xFFFF;

// ---- CVSD ----

/// The integrator and step size, shared by the encoder and the decoder so the
/// encoder predicts exactly what the decoder will do.
#[derive(Clone)]
struct Slope {
    integ: f32,
    step: f32,
    hist: u8,
}

impl Slope {
    fn new() -> Slope {
        Slope { integ: 0.0, step: 0.006, hist: 0 }
    }

    fn push(&mut self, b: bool) -> f32 {
        self.hist = ((self.hist << 1) | b as u8) & 7;
        if self.hist == 0 || self.hist == 7 {
            self.step = (self.step + 0.018).min(0.22);
        } else {
            self.step = (self.step * 0.985).max(0.006);
        }
        self.integ = (self.integ * 0.990 + if b { self.step } else { -self.step }).clamp(-1.5, 1.5);
        self.integ
    }
}

/// Decode CVSD bytes (LSB first) into samples at 19,200 Hz, -1..1, as the
/// emulator does (MC34115-style integrator, two low-pass stages, DC block).
pub fn decode(data: &[u8]) -> Vec<f32> {
    let mut s = Slope::new();
    let (mut lp1, mut lp2, mut hp_in, mut hp_out) = (0f32, 0f32, 0f32, 0f32);
    let mut out = Vec::with_capacity(data.len() * 8);
    for &byte in data {
        for bit in 0..8 {
            let integ = s.push(byte >> bit & 1 != 0);
            lp1 += 0.55 * (integ - lp1);
            lp2 += 0.55 * (lp1 - lp2);
            let o = lp2 - hp_in + 0.995 * hp_out;
            hp_in = lp2;
            hp_out = o;
            out.push((o * 0.9).clamp(-1.0, 1.0));
        }
    }
    out
}

/// Encode samples at 19,200 Hz (-1..1) into CVSD bytes, LSB first. Each bit
/// says whether the decoder's integrator should go up to follow the sound.
pub fn encode(samples: &[f32]) -> Vec<u8> {
    let mut s = Slope::new();
    let mut out = Vec::with_capacity(samples.len().div_ceil(8));
    let mut byte = 0u8;
    let n = samples.len().div_ceil(8) * 8;
    for i in 0..n {
        // the decoder plays back about 0.9 x its integrator
        let target = (samples.get(i).copied().unwrap_or(0.0) / 0.9).clamp(-1.5, 1.5);
        let b = target > s.integ * 0.990;
        s.push(b);
        if b {
            byte |= 1 << (i % 8);
        }
        if i % 8 == 7 {
            out.push(byte);
            byte = 0;
        }
    }
    out
}

/// Seconds a prompt of this many bytes plays for.
pub fn seconds(bytes: usize) -> f64 {
    bytes as f64 * 8.0 / RATE as f64
}

// ---- WAV ----

fn u16le(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

fn u32le(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

/// Read a WAV file: PCM 8/16/24/32-bit or 32/64-bit float, any number of
/// channels (mixed down to one), any rate. Gives the samples and the rate.
pub fn read_wav(b: &[u8]) -> Result<(Vec<f32>, u32), String> {
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return Err("this is not a WAV file".into());
    }
    let mut fmt: Option<(u16, u16, u32, u16)> = None;
    let mut data: Option<&[u8]> = None;
    let mut p = 12;
    while p + 8 <= b.len() {
        let id = &b[p..p + 4];
        let size = u32le(b, p + 4) as usize;
        let body = &b[p + 8..(p + 8 + size).min(b.len())];
        if id == b"fmt " && body.len() >= 16 {
            let mut tag = u16le(body, 0);
            if tag == 0xFFFE && body.len() >= 26 {
                tag = u16le(body, 24); // WAVE_FORMAT_EXTENSIBLE: the sub-format
            }
            fmt = Some((tag, u16le(body, 2), u32le(body, 4), u16le(body, 14)));
        } else if id == b"data" {
            data = Some(body);
        }
        p += 8 + size + (size & 1);
    }
    let (tag, channels, rate, bits) = fmt.ok_or("the WAV file has no format chunk")?;
    let data = data.ok_or("the WAV file has no sound data")?;
    if channels == 0 || rate == 0 {
        return Err("the WAV file's format is damaged".into());
    }
    let width = (bits as usize).div_ceil(8);
    type Sample = Box<dyn Fn(&[u8]) -> f32>;
    let read: Sample = match (tag, bits) {
        (1, 8) => Box::new(|s: &[u8]| (s[0] as f32 - 128.0) / 128.0),
        (1, 16) => Box::new(|s: &[u8]| i16::from_le_bytes([s[0], s[1]]) as f32 / 32768.0),
        (1, 24) => Box::new(|s: &[u8]| (i32::from_le_bytes([0, s[0], s[1], s[2]]) >> 8) as f32 / 8_388_608.0),
        (1, 32) => Box::new(|s: &[u8]| i32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f32 / 2_147_483_648.0),
        (3, 32) => Box::new(|s: &[u8]| f32::from_le_bytes([s[0], s[1], s[2], s[3]])),
        (3, 64) => Box::new(|s: &[u8]| f64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]]) as f32),
        _ => return Err(format!("this WAV format isn't supported (format {}, {} bits); save it as 16-bit PCM", tag, bits)),
    };
    let frame = width * channels as usize;
    let samples = data
        .chunks_exact(frame)
        .map(|f| f.chunks_exact(width).map(&read).sum::<f32>() / channels as f32)
        .collect();
    Ok((samples, rate))
}

/// A 16-bit mono PCM WAV file.
pub fn write_wav(samples: &[f32], rate: u32) -> Vec<u8> {
    let data = samples.len() * 2;
    let mut b = Vec::with_capacity(44 + data);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data as u32).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes()); // PCM
    b.extend_from_slice(&1u16.to_le_bytes()); // mono
    b.extend_from_slice(&rate.to_le_bytes());
    b.extend_from_slice(&(rate * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&(data as u32).to_le_bytes());
    for s in samples {
        b.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes());
    }
    b
}

/// Change the sample rate. Going down, the sound is first averaged over each
/// output sample's span so higher pitches don't fold back as noise.
pub fn resample(x: &[f32], from: u32, to: u32) -> Vec<f32> {
    if x.is_empty() || from == to {
        return x.to_vec();
    }
    let ratio = from as f64 / to as f64;
    let smooth: Vec<f32> = if ratio > 1.0 {
        let w = ratio.round().max(1.0) as usize;
        let mut acc = 0f32;
        let mut out = Vec::with_capacity(x.len());
        for i in 0..x.len() {
            acc += x[i];
            if i >= w {
                acc -= x[i - w];
            }
            out.push(acc / (i + 1).min(w) as f32);
        }
        // the moving average lags by (w - 1) / 2 samples: undo that
        let shift = (w - 1) / 2;
        out.drain(..shift.min(out.len()));
        out
    } else {
        x.to_vec()
    };
    let n = ((smooth.len() as f64) / ratio).floor() as usize;
    (0..n)
        .map(|i| {
            let t = i as f64 * ratio;
            let k = t.floor() as usize;
            let f = (t - k as f64) as f32;
            let a = smooth[k.min(smooth.len() - 1)];
            let b = smooth[(k + 1).min(smooth.len() - 1)];
            a + (b - a) * f
        })
        .collect()
}

/// A WAV file made into prompt bytes: mixed to mono, resampled to 19,200 Hz,
/// brought to a steady loudness (peak 0.9) and CVSD-encoded.
pub fn wav_to_prompt(wav: &[u8]) -> Result<Vec<u8>, String> {
    let (samples, rate) = read_wav(wav)?;
    let mut s = resample(&samples, rate, RATE);
    let peak = s.iter().fold(0f32, |m, v| m.max(v.abs()));
    if peak > 1e-4 {
        for v in &mut s {
            *v *= 0.9 / peak;
        }
    }
    let data = encode(&s);
    if data.len() < 2 {
        return Err("the WAV file has (almost) no sound in it".into());
    }
    if data.len() > MAX_PROMPT {
        return Err(format!("the sound is {:.1} s long; a prompt can be at most {:.1} s", seconds(data.len()), seconds(MAX_PROMPT)));
    }
    Ok(data)
}

/// A prompt made into a WAV file (16-bit, 19,200 Hz), as the emulator plays it.
pub fn prompt_to_wav(data: &[u8]) -> Vec<u8> {
    write_wav(&decode(data), RATE)
}

// ---- the ROM ----

/// One index entry as stored: start offset in the page and length in bytes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Entry {
    pub start: u16,
    pub len: u16,
}

/// What an index slot holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slot {
    Empty,
    /// A prompt: start and length.
    Prompt(usize, usize),
    /// An entry pointing outside the page or into the index; it can't play right.
    Bad(usize, usize),
}

#[derive(Clone)]
pub struct Page {
    bytes: Vec<u8>,
    /// The index slots, `first entry's start / 4` of them (at most 128).
    pub entries: Vec<Entry>,
}

impl Page {
    pub fn parse(bytes: &[u8]) -> Page {
        assert_eq!(bytes.len(), PAGE);
        let first = Entry { start: u16le(bytes, 0), len: u16le(bytes, 2) };
        let count = if bytes.iter().all(|&b| b == 0xFF) { 0 } else { (first.start as usize / 4).min(MAX_ENTRIES) };
        let entries = (0..count).map(|i| Entry { start: u16le(bytes, i * 4), len: u16le(bytes, i * 4 + 2) }).collect();
        Page { bytes: bytes.to_vec(), entries }
    }

    fn index_size(&self) -> usize {
        self.entries.len() * 4
    }

    /// Slots from here on come after an entry (0, 0), which ends the list.
    fn end(&self) -> usize {
        self.entries.iter().position(|e| e.start == 0 && e.len == 0).unwrap_or(self.entries.len())
    }

    pub fn slot(&self, n: usize) -> Slot {
        if n >= self.end() {
            return Slot::Empty;
        }
        let e = self.entries[n];
        let (s, l) = (e.start as usize, e.len as usize);
        if l < 2 {
            Slot::Empty
        } else if s < self.index_size() || s + l > PAGE {
            Slot::Bad(s, l)
        } else {
            Slot::Prompt(s, l)
        }
    }

    /// The sound bytes of prompt n, if it has one.
    pub fn prompt(&self, n: usize) -> Option<&[u8]> {
        match self.slot(n) {
            Slot::Prompt(s, l) => Some(&self.bytes[s..s + l]),
            _ => None,
        }
    }

    /// The byte ranges prompts use, merged where they overlap, in page order.
    fn used_ranges(&self) -> Vec<(usize, usize)> {
        let mut r: Vec<(usize, usize)> = (0..self.entries.len())
            .filter_map(|n| match self.slot(n) {
                Slot::Prompt(s, l) => Some((s, s + l)),
                _ => None,
            })
            .collect();
        r.sort();
        let mut merged: Vec<(usize, usize)> = Vec::new();
        for (s, e) in r {
            match merged.last_mut() {
                Some(last) if s < last.1 => last.1 = last.1.max(e),
                _ => merged.push((s, e)),
            }
        }
        merged
    }

    /// Bytes the index and the prompts take.
    pub fn used(&self) -> usize {
        self.index_size() + self.used_ranges().iter().map(|(s, e)| e - s).sum::<usize>()
    }

    pub fn free(&self) -> usize {
        PAGE - self.used()
    }

    /// The first empty slot, or the next new one while the index has room.
    pub fn free_slot(&self) -> Option<usize> {
        (0..self.entries.len()).find(|&n| self.slot(n) == Slot::Empty).or(if self.entries.len() < MAX_ENTRIES { Some(self.entries.len()) } else { None })
    }

    /// Blank out (0xFF) bytes of `range` that no prompt or the index uses any more.
    fn erase_unused(&mut self, range: (usize, usize)) {
        let used = self.used_ranges();
        let index = self.index_size();
        let from = range.0.max(index);
        for (a, b) in self.bytes.iter_mut().enumerate().take(range.1).skip(from) {
            if !used.iter().any(|&(s, e)| a >= s && a < e) {
                *b = 0xFF;
            }
        }
    }

    /// An empty slot: it points just past the index, so it never reads as the
    /// (0, 0) end of the list and the first entry still gives the index size.
    fn empty_entry(&self) -> Entry {
        Entry { start: self.index_size() as u16, len: 0 }
    }

    /// Rebuild the page with the index at the top and the prompts packed
    /// after it, in their old order (overlapping prompts stay overlapped), with
    /// `reserve` bytes kept free first for a new prompt 0. Returns where the
    /// packed data ends.
    fn compact(&mut self, slots: usize, reserve: usize) -> Result<usize, String> {
        // read the prompts as the index is now, then lay them out for `slots`
        let old: Vec<Slot> = (0..self.entries.len()).map(|n| self.slot(n)).collect();
        let index = slots * 4;
        let blocks = self.used_ranges();
        // the block holding prompt 0 goes first: its start gives the index size
        let first = match old.first().copied().unwrap_or(Slot::Empty) {
            Slot::Prompt(s, _) => blocks.iter().position(|&(bs, be)| s >= bs && s < be),
            _ => None,
        };
        let mut order: Vec<usize> = first.into_iter().collect();
        order.extend((0..blocks.len()).filter(|&i| Some(i) != first));
        let mut moved = vec![0usize; blocks.len()];
        let mut pos = index + reserve;
        for &i in &order {
            moved[i] = pos;
            pos += blocks[i].1 - blocks[i].0;
        }
        if pos > PAGE {
            return Err(format!("it doesn't fit: the page would need {} bytes and has {}", pos, PAGE));
        }
        let mut bytes = vec![0xFFu8; PAGE];
        for (i, &(s, e)) in blocks.iter().enumerate() {
            bytes[moved[i]..moved[i] + (e - s)].copy_from_slice(&self.bytes[s..e]);
        }
        let empty = Entry { start: index as u16, len: 0 };
        self.entries.resize(slots, empty);
        for (n, entry) in self.entries.iter_mut().enumerate() {
            *entry = match old.get(n).copied().unwrap_or(Slot::Empty) {
                Slot::Prompt(s, l) => {
                    let i = blocks.iter().position(|&(bs, be)| s >= bs && s < be).unwrap();
                    Entry { start: (moved[i] + s - blocks[i].0) as u16, len: l as u16 }
                }
                _ => empty,
            };
        }
        self.bytes = bytes;
        Ok(pos)
    }

    /// Put `data` in slot n (replacing what's there, or adding a slot when n is
    /// the next new one). Every other prompt keeps its bytes; they only move
    /// when the index grows or prompt 0 changes. Refused if it doesn't fit.
    pub fn set_prompt(&mut self, n: usize, data: &[u8]) -> Result<(), String> {
        if n >= MAX_ENTRIES || n > self.entries.len() {
            return Err(format!("there is no slot {} (a page has at most {} prompts, numbered from 0)", n, MAX_ENTRIES));
        }
        if data.len() < 2 || data.len() > MAX_PROMPT {
            return Err(format!("a prompt must be 2 to {} bytes", MAX_PROMPT));
        }
        let grow = n == self.entries.len();
        let old = match self.slot(n) {
            Slot::Prompt(s, l) => Some((s, s + l)),
            _ => None,
        };
        let needed = self.without(n).used() + data.len() + if grow { 4 } else { 0 };
        if needed > PAGE {
            return Err(format!(
                "it doesn't fit: the prompt is {} bytes ({:.2} s) and the page has {} bytes free{}",
                data.len(),
                seconds(data.len()),
                PAGE - (needed - data.len()),
                if old.is_some() { " once the old prompt is removed" } else { "" }
            ));
        }
        // slots after a (0, 0) end of list become plain empty slots
        let end = self.end();
        let empty = self.empty_entry();
        for i in end..self.entries.len() {
            self.entries[i] = empty;
        }
        if n < self.entries.len() {
            self.entries[n] = empty;
        }
        let slots = self.entries.len() + grow as usize;
        let mut moved = false;
        let at = if grow || n == 0 || self.entries[0].start as usize != self.index_size() {
            // the index changes size, or prompt 0 must start right after it
            let reserve = if n == 0 { data.len() } else { 0 };
            let end = self.compact(slots, reserve)?;
            moved = true;
            if n == 0 {
                slots * 4
            } else {
                end
            }
        } else {
            match self.gap(data.len()) {
                Some(at) => at,
                None => {
                    moved = true;
                    self.compact(slots, 0)?
                }
            }
        };
        self.bytes[at..at + data.len()].copy_from_slice(data);
        self.entries[n] = Entry { start: at as u16, len: data.len() as u16 };
        if let (Some(r), false) = (old, moved) {
            self.erase_unused(r);
        }
        Ok(())
    }

    /// The page as it would be with slot n emptied (for counting).
    fn without(&self, n: usize) -> Page {
        let mut p = self.clone();
        if n < p.entries.len() {
            p.entries[n] = p.empty_entry();
        }
        p
    }

    /// The first free stretch of at least `len` bytes after the index.
    fn gap(&self, len: usize) -> Option<usize> {
        let mut at = self.index_size();
        for (s, e) in self.used_ranges() {
            if s >= at + len {
                return Some(at);
            }
            at = at.max(e);
        }
        if PAGE >= at + len {
            Some(at)
        } else {
            None
        }
    }

    /// Empty slot n; its sound bytes become free.
    pub fn clear(&mut self, n: usize) -> Result<(), String> {
        if n >= self.entries.len() {
            return Err(format!("there is no prompt {}", n));
        }
        let old = match self.slot(n) {
            Slot::Prompt(s, l) | Slot::Bad(s, l) => Some((s, (s + l).min(PAGE))),
            Slot::Empty => None,
        };
        let end = self.end();
        let empty = self.empty_entry();
        if n < end {
            self.entries[n] = empty;
        }
        if let Some(r) = old {
            self.erase_unused(r);
        }
        Ok(())
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut b = self.bytes.clone();
        for (i, e) in self.entries.iter().enumerate() {
            b[i * 4..i * 4 + 2].copy_from_slice(&e.start.to_le_bytes());
            b[i * 4 + 2..i * 4 + 4].copy_from_slice(&e.len.to_le_bytes());
        }
        b
    }
}

/// A whole voice ROM: page 0 and page 1.
#[derive(Clone)]
pub struct VoiceRom {
    pub pages: [Page; 2],
}

impl VoiceRom {
    /// Read a ROM file: 128 KB, or a smaller power-of-two dump, which repeats
    /// to fill 128 KB as it would on the board's address lines.
    pub fn load(file: &[u8]) -> Result<VoiceRom, String> {
        let n = file.len();
        if n == 0 || n > ROM_SIZE || !n.is_power_of_two() {
            return Err(format!(
                "a voice ROM is 128 KB (131072 bytes), or a smaller power of two that repeats; this file is {} bytes",
                n
            ));
        }
        let full: Vec<u8> = (0..ROM_SIZE).map(|i| file[i % n]).collect();
        Ok(VoiceRom { pages: [Page::parse(&full[..PAGE]), Page::parse(&full[PAGE..])] })
    }

    /// The 128 KB file to save or burn.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut b = self.pages[0].to_bytes();
        b.extend(self.pages[1].to_bytes());
        b
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page with these prompts packed after an index of `slots` entries.
    fn page_with(slots: usize, prompts: &[(usize, Vec<u8>)]) -> Vec<u8> {
        let mut b = vec![0xFFu8; PAGE];
        let mut at = slots * 4;
        for i in 0..slots {
            b[i * 4..i * 4 + 4].copy_from_slice(&[(slots * 4) as u8, ((slots * 4) >> 8) as u8, 0, 0]);
        }
        for (n, data) in prompts {
            b[n * 4..n * 4 + 2].copy_from_slice(&(at as u16).to_le_bytes());
            b[n * 4 + 2..n * 4 + 4].copy_from_slice(&(data.len() as u16).to_le_bytes());
            b[at..at + data.len()].copy_from_slice(data);
            at += data.len();
        }
        b
    }

    fn noise(len: usize, seed: u32) -> Vec<u8> {
        let mut x = seed;
        (0..len)
            .map(|_| {
                x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
                (x >> 16) as u8
            })
            .collect()
    }

    #[test]
    fn index_parsing() {
        let a = noise(100, 1);
        let b = noise(300, 2);
        let mut bytes = page_with(4, &[(0, a.clone()), (2, b.clone())]);
        // slot 3: an entry pointing past the page
        bytes[12..16].copy_from_slice(&[0xF0, 0xFF, 0x00, 0x10]);
        let p = Page::parse(&bytes);
        assert_eq!(p.entries.len(), 4);
        assert_eq!(p.slot(0), Slot::Prompt(16, 100));
        assert_eq!(p.slot(1), Slot::Empty);
        assert_eq!(p.prompt(2), Some(&b[..]));
        assert!(matches!(p.slot(3), Slot::Bad(..)));
        assert_eq!(p.used(), 16 + 400);
        assert_eq!(p.free_slot(), Some(1));

        // (0, 0) ends the list
        let mut bytes = page_with(3, &[(0, a.clone()), (2, b.clone())]);
        bytes[4..8].copy_from_slice(&[0, 0, 0, 0]);
        let p = Page::parse(&bytes);
        assert_eq!(p.slot(2), Slot::Empty);

        // a blank EPROM has no prompts; the first entry caps the index at 128
        assert_eq!(Page::parse(&vec![0xFF; PAGE]).entries.len(), 0);
        let mut bytes = vec![0u8; PAGE];
        bytes[0..4].copy_from_slice(&[0x00, 0x08, 0x02, 0x00]);
        assert_eq!(Page::parse(&bytes).entries.len(), 128);

        // smaller dumps repeat up to 128 KB; odd sizes are refused
        let half = page_with(1, &[(0, a.clone())]);
        let rom = VoiceRom::load(&half).unwrap();
        assert_eq!(rom.pages[1].prompt(0), Some(&a[..]));
        assert_eq!(rom.to_bytes().len(), ROM_SIZE);
        assert!(VoiceRom::load(&[0u8; 1000]).is_err());
        assert!(VoiceRom::load(&vec![0u8; 2 * ROM_SIZE]).is_err());
    }

    fn tone(hz: f32, secs: f32, amp: f32) -> Vec<f32> {
        (0..(secs * RATE as f32) as usize).map(|i| amp * (i as f32 * hz * std::f32::consts::TAU / RATE as f32).sin()).collect()
    }

    /// Best normalised correlation of b against a over small delays.
    fn likeness(a: &[f32], b: &[f32]) -> f32 {
        (0..12)
            .map(|lag| {
                let n = a.len().min(b.len() - lag);
                let skip = 2000; // let the decoder settle
                let (mut ab, mut aa, mut bb) = (0f64, 0f64, 0f64);
                for i in skip..n {
                    let (x, y) = (a[i] as f64, b[i + lag] as f64);
                    ab += x * y;
                    aa += x * x;
                    bb += y * y;
                }
                (ab / (aa * bb).sqrt()) as f32
            })
            .fold(f32::MIN, f32::max)
    }

    #[test]
    fn encode_decode_round_trip() {
        for (hz, amp) in [(440.0, 0.5), (1000.0, 0.7), (250.0, 0.3)] {
            let x = tone(hz, 0.5, amp);
            let data = encode(&x);
            assert_eq!(data.len(), x.len() / 8);
            let y = decode(&data);
            let like = likeness(&x, &y);
            assert!(like > 0.9, "{} Hz: likeness {}", hz, like);
            let rms = |v: &[f32]| (v[2000..].iter().map(|s| s * s).sum::<f32>() / (v.len() - 2000) as f32).sqrt();
            let ratio = rms(&y) / rms(&x);
            assert!((0.6..1.5).contains(&ratio), "{} Hz: level ratio {}", hz, ratio);
        }
        // silence stays quiet
        let y = decode(&encode(&vec![0.0; 9600]));
        assert!(y[2000..].iter().all(|s| s.abs() < 0.05));
    }

    #[test]
    fn wav_in_and_out() {
        // a stereo 44.1 kHz 16-bit tone becomes a prompt of the right length
        let rate = 44_100;
        let mut pcm = Vec::new();
        for i in 0..rate / 2 {
            let v = ((i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin() * 12000.0) as i16;
            pcm.extend_from_slice(&v.to_le_bytes());
            pcm.extend_from_slice(&v.to_le_bytes());
        }
        let mut wav = write_wav(&[], rate);
        wav[22] = 2; // stereo
        wav[28..32].copy_from_slice(&(rate * 4).to_le_bytes());
        wav[32] = 4;
        wav[40..44].copy_from_slice(&(pcm.len() as u32).to_le_bytes());
        wav[4..8].copy_from_slice(&(36 + pcm.len() as u32).to_le_bytes());
        wav.extend(pcm);
        let (s, r) = read_wav(&wav).unwrap();
        assert_eq!((s.len(), r), (rate as usize / 2, rate));
        let data = wav_to_prompt(&wav).unwrap();
        assert!((seconds(data.len()) - 0.5).abs() < 0.01);
        let y = decode(&data);
        assert!(likeness(&tone(440.0, 0.5, 0.9), &y) > 0.9);
        // and back out as a 19,200 Hz WAV
        let out = prompt_to_wav(&data);
        let (s, r) = read_wav(&out).unwrap();
        assert_eq!((s.len(), r), (data.len() * 8, RATE));
        assert!(read_wav(b"not a wav").is_err());
    }

    #[test]
    fn edits_keep_other_prompts() {
        let p0 = noise(1000, 1);
        let p1 = noise(2000, 2);
        let p2 = noise(1500, 3);
        let p3 = noise(500, 4);
        let file: Vec<u8> = [page_with(4, &[(0, p0.clone()), (1, p1.clone()), (2, p2.clone()), (3, p3.clone())]), page_with(2, &[(1, p3.clone())])].concat();
        let mut rom = VoiceRom::load(&file).unwrap();
        let check = |rom: &VoiceRom, want: &[(usize, &Vec<u8>)]| {
            let again = VoiceRom::load(&rom.to_bytes()).unwrap();
            for &(n, data) in want {
                assert_eq!(again.pages[0].prompt(n), Some(&data[..]), "prompt {}", n);
            }
            assert_eq!(again.pages[1].prompt(1), Some(&p3[..]), "page 1 untouched");
            assert_eq!(&rom.to_bytes()[PAGE..], &file[PAGE..]);
        };

        // nothing changed: the file comes back byte for byte
        assert_eq!(rom.to_bytes(), file);

        // a shorter prompt 2 goes in place; the others don't move at all
        let short = noise(800, 5);
        rom.pages[0].set_prompt(2, &short).unwrap();
        check(&rom, &[(0, &p0), (1, &p1), (2, &short), (3, &p3)]);
        for n in [0, 1, 3] {
            assert_eq!(rom.pages[0].entries[n], VoiceRom::load(&file).unwrap().pages[0].entries[n]);
        }

        // a longer one goes after the others
        let long = noise(4000, 6);
        rom.pages[0].set_prompt(1, &long).unwrap();
        check(&rom, &[(0, &p0), (1, &long), (2, &short), (3, &p3)]);

        // clearing frees its bytes
        let before = rom.pages[0].free();
        rom.pages[0].clear(3).unwrap();
        assert_eq!(rom.pages[0].free(), before + 500);
        assert_eq!(rom.pages[0].prompt(3), None);
        check(&rom, &[(0, &p0), (1, &long), (2, &short)]);
        assert_eq!(rom.pages[0].free_slot(), Some(3));

        // a new slot grows the index: the data moves, the prompts stay the same
        let new = noise(700, 7);
        let mut grown = rom.clone();
        grown.pages[0].clear(3).unwrap();
        grown.pages[0].set_prompt(4, &new).unwrap();
        assert_eq!(grown.pages[0].entries.len(), 5);
        assert_eq!(grown.pages[0].entries[0].start, 20);
        check(&grown, &[(0, &p0), (1, &long), (2, &short), (4, &new)]);

        // replacing prompt 0 keeps it right after the index
        let first = noise(3000, 8);
        grown.pages[0].set_prompt(0, &first).unwrap();
        assert_eq!(grown.pages[0].entries[0].start, 20);
        check(&grown, &[(0, &first), (1, &long), (2, &short), (4, &new)]);

        // what doesn't fit is refused and changes nothing
        let free = grown.pages[0].free();
        let before = grown.to_bytes();
        assert!(grown.pages[0].set_prompt(3, &noise(free + 1, 9)).is_err());
        assert_eq!(grown.to_bytes(), before);
        grown.pages[0].set_prompt(3, &noise(free, 9)).unwrap();
        assert_eq!(grown.pages[0].free(), 0);
        check(&grown, &[(0, &first), (1, &long), (2, &short), (4, &new)]);

        // a blank EPROM page takes its first prompt at offset 4
        let mut blank = Page::parse(&vec![0xFF; PAGE]);
        blank.set_prompt(0, &p0).unwrap();
        let again = Page::parse(&blank.to_bytes());
        assert_eq!(again.entries, vec![Entry { start: 4, len: 1000 }]);
        assert_eq!(again.prompt(0), Some(&p0[..]));
    }
}

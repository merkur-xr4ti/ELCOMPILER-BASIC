//! A small Z80 / Z180 assembler: the instructions the compiler and its
//! runtime use, labels, EQU, ORG, DB, DW and DS. Every instruction's size is
//! known without its operands' values, so one pass plus fix-ups is enough.

use std::collections::HashMap;

pub struct Output {
    /// The 64 KB ROM image (unused bytes are FF, as on a blank EPROM).
    pub image: Vec<u8>,
    /// Address ranges written, for the size report.
    pub used: Vec<bool>,
    pub listing: String,
}

#[derive(Clone, Copy)]
enum Fix {
    Abs8,
    Abs16,
    Rel8,
}

struct Fixup {
    at: usize,
    kind: Fix,
    expr: String,
    /// Address after the instruction (for relative jumps).
    next: u32,
    line: usize,
}

enum Sym {
    Value(i64),
    Expr(String),
}

struct Asm {
    image: Vec<u8>,
    used: Vec<bool>,
    pc: u32,
    syms: HashMap<String, Sym>,
    fixups: Vec<Fixup>,
    line: usize,
    emitted: usize,
    list: Vec<(usize, u32, usize, String)>, // (line, address, byte count, source)
    /// After FLOW: lines move past bytes already placed.
    flow: bool,
}

const ROM: usize = 0x10000;

pub fn assemble(src: &str) -> Result<Output, String> {
    let mut a = Asm {
        image: vec![0xFF; ROM],
        used: vec![false; ROM],
        pc: 0,
        syms: HashMap::new(),
        fixups: Vec::new(),
        line: 0,
        emitted: 0,
        list: Vec::new(),
        flow: false,
    };
    let lines: Vec<&str> = src.lines().collect();
    for (i, raw) in lines.iter().enumerate() {
        a.line = i + 1;
        if strip_comment(raw).trim().eq_ignore_ascii_case("FLOW") {
            // from here on, code and data flow around bytes already placed
            // (an upgrade image's fixed runtime blocks): an instruction that
            // would run into them is moved past them with a JP in front
            a.flow = true;
            a.list.push((i + 1, a.pc, 0, raw.to_string()));
            continue;
        }
        loop {
            let start = a.pc;
            let before = a.written();
            let nfix = a.fixups.len();
            let res = a.do_line(raw);
            let n = a.written() - before;
            if a.flow {
                let code = is_code_line(raw);
                let clash = match &res {
                    Err(e) => e.contains("already used") || e.contains("past the end"),
                    // keep room for a JP after every instruction
                    Ok(()) => code && n > 0 && (a.pc as usize..(a.pc as usize + 3).min(ROM)).any(|x| a.used[x]),
                };
                if clash {
                    // take the line back, then step over the bytes in the way
                    for x in start as usize..(start as usize + n).min(ROM) {
                        a.used[x] = false;
                        a.image[x] = 0xFF;
                    }
                    a.fixups.truncate(nfix);
                    a.emitted = before;
                    a.pc = start;
                    if let Some(l) = line_label(raw) {
                        a.syms.remove(&l);
                    }
                    let u = (start as usize..ROM).find(|&x| a.used[x]).unwrap_or(ROM);
                    let past = (u..ROM).find(|&x| !a.used[x]).unwrap_or(ROM);
                    if u >= ROM || past >= ROM {
                        return Err(format!("assembler line {}: no room left ({})", i + 1, raw.trim()));
                    }
                    if code {
                        if start as usize + 3 > u {
                            return Err(format!("assembler line {}: no room for a jump before {:04X}", i + 1, u));
                        }
                        a.instruction("JP", &[format!("{}", past)]).map_err(|e| format!("assembler line {}: {}", i + 1, e))?;
                        a.list.push((i + 1, start, 3, format!("        JP {:04X}h          ; over the runtime at {:04X}", past, u)));
                    }
                    a.pc = past as u32;
                    continue;
                }
            }
            res.map_err(|e| format!("assembler line {}: {} ({})", i + 1, e, raw.trim()))?;
            if n > 0 && is_code_line(raw) {
                let bytes: Vec<u8> = (start as usize..(start as usize + n).min(ROM)).map(|x| a.image[x]).collect();
                if !z180_has(&bytes) {
                    return Err(format!(
                        "assembler line {}: the Z180 doesn't have this instruction (it would stop with a TRAP): {}",
                        i + 1,
                        raw.trim()
                    ));
                }
            }
            a.list.push((i + 1, start, n, raw.to_string()));
            break;
        }
    }
    let fixups = std::mem::take(&mut a.fixups);
    for f in fixups {
        let v = a.eval(&f.expr).map_err(|e| format!("assembler line {}: {} ({})", f.line, e, lines[f.line - 1].trim()))?;
        match f.kind {
            Fix::Abs8 => {
                if !(-128..=255).contains(&v) {
                    return Err(format!("assembler line {}: value {} does not fit in a byte", f.line, v));
                }
                a.image[f.at] = v as u8;
            }
            Fix::Abs16 => {
                if !(-32768..=65535).contains(&v) {
                    return Err(format!("assembler line {}: value {} does not fit in 16 bits", f.line, v));
                }
                a.image[f.at] = v as u8;
                a.image[f.at + 1] = (v >> 8) as u8;
            }
            Fix::Rel8 => {
                let d = v - f.next as i64;
                if !(-128..=127).contains(&d) {
                    return Err(format!("assembler line {}: relative jump too far ({} bytes)", f.line, d));
                }
                a.image[f.at] = d as i8 as u8;
            }
        }
    }
    let mut listing = String::new();
    for (line, addr, n, src) in &a.list {
        let _ = line;
        let bytes: Vec<String> = (0..*n).map(|k| format!("{:02X}", a.image[(*addr as usize + k) % ROM])).collect();
        let mut first = true;
        for chunk in bytes.chunks(6) {
            if first {
                listing.push_str(&format!("{:04X}  {:<18}{}\n", addr, chunk.join(" "), src));
                first = false;
            } else {
                listing.push_str(&format!("      {:<18}\n", chunk.join(" ")));
            }
        }
        if first {
            listing.push_str(&format!("{:4}  {:<18}{}\n", "", "", src));
        }
    }
    Ok(Output { image: a.image, used: a.used, listing })
}

/// Whether the Z180 has this instruction (its bytes, as assembled). A Z80
/// runs undocumented forms the Z180 stops on with a TRAP: the IXH/IXL/IYH/IYL
/// registers, SLL, `DD CB d op` forms that also copy into a register, and the
/// duplicate ED codes. The lists are the documented Z180 set, checked against
/// the z180emu core's tables (z180ed.c, z180dd.c, z180cb.c, z180xy.c) less the
/// undocumented forms it also runs, which the Elcotel emulator traps on as
/// the chip does.
pub fn z180_has(b: &[u8]) -> bool {
    const ED: &[u8] = &[
        0x00, 0x01, 0x04, 0x08, 0x09, 0x0C, 0x10, 0x11, 0x14, 0x18, 0x19, 0x1C, 0x20, 0x21, 0x24, 0x28, 0x29, 0x2C, 0x34, 0x38, 0x39, 0x3C,
        0x40, 0x41, 0x42, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4A, 0x4B, 0x4C, 0x4D, 0x4F, 0x50, 0x51, 0x52, 0x53, 0x56, 0x57, 0x58,
        0x59, 0x5A, 0x5B, 0x5C, 0x5E, 0x5F, 0x60, 0x61, 0x62, 0x63, 0x64, 0x67, 0x68, 0x69, 0x6A, 0x6B, 0x6C, 0x6F, 0x72, 0x73, 0x74, 0x76,
        0x78, 0x79, 0x7A, 0x7B, 0x7C, 0x83, 0x8B, 0x93, 0x9B, 0xA0, 0xA1, 0xA2, 0xA3, 0xA8, 0xA9, 0xAA, 0xAB, 0xB0, 0xB1, 0xB2, 0xB3, 0xB8,
        0xB9, 0xBA, 0xBB,
    ];
    const XY: &[u8] = &[
        0x09, 0x19, 0x21, 0x22, 0x23, 0x29, 0x2A, 0x2B, 0x34, 0x35, 0x36, 0x39, 0x46, 0x4E, 0x56, 0x5E, 0x66, 0x6E, 0x70, 0x71, 0x72, 0x73,
        0x74, 0x75, 0x77, 0x7E, 0x86, 0x8E, 0x96, 0x9E, 0xA6, 0xAE, 0xB6, 0xBE, 0xCB, 0xE1, 0xE3, 0xE5, 0xE9, 0xF9,
    ];
    match b {
        [] => true,
        [0xCB, op, ..] => !(0x30..=0x37).contains(op),
        [0xED, op, ..] => ED.contains(op),
        [0xDD | 0xFD, 0xCB, _, op, ..] => op & 7 == 6 && *op != 0x36,
        [0xDD | 0xFD, op, ..] => XY.contains(op),
        [0xCB] | [0xED] | [0xDD] | [0xFD] => false,
        _ => true,
    }
}

/// The label a line defines (`NAME:` at its start), in capitals.
fn line_label(raw: &str) -> Option<String> {
    let s = strip_comment(raw).trim().to_string();
    let i = s.find(':')?;
    let name = s[..i].trim();
    if is_name(name) && !s[..i].contains(char::is_whitespace) {
        Some(name.to_ascii_uppercase())
    } else {
        None
    }
}

/// Whether a line is an instruction (not data, ORG or EQU), so it may be
/// run into from the line before.
fn is_code_line(raw: &str) -> bool {
    let mut s = strip_comment(raw).trim().to_string();
    if let Some(l) = line_label(raw) {
        let i = s.find(':').unwrap_or(0);
        let _ = l;
        s = s[i + 1..].trim().to_string();
    }
    let mn = s.split_whitespace().next().unwrap_or("").to_ascii_uppercase();
    if mn.is_empty() {
        return false;
    }
    let second = s.split_whitespace().nth(1).unwrap_or("").to_ascii_uppercase();
    !(matches!(mn.as_str(), "DB" | "DW" | "DS" | "ORG") || second == "EQU")
}

/// Text with the parts outside quotes in capitals.
fn upper_outside_quotes(s: &str) -> String {
    let mut out = String::new();
    let mut q: Option<char> = None;
    for c in s.chars() {
        match q {
            Some(qc) => {
                out.push(c);
                if c == qc {
                    q = None;
                }
            }
            None => {
                if c == '"' || c == '\'' {
                    q = Some(c);
                    out.push(c);
                } else {
                    out.push(c.to_ascii_uppercase());
                }
            }
        }
    }
    out
}

/// Split on commas outside quotes.
fn split_commas(s: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut cur = String::new();
    let mut q: Option<char> = None;
    for c in s.chars() {
        match q {
            Some(qc) => {
                cur.push(c);
                if c == qc {
                    q = None;
                }
            }
            None => {
                if c == ',' {
                    parts.push(cur.trim().to_string());
                    cur.clear();
                } else {
                    if c == '"' || c == '\'' {
                        q = Some(c);
                    }
                    cur.push(c);
                }
            }
        }
    }
    if !cur.trim().is_empty() || !parts.is_empty() {
        parts.push(cur.trim().to_string());
    }
    parts
}

/// The part of a line before a ';' comment (outside quotes).
fn strip_comment(s: &str) -> &str {
    let mut q: Option<char> = None;
    for (i, c) in s.char_indices() {
        match q {
            Some(qc) => {
                if c == qc {
                    q = None;
                }
            }
            None => {
                if c == ';' {
                    return &s[..i];
                }
                if c == '"' || c == '\'' {
                    // an apostrophe in AF' is not a quote
                    if c == '\'' && s[..i].to_ascii_uppercase().ends_with("AF") {
                        continue;
                    }
                    q = Some(c);
                }
            }
        }
    }
    s
}

fn is_name(s: &str) -> bool {
    let mut ch = s.chars();
    match ch.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    ch.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

#[derive(Debug, Clone)]
enum Op {
    R8(u8),
    R16(u8),
    AF,
    AFp,
    I,
    IndBC,
    IndDE,
    IndSP,
    IndC,
    Mem(String),
    Imm(String),
}

fn r8(s: &str) -> Option<u8> {
    Some(match s {
        "B" => 0,
        "C" => 1,
        "D" => 2,
        "E" => 3,
        "H" => 4,
        "L" => 5,
        "(HL)" => 6,
        "A" => 7,
        _ => return None,
    })
}

fn cond(s: &str) -> Option<u8> {
    Some(match s {
        "NZ" => 0,
        "Z" => 1,
        "NC" => 2,
        "C" => 3,
        "PO" => 4,
        "PE" => 5,
        "P" => 6,
        "M" => 7,
        _ => return None,
    })
}

fn operand(s: &str) -> Op {
    let t: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    let t = if t.starts_with('\'') { s.trim().to_string() } else { t };
    if let Some(r) = r8(&t) {
        return Op::R8(r);
    }
    match t.as_str() {
        "BC" => return Op::R16(0),
        "DE" => return Op::R16(1),
        "HL" => return Op::R16(2),
        "SP" => return Op::R16(3),
        "AF" => return Op::AF,
        "AF'" => return Op::AFp,
        "I" => return Op::I,
        "(BC)" => return Op::IndBC,
        "(DE)" => return Op::IndDE,
        "(SP)" => return Op::IndSP,
        "(C)" => return Op::IndC,
        _ => {}
    }
    if t.starts_with('(') && t.ends_with(')') {
        return Op::Mem(t[1..t.len() - 1].to_string());
    }
    Op::Imm(s.trim().to_string())
}

impl Asm {
    fn written(&self) -> usize {
        self.emitted
    }

    fn byte(&mut self, b: u8) -> Result<(), String> {
        let a = self.pc as usize;
        if a >= ROM {
            return Err("past the end of the 64 KB ROM".into());
        }
        if self.used[a] {
            return Err(format!("address {:04X} is already used (ORG regions overlap)", a));
        }
        self.image[a] = b;
        self.used[a] = true;
        self.pc += 1;
        self.emitted += 1;
        Ok(())
    }

    fn bytes(&mut self, bs: &[u8]) -> Result<(), String> {
        for &b in bs {
            self.byte(b)?;
        }
        Ok(())
    }

    fn fix(&mut self, kind: Fix, expr: &str, next: u32) -> Result<(), String> {
        let at = self.pc as usize;
        self.fixups.push(Fixup { at, kind, expr: expr.to_string(), next, line: self.line });
        match kind {
            Fix::Abs16 => self.bytes(&[0, 0]),
            _ => self.byte(0),
        }
    }

    fn imm8(&mut self, e: &str) -> Result<(), String> {
        self.fix(Fix::Abs8, e, 0)
    }

    fn imm16(&mut self, e: &str) -> Result<(), String> {
        self.fix(Fix::Abs16, e, 0)
    }

    fn rel(&mut self, e: &str) -> Result<(), String> {
        let next = self.pc + 1;
        self.fix(Fix::Rel8, e, next)
    }

    fn eval(&self, e: &str) -> Result<i64, String> {
        self.eval_depth(e, 0)
    }

    fn eval_depth(&self, e: &str, depth: usize) -> Result<i64, String> {
        if depth > 32 {
            return Err(format!("{} refers to itself", e));
        }
        let e = e.trim();
        if e.is_empty() {
            return Err("missing value".into());
        }
        // terms joined by + and - (outside quotes)
        let mut total: i64 = 0;
        let mut sign = 1i64;
        let mut cur = String::new();
        let mut q = false;
        let mut terms: Vec<(i64, String)> = Vec::new();
        for c in e.chars() {
            if c == '\'' {
                q = !q;
            }
            if !q && (c == '+' || c == '-') {
                if cur.trim().is_empty() {
                    if c == '-' {
                        sign = -sign;
                    }
                    continue;
                }
                terms.push((sign, cur.trim().to_string()));
                cur.clear();
                sign = if c == '-' { -1 } else { 1 };
                continue;
            }
            cur.push(c);
        }
        terms.push((sign, cur.trim().to_string()));
        for (s, t) in terms {
            total += s * self.term(&t, depth)?;
        }
        Ok(total)
    }

    fn term(&self, t: &str, depth: usize) -> Result<i64, String> {
        if t.len() == 3 && t.starts_with('\'') && t.ends_with('\'') {
            return Ok(t.as_bytes()[1] as i64);
        }
        let u = t.to_ascii_uppercase();
        if u.starts_with(|c: char| c.is_ascii_digit()) {
            let v = if let Some(h) = u.strip_prefix("0X") {
                i64::from_str_radix(h, 16)
            } else if let Some(h) = u.strip_suffix('H') {
                i64::from_str_radix(h, 16)
            } else {
                u.parse::<i64>()
            };
            return v.map_err(|_| format!("{} is not a number", t));
        }
        if let Some(h) = u.strip_prefix('$') {
            return i64::from_str_radix(h, 16).map_err(|_| format!("{} is not a number", t));
        }
        match self.syms.get(&u) {
            Some(Sym::Value(v)) => Ok(*v),
            Some(Sym::Expr(e)) => self.eval_depth(e, depth + 1),
            None => Err(format!("{} is not defined", t)),
        }
    }

    fn define(&mut self, name: &str, s: Sym) -> Result<(), String> {
        let n = name.to_ascii_uppercase();
        if self.syms.contains_key(&n) {
            return Err(format!("{} is defined twice", name));
        }
        self.syms.insert(n, s);
        Ok(())
    }

    fn do_line(&mut self, raw: &str) -> Result<(), String> {
        let mut s = strip_comment(raw).trim().to_string();
        if s.is_empty() {
            return Ok(());
        }
        // label:
        if let Some(i) = s.find(':') {
            let name = s[..i].trim();
            if is_name(name) && !s[..i].contains(char::is_whitespace) {
                self.define(name, Sym::Value(self.pc as i64))?;
                s = s[i + 1..].trim().to_string();
                if s.is_empty() {
                    return Ok(());
                }
            }
        }
        let s = upper_outside_quotes(&s);
        let (mn, rest) = match s.find(char::is_whitespace) {
            Some(i) => (s[..i].to_string(), s[i..].trim().to_string()),
            None => (s.clone(), String::new()),
        };
        // NAME EQU value
        if let Some(r) = rest.strip_prefix("EQU") {
            if is_name(&mn) {
                let r = r.trim().to_string();
                return match self.eval(&r) {
                    Ok(v) => self.define(&mn, Sym::Value(v)),
                    Err(_) => self.define(&mn, Sym::Expr(r)),
                };
            }
        }
        let ops: Vec<String> = if rest.is_empty() { Vec::new() } else { split_commas(&rest) };
        self.instruction(&mn, &ops)
    }

    fn instruction(&mut self, mn: &str, raw: &[String]) -> Result<(), String> {
        let ops: Vec<Op> = raw.iter().map(|o| operand(o)).collect();
        let bad = || Err::<(), String>(format!("{} can't take {}", mn, raw.join(", ")));
        match (mn, ops.as_slice()) {
            ("ORG", [_]) => {
                let v = self.eval(&raw[0])?;
                if !(0..ROM as i64).contains(&v) {
                    return Err("ORG outside the ROM".into());
                }
                self.pc = v as u32;
                Ok(())
            }
            ("DB", _) => {
                for item in raw {
                    if item.len() >= 2 && item.starts_with('"') && item.ends_with('"') {
                        let b: Vec<u8> = item[1..item.len() - 1].bytes().collect();
                        self.bytes(&b)?;
                    } else {
                        self.imm8(item)?;
                    }
                }
                Ok(())
            }
            ("DW", _) => {
                for item in raw {
                    self.imm16(item)?;
                }
                Ok(())
            }
            ("DS", [_]) => {
                let n = self.eval(&raw[0])?;
                for _ in 0..n {
                    self.byte(0)?;
                }
                Ok(())
            }
            ("NOP", []) => self.byte(0x00),
            ("HALT", []) => self.byte(0x76),
            ("DI", []) => self.byte(0xF3),
            ("EI", []) => self.byte(0xFB),
            ("RET", []) => self.byte(0xC9),
            ("RETI", []) => self.bytes(&[0xED, 0x4D]),
            ("RETN", []) => self.bytes(&[0xED, 0x45]),
            ("EXX", []) => self.byte(0xD9),
            ("CPL", []) => self.byte(0x2F),
            ("NEG", []) => self.bytes(&[0xED, 0x44]),
            ("SCF", []) => self.byte(0x37),
            ("CCF", []) => self.byte(0x3F),
            ("RLCA", []) => self.byte(0x07),
            ("RRCA", []) => self.byte(0x0F),
            ("RLA", []) => self.byte(0x17),
            ("RRA", []) => self.byte(0x1F),
            ("DAA", []) => self.byte(0x27),
            ("LDIR", []) => self.bytes(&[0xED, 0xB0]),
            ("LDDR", []) => self.bytes(&[0xED, 0xB8]),
            ("SLP", []) => self.bytes(&[0xED, 0x76]),
            ("IM", [Op::Imm(_)]) => match self.eval(&raw[0])? {
                0 => self.bytes(&[0xED, 0x46]),
                1 => self.bytes(&[0xED, 0x56]),
                2 => self.bytes(&[0xED, 0x5E]),
                _ => bad(),
            },
            ("RET", [_]) => match cond(raw[0].trim()) {
                Some(c) => self.byte(0xC0 | c << 3),
                None => bad(),
            },
            ("LD", [a, b]) => self.ld(a, b, raw),
            ("PUSH", [o]) | ("POP", [o]) => {
                let base = if mn == "PUSH" { 0xC5 } else { 0xC1 };
                match o {
                    Op::R16(r) if *r < 3 => self.byte(base | r << 4),
                    Op::AF => self.byte(base | 3 << 4),
                    _ => bad(),
                }
            }
            ("EX", [Op::R16(1), Op::R16(2)]) => self.byte(0xEB),
            ("EX", [Op::AF, Op::AFp]) => self.byte(0x08),
            ("EX", [Op::IndSP, Op::R16(2)]) => self.byte(0xE3),
            ("ADD", [Op::R16(2), Op::R16(r)]) => self.byte(0x09 | r << 4),
            ("ADC", [Op::R16(2), Op::R16(r)]) => self.bytes(&[0xED, 0x4A | r << 4]),
            ("SBC", [Op::R16(2), Op::R16(r)]) => self.bytes(&[0xED, 0x42 | r << 4]),
            ("ADD" | "ADC" | "SUB" | "SBC" | "AND" | "XOR" | "OR" | "CP", _) => {
                let op = ["ADD", "ADC", "SUB", "SBC", "AND", "XOR", "OR", "CP"].iter().position(|m| *m == mn).unwrap() as u8;
                let x = match ops.as_slice() {
                    [Op::R8(7), x] => (x, &raw[1]),
                    [x] => (x, &raw[0]),
                    _ => return bad(),
                };
                match x.0 {
                    Op::R8(r) => self.byte(0x80 | op << 3 | r),
                    Op::Imm(_) => {
                        self.byte(0xC6 | op << 3)?;
                        self.imm8(x.1)
                    }
                    _ => bad(),
                }
            }
            ("INC", [Op::R8(r)]) => self.byte(0x04 | r << 3),
            ("DEC", [Op::R8(r)]) => self.byte(0x05 | r << 3),
            ("INC", [Op::R16(r)]) => self.byte(0x03 | r << 4),
            ("DEC", [Op::R16(r)]) => self.byte(0x0B | r << 4),
            ("JP", [Op::R8(6)]) => self.byte(0xE9),
            ("JP", [Op::Imm(e)]) => {
                self.byte(0xC3)?;
                self.imm16(e)
            }
            ("JP" | "CALL", [_, Op::Imm(e)]) => match cond(raw[0].trim()) {
                Some(c) => {
                    self.byte(if mn == "JP" { 0xC2 } else { 0xC4 } | c << 3)?;
                    self.imm16(e)
                }
                None => bad(),
            },
            ("CALL", [Op::Imm(e)]) => {
                self.byte(0xCD)?;
                self.imm16(e)
            }
            ("JR", [Op::Imm(e)]) => {
                self.byte(0x18)?;
                self.rel(e)
            }
            ("JR", [_, Op::Imm(e)]) => match cond(raw[0].trim()) {
                Some(c) if c < 4 => {
                    self.byte(0x20 | c << 3)?;
                    self.rel(e)
                }
                _ => bad(),
            },
            ("DJNZ", [Op::Imm(e)]) => {
                self.byte(0x10)?;
                self.rel(e)
            }
            ("RST", [Op::Imm(_)]) => {
                let v = self.eval(&raw[0])?;
                if v & !0x38 != 0 {
                    return bad();
                }
                self.byte(0xC7 | v as u8)
            }
            ("IN", [Op::R8(7), Op::Mem(e)]) => {
                self.byte(0xDB)?;
                self.imm8(e)
            }
            ("IN", [Op::R8(r), Op::IndC]) if *r != 6 => self.bytes(&[0xED, 0x40 | r << 3]),
            ("OUT", [Op::Mem(e), Op::R8(7)]) => {
                self.byte(0xD3)?;
                self.imm8(e)
            }
            ("OUT", [Op::IndC, Op::R8(r)]) if *r != 6 => self.bytes(&[0xED, 0x41 | r << 3]),
            ("IN0", [Op::R8(r), Op::Mem(e)]) if *r != 6 => {
                self.bytes(&[0xED, r << 3])?;
                self.imm8(e)
            }
            ("OUT0", [Op::Mem(e), Op::R8(r)]) if *r != 6 => {
                self.bytes(&[0xED, 0x01 | r << 3])?;
                self.imm8(e)
            }
            ("MLT", [Op::R16(r)]) => self.bytes(&[0xED, 0x4C | r << 4]),
            ("RLC" | "RRC" | "RL" | "RR" | "SLA" | "SRA" | "SRL", [Op::R8(r)]) => {
                let op = match mn {
                    "RLC" => 0,
                    "RRC" => 1,
                    "RL" => 2,
                    "RR" => 3,
                    "SLA" => 4,
                    "SRA" => 5,
                    _ => 7,
                };
                self.bytes(&[0xCB, op << 3 | r])
            }
            ("BIT" | "RES" | "SET", [Op::Imm(_), Op::R8(r)]) => {
                let b = self.eval(&raw[0])?;
                if !(0..8).contains(&b) {
                    return bad();
                }
                let base = match mn {
                    "BIT" => 0x40,
                    "RES" => 0x80,
                    _ => 0xC0,
                };
                self.bytes(&[0xCB, base | (b as u8) << 3 | r])
            }
            _ => Err(format!("unknown instruction {} {}", mn, raw.join(", "))),
        }
    }

    fn ld(&mut self, a: &Op, b: &Op, raw: &[String]) -> Result<(), String> {
        match (a, b) {
            (Op::R8(6), Op::R8(6)) => Err("LD (HL),(HL) is not an instruction".into()),
            (Op::R8(x), Op::R8(y)) => self.byte(0x40 | x << 3 | y),
            (Op::R8(x), Op::Imm(e)) => {
                self.byte(0x06 | x << 3)?;
                self.imm8(e)
            }
            (Op::R8(7), Op::IndBC) => self.byte(0x0A),
            (Op::R8(7), Op::IndDE) => self.byte(0x1A),
            (Op::IndBC, Op::R8(7)) => self.byte(0x02),
            (Op::IndDE, Op::R8(7)) => self.byte(0x12),
            (Op::R8(7), Op::Mem(e)) => {
                self.byte(0x3A)?;
                self.imm16(e)
            }
            (Op::Mem(e), Op::R8(7)) => {
                self.byte(0x32)?;
                self.imm16(e)
            }
            (Op::R16(r), Op::Imm(e)) => {
                self.byte(0x01 | r << 4)?;
                self.imm16(e)
            }
            (Op::R16(2), Op::Mem(e)) => {
                self.byte(0x2A)?;
                self.imm16(e)
            }
            (Op::Mem(e), Op::R16(2)) => {
                self.byte(0x22)?;
                self.imm16(e)
            }
            (Op::R16(r), Op::Mem(e)) => {
                self.bytes(&[0xED, 0x4B | r << 4])?;
                self.imm16(e)
            }
            (Op::Mem(e), Op::R16(r)) => {
                self.bytes(&[0xED, 0x43 | r << 4])?;
                self.imm16(e)
            }
            (Op::R16(3), Op::R16(2)) => self.byte(0xF9),
            (Op::I, Op::R8(7)) => self.bytes(&[0xED, 0x47]),
            (Op::R8(7), Op::I) => self.bytes(&[0xED, 0x57]),
            _ => Err(format!("LD can't take {}", raw.join(", "))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(src: &str) -> Vec<u8> {
        let o = assemble(src).unwrap();
        (0..o.image.len()).filter(|&i| o.used[i]).map(|i| o.image[i]).collect()
    }

    #[test]
    fn encodings() {
        assert_eq!(bytes(" LD A,B\n LD (HL),0\n LD HL,(1234h)\n LD (1234h),DE"), vec![0x78, 0x36, 0x00, 0x2A, 0x34, 0x12, 0xED, 0x53, 0x34, 0x12]);
        assert_eq!(bytes(" OUT0 (28h),E\n IN0 A,(10h)\n OUT (0A1h),A\n IN A,(60h)"), vec![0xED, 0x19, 0x28, 0xED, 0x38, 0x10, 0xD3, 0xA1, 0xDB, 0x60]);
        assert_eq!(bytes("X: JR X\n JP NZ,X\n CALL C,X\n RET Z\n DJNZ X"), vec![0x18, 0xFE, 0xC2, 0x00, 0x00, 0xDC, 0x00, 0x00, 0xC8, 0x10, 0xF5]);
        assert_eq!(bytes(" CP ','\n SUB '0'\n AND 0Fh\n ADD A,L\n ADC A,0\n SBC HL,DE\n ADD HL,BC"), vec![0xFE, 0x2C, 0xD6, 0x30, 0xE6, 0x0F, 0x85, 0xCE, 0x00, 0xED, 0x52, 0x09]);
        assert_eq!(bytes(" BIT 7,H\n SET 1,B\n SRL A\n RL B\n LD L,(HL)\n CP (HL)\n EX DE,HL"), vec![0xCB, 0x7C, 0xCB, 0xC8, 0xCB, 0x3F, 0xCB, 0x10, 0x6E, 0xBE, 0xEB]);
        assert_eq!(bytes(" DB 2,\"AB\"\n DW 1234h\n LD HL,-1\n LD SP,0\n IM 2\n LD I,A"), vec![2, 0x41, 0x42, 0x34, 0x12, 0x21, 0xFF, 0xFF, 0x31, 0, 0, 0xED, 0x5E, 0xED, 0x47]);
        assert_eq!(bytes("V EQU W+2\nW EQU 10h\n LD A,(V)"), vec![0x3A, 0x12, 0x00]);
    }

    /// One instruction from SDCC's tz80.asm (ASxxxx syntax) in this
    /// assembler's Zilog syntax: no `#` before numbers, `d(ix)` as `(IX+d)`,
    /// `.` (here) as 0 (each line is assembled at 0), and the accumulator
    /// written where Zilog writes it (ADD/ADC/SBC A,x; SUB/AND/OR/XOR/CP x).
    fn from_sdas(ins: &str) -> String {
        let ins = ins.replace('#', "");
        // "jr1: jr C,jr2+0x10": the label is this line, jr2 the next one (at 2)
        let ins = match ins.split_once(':') {
            Some((l, r)) if l.trim().starts_with("jr") => r.to_string(),
            _ => ins,
        };
        let ins = (1..=9).fold(ins, |s, k| s.replace(&format!("jr{}+", k), "2+"));
        let ins = ins.trim();
        let (mn, rest) = match ins.find(char::is_whitespace) {
            Some(i) => (ins[..i].to_ascii_lowercase(), ins[i..].trim().to_string()),
            None => (ins.to_ascii_lowercase(), String::new()),
        };
        let mut ops: Vec<String> = if rest.is_empty() { Vec::new() } else { rest.split(',').map(|o| o.trim().to_string()).collect() };
        for o in ops.iter_mut() {
            let lo = o.to_ascii_lowercase();
            for r in ["(ix)", "(iy)"] {
                if lo.ends_with(r) && lo.len() > 4 {
                    *o = format!("({}+{})", &r[1..3], &o[..o.len() - 4]);
                }
            }
            if o.starts_with('.') {
                *o = format!("0{}", &o[1..]);
            }
        }
        if ["add", "adc", "sbc"].contains(&mn.as_str()) && ops.len() == 1 {
            ops.insert(0, "a".into());
        }
        if ["sub", "and", "or", "xor", "cp", "rl", "rlc", "rr", "rrc", "sla", "sra", "srl"].contains(&mn.as_str()) && ops.len() == 2 && ops[0].eq_ignore_ascii_case("a") {
            ops.remove(0);
        }
        format!("{} {}", mn, ops.join(","))
    }

    /// Every Z80 and HD64180 (Z180) instruction in SDCC's own assembler test
    /// (tests/tz80.asm, from SDCC's ASxxxx, GPL v3; used here unchanged, as
    /// test data only) that this assembler takes must give exactly the bytes
    /// the file lists. The ZX Spectrum Next section after `.zxn` isn't Z180.
    #[test]
    fn sdcc_tz80_encodings() {
        let file = include_str!("../tests/tz80.asm");
        let (mut same, mut refused) = (0, Vec::new());
        let mut wrong = Vec::new();
        for (n, line) in file.lines().enumerate() {
            let t = line.trim();
            if t.starts_with(".zxn") {
                break;
            }
            if t.is_empty() || t.starts_with(';') || t.starts_with('.') || t.contains('=') {
                continue;
            }
            let Some((ins, comment)) = t.split_once(';') else { continue };
            let want: Vec<u8> = comment.split_whitespace().take_while(|w| w.len() == 2).filter_map(|w| u8::from_str_radix(w, 16).ok()).collect();
            if want.is_empty() {
                continue;
            }
            let ours = from_sdas(ins);
            let src = format!("OFFSET EQU 55h\nN EQU 20h\nNN EQU 0584h\n        ORG 0\n        {}\n", ours);
            match assemble(&src) {
                Ok(o) => {
                    let got: Vec<u8> = (0..want.len().max(1) + 4).take_while(|&i| o.used[i]).map(|i| o.image[i]).collect();
                    if got == want {
                        same += 1;
                    } else {
                        wrong.push(format!("tz80.asm line {}: {} -> {:02X?}, the file says {:02X?}", n + 1, ours, got, want));
                    }
                }
                Err(_) => refused.push(ours),
            }
        }
        println!("tz80.asm: {} instructions give the listed bytes, {} not taken: {}", same, refused.len(), refused.join("; "));
        assert!(wrong.is_empty(), "{} wrong encodings:\n{}", wrong.len(), wrong.join("\n"));
        // the assembler takes the instructions the compiler and runtime use,
        // not all of them; it must still take a good share of the file
        assert!(same >= 560, "only {} of tz80.asm's instructions assembled ({} refused)", same, refused.len());
        // and every HD64180 instruction the runtime uses is among them
        for z in ["in0 a,(n)", "out0 (n),a", "mlt bc", "mlt de", "mlt hl"] {
            assert!(!refused.contains(&from_sdas(z)), "{} refused", z);
        }
    }

    /// RT_MUL's arithmetic (three MLT products, H*D dropped) gives the low 16
    /// bits of every product, signed or not, and the runtime uses MLT for it.
    #[test]
    fn multiply_with_mlt() {
        let mul = |a: u16, b: u16| -> u16 {
            let (h, l, d, e) = ((a >> 8) as u8, a as u8, (b >> 8) as u8, b as u8);
            let mid = ((h as u16 * e as u16) as u8).wrapping_add((l as u16 * d as u16) as u8);
            let le = l as u16 * e as u16;
            ((le >> 8) as u8).wrapping_add(mid) as u16 * 256 + (le & 0xFF)
        };
        let mut x: u32 = 12345;
        for _ in 0..200_000 {
            x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
            let (a, b) = ((x >> 16) as u16, (x >> 3) as u16);
            assert_eq!(mul(a, b), a.wrapping_mul(b), "{} * {}", a as i16, b as i16);
        }
        for (a, b) in [(0u16, 0u16), (0xFFFF, 0xFFFF), (0x8000, 0xFFFF), (300, 300), (255, 255), (256, 256)] {
            assert_eq!(mul(a, b), a.wrapping_mul(b));
        }
        let src = format!("{}\nUSER_MAIN: JP RT_END\nRT_VCOUNT EQU 0\nRT_VTAB:\n", include_str!("runtime.asm"));
        let at = src.find("RT_MUL:").unwrap();
        let body = &src[at..at + 600];
        assert!(body.contains("MLT BC") && body.contains("MLT HL"));
    }

    #[test]
    fn runtime_assembles() {        let src = format!("{}\nUSER_MAIN: JP RT_END\nRT_VCOUNT EQU 0\nRT_VTAB:\n", include_str!("runtime.asm"));
        assemble(&src).unwrap();
    }
}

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
    };
    let lines: Vec<&str> = src.lines().collect();
    for (i, raw) in lines.iter().enumerate() {
        a.line = i + 1;
        let start = a.pc;
        let before = a.written();
        a.do_line(raw).map_err(|e| format!("assembler line {}: {} ({})", i + 1, e, raw.trim()))?;
        let n = a.written() - before;
        a.list.push((i + 1, start, n, raw.to_string()));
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

    #[test]
    fn runtime_assembles() {
        let src = format!("{}\nUSER_MAIN: JP RT_END\n", include_str!("runtime.asm"));
        assemble(&src).unwrap();
    }
}

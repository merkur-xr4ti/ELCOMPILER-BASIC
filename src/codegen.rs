//! BASIC statements to Z80 assembly. Numbers are 16-bit (-32768..32767),
//! worked out in HL; text is a length byte and up to 31 characters.

use crate::basic::{function, Cond, Expr, PrintItem, Stmt, Target};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Where the compiled program starts (after the runtime and SAY at 63A3).
pub const CODE_START: u32 = 0x6500;
/// Variables start here; the runtime uses E000-E0FF.
const RAM_START: u32 = 0xE100;
/// Keep at least 1 KB for the stack below FFFF.
const RAM_END: u32 = 0xFC00;
/// The same in an upgrade image, whose RAM ends at FD00 (lib.rs).
const RAM_END_UPGRADE: u32 = 0xF900;
const STR_SIZE: u32 = 32;
const STR_MAX: usize = 31;

thread_local! {
    /// The folder PROMPT's file names are taken from (the program's own).
    static SOURCE_FOLDER: std::cell::RefCell<Option<std::path::PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// Where the program being compiled is, for PROMPT's WAV files (the current
/// folder when none is set). Set it before compiling, on the same thread.
pub fn set_source_folder(p: Option<std::path::PathBuf>) {
    SOURCE_FOLDER.with(|f| *f.borrow_mut() = p);
}

/// A PROMPT's WAV file as prompt bytes.
fn load_prompt(name: &str) -> Result<Vec<u8>, String> {
    let p = std::path::Path::new(name);
    let full = if p.is_absolute() { p.to_path_buf() } else { SOURCE_FOLDER.with(|f| f.borrow().clone()).unwrap_or_default().join(p) };
    let b = std::fs::read(&full).map_err(|e| format!("can't read {} ({})", full.display(), e))?;
    crate::voice::wav_to_prompt(&b)
}

enum Block {
    If { next: Option<String>, end: String, line: usize },
    /// `lim`: an operand (`(F_LIM_3)` or a number); `step`: a fixed step,
    /// or the variable holding it.
    For { var: String, lim: String, step: Result<i64, String>, body: String, check: String, exit: String, line: usize },
    While { top: String, exit: String, line: usize },
    Do { top: String, exit: String, line: usize },
}

pub struct Gen {
    out: Vec<String>,
    vars: BTreeSet<String>,
    strvars: BTreeSet<String>,
    arrays: BTreeMap<String, i64>,
    hidden: Vec<String>,
    strings: Vec<String>,
    string_ids: HashMap<String, usize>,
    labels: BTreeSet<String>,
    jumps: Vec<(String, usize)>,
    blocks: Vec<Block>,
    temps: usize,
    /// Text temporaries made the text being built, and how often.
    dests: BTreeMap<String, usize>,
    n: usize,
    line: usize,
}

type R<T> = Result<T, String>;

fn is_str(e: &Expr) -> bool {
    match e {
        Expr::Str(_) | Expr::StrVar(_) => true,
        Expr::Call(f, _) => function(f).map(|f| f.2).unwrap_or(false),
        Expr::Bin("+", l, _) => is_str(l),
        _ => false,
    }
}

/// A number expression's value when it is constant, as the program would
/// work it out (16-bit, wrapping; comparisons -1 / 0). / and MOD are left to
/// the runtime.
fn fold(e: &Expr) -> Option<i64> {
    let w = |v: i64| (v as i16) as i64;
    match e {
        // out of range: left for int() to refuse
        Expr::Num(n) if (-32768..=65535).contains(n) => Some(w(*n)),
        Expr::Neg(x) => fold(x).map(|v| w(v.wrapping_neg())),
        Expr::Not(x) => fold(x).map(|v| w(!v)),
        Expr::Call(f, a) if a.is_empty() && f == "TRUE" => Some(-1),
        Expr::Call(f, a) if a.is_empty() && f == "FALSE" => Some(0),
        Expr::Bin(op, l, r) if !is_str(l) && !is_str(r) => {
            let (a, b) = (fold(l)? as i16, fold(r)? as i16);
            let t = |c: bool| if c { -1 } else { 0 };
            Some(match *op {
                "+" => a.wrapping_add(b) as i64,
                "-" => a.wrapping_sub(b) as i64,
                "*" => a.wrapping_mul(b) as i64,
                "AND" => (a & b) as i64,
                "OR" => (a | b) as i64,
                "XOR" => (a ^ b) as i64,
                "=" => t(a == b),
                "<>" => t(a != b),
                "<" => t(a < b),
                ">" => t(a > b),
                "<=" => t(a <= b),
                ">=" => t(a >= b),
                _ => return None,
            })
        }
        _ => None,
    }
}

/// An expression that is always -1 or 0: a comparison, TRUE / FALSE, the
/// phone's yes/no functions, and NOT / AND / OR of those.
fn boolean(e: &Expr) -> bool {
    match e {
        Expr::Bin(op, l, r) => match *op {
            "=" | "<>" | "<" | ">" | "<=" | ">=" => true,
            "AND" | "OR" => boolean(l) && boolean(r),
            _ => false,
        },
        Expr::Not(x) => boolean(x),
        Expr::Call(f, a) if a.is_empty() => {
            matches!(f.as_str(), "TRUE" | "FALSE" | "OFFHOOK" | "ONHOOK" | "RINGING" | "ANSWERED" | "CARRIER" | "PROGBUTTON")
        }
        _ => false,
    }
}

/// An expression whose working out changes nothing (it reads no key, coin
/// or modem byte, and draws no random number), so it may be skipped.
fn pure(e: &Expr) -> bool {
    match e {
        Expr::Num(_) | Expr::Str(_) | Expr::StrVar(_) | Expr::Var(_) => true,
        Expr::Neg(x) | Expr::Not(x) => pure(x),
        Expr::Bin(_, l, r) => pure(l) && pure(r),
        Expr::Call(f, a) => !matches!(f.as_str(), "KEY" | "GETKEY" | "COIN" | "MODEMIN" | "RND" | "IN") && a.iter().all(pure),
    }
}

/// The flag that means the opposite.
fn invert(flag: &str) -> &'static str {
    match flag {
        "Z" => "NZ",
        "NZ" => "Z",
        "C" => "NC",
        "NC" => "C",
        "M" => "P",
        "P" => "M",
        "PE" => "PO",
        _ => "PE",
    }
}

/// Tidy the generated lines: a JP to the very next line goes, a load of what
/// was just stored goes, and a conditional jump over a jump becomes one jump.
fn peephole(out: &mut Vec<String>) {
    let ins = |s: &str| s.strip_prefix("        ").map(|t| t.to_string());
    let label = |s: &str| if !s.starts_with(' ') { s.strip_suffix(':').map(|t| t.to_string()) } else { None };
    loop {
        let mut changed = false;
        let mut i = 0;
        while i < out.len() {
            let a = ins(&out[i]);
            // JP X, then (labels including) X:
            if let Some(t) = a.as_deref().and_then(|t| t.strip_prefix("JP ")) {
                if !t.contains(',') && !t.starts_with('(') {
                    let mut j = i + 1;
                    let mut hit = false;
                    while j < out.len() {
                        match label(&out[j]) {
                            Some(l) if l == t => {
                                hit = true;
                                break;
                            }
                            Some(_) => j += 1,
                            None => break,
                        }
                    }
                    if hit {
                        out.remove(i);
                        changed = true;
                        continue;
                    }
                }
            }
            if i + 2 < out.len() {
                // JP cc,L1 / JP L2 / L1:  ->  JP !cc,L2 / L1:
                if let (Some(x), Some(y), Some(l)) = (a.as_deref(), ins(&out[i + 1]), label(&out[i + 2])) {
                    if let (Some((cc, l1)), Some(l2)) = (x.strip_prefix("JP ").and_then(|t| t.split_once(',')), y.strip_prefix("JP ")) {
                        if l1 == l && !l2.contains(',') && !l2.starts_with('(') && ["Z", "NZ", "C", "NC", "M", "P", "PE", "PO"].contains(&cc) {
                            out[i] = format!("        JP {},{}", invert(cc), l2);
                            out.remove(i + 1);
                            changed = true;
                            continue;
                        }
                    }
                }
            }
            if i + 1 < out.len() {
                // LD (V),HL / LD HL,(V): HL already holds it
                if let (Some(x), Some(y)) = (a.as_deref(), ins(&out[i + 1])) {
                    if let (Some(v), Some(w)) = (x.strip_prefix("LD (").and_then(|t| t.strip_suffix("),HL")), y.strip_prefix("LD HL,(").and_then(|t| t.strip_suffix(')'))) {
                        if v == w {
                            out.remove(i + 1);
                            changed = true;
                            continue;
                        }
                    }
                }
            }
            i += 1;
        }
        if !changed {
            break;
        }
    }
    // a load of what HL already holds: storing HL somewhere keeps it, so
    // "LD HL,5 / LD (A),HL / LD HL,5 / LD (B),HL" needs the second load no more
    let mut hl: Option<String> = None;
    let mut i = 0;
    while i < out.len() {
        let Some(t) = ins(&out[i]) else {
            hl = None; // a label: reached from elsewhere too
            i += 1;
            continue;
        };
        if let Some(x) = t.strip_prefix("LD HL,") {
            if hl.as_deref() == Some(x) {
                out.remove(i);
                continue;
            }
            hl = Some(x.to_string());
        } else if let Some(v) = t.strip_prefix("LD (").and_then(|v| v.strip_suffix("),HL")) {
            // HL is now also what V holds; a load from memory HL came from may differ now
            if hl.as_deref().is_some_and(|h| h.starts_with('(')) && hl.as_deref() != Some(&format!("({})", v)) {
                hl = None;
            }
            if hl.is_none() {
                hl = Some(format!("({})", v));
            }
        } else {
            hl = None;
        }
        i += 1;
    }
}

/// `e` with the variables in `c` replaced by their values.
fn sub_e(e: &Expr, c: &HashMap<String, i64>) -> Expr {
    match e {
        Expr::Var(v) => match c.get(v) {
            Some(&n) => Expr::Num(n),
            None => e.clone(),
        },
        Expr::Call(f, a) => Expr::Call(f.clone(), a.iter().map(|x| sub_e(x, c)).collect()),
        Expr::Neg(x) => Expr::Neg(Box::new(sub_e(x, c))),
        Expr::Not(x) => Expr::Not(Box::new(sub_e(x, c))),
        Expr::Bin(op, l, r) => Expr::Bin(op, Box::new(sub_e(l, c)), Box::new(sub_e(r, c))),
        _ => e.clone(),
    }
}

fn sub_stmts(v: &[(usize, Stmt)], c: &HashMap<String, i64>) -> Vec<(usize, Stmt)> {
    v.iter().map(|(l, s)| (*l, sub_stmt(s, c))).collect()
}

fn sub_stmt(s: &Stmt, c: &HashMap<String, i64>) -> Stmt {
    let f = |e: &Expr| sub_e(e, c);
    let cond = |x: &Option<Cond>| match x {
        Some(Cond::While(e)) => Some(Cond::While(f(e))),
        Some(Cond::Until(e)) => Some(Cond::Until(f(e))),
        None => None,
    };
    match s {
        Stmt::Let(t, e) => {
            let t = match t {
                Target::Elem(n, i) => Target::Elem(n.clone(), f(i)),
                t => t.clone(),
            };
            Stmt::Let(t, f(e))
        }
        Stmt::Print(items, nl) => Stmt::Print(
            items
                .iter()
                .map(|i| match i {
                    PrintItem::Expr(e) => PrintItem::Expr(f(e)),
                    PrintItem::Tab => PrintItem::Tab,
                })
                .collect(),
            *nl,
        ),
        Stmt::If(e, a, b) => Stmt::If(f(e), sub_stmts(a, c), sub_stmts(b, c)),
        Stmt::IfBlock(e) => Stmt::IfBlock(f(e)),
        Stmt::ElseIf(e) => Stmt::ElseIf(f(e)),
        Stmt::For(v, a, b, st) => Stmt::For(v.clone(), f(a), f(b), st.as_ref().map(f)),
        Stmt::While(e) => Stmt::While(f(e)),
        Stmt::Do(x) => Stmt::Do(cond(x)),
        Stmt::Loop(x) => Stmt::Loop(cond(x)),
        Stmt::Pause(e) => Stmt::Pause(f(e)),
        Stmt::Say(e, p, m) => Stmt::Say(f(e), p.as_ref().map(f), m.as_ref().map(f)),
        Stmt::Dial(e) => Stmt::Dial(f(e)),
        Stmt::Out(a, b) => Stmt::Out(f(a), f(b)),
        Stmt::Poke(a, b) => Stmt::Poke(f(a), f(b)),
        Stmt::NvPoke(a, b) => Stmt::NvPoke(f(a), f(b)),
        Stmt::ModemOut(e) => Stmt::ModemOut(f(e)),
        s => s.clone(),
    }
}

/// The number variables an expression reads.
fn reads(e: &Expr, out: &mut BTreeSet<String>) {
    match e {
        Expr::Var(v) => {
            out.insert(v.clone());
        }
        Expr::Call(_, a) => a.iter().for_each(|x| reads(x, out)),
        Expr::Neg(x) | Expr::Not(x) => reads(x, out),
        Expr::Bin(_, l, r) => {
            reads(l, out);
            reads(r, out);
        }
        _ => {}
    }
}

/// How many times each number variable is set (a FOR counts twice).
fn count_sets(v: &[(usize, Stmt)], n: &mut HashMap<String, usize>) {
    for (_, s) in v {
        match s {
            Stmt::Let(Target::Var(x), _) => *n.entry(x.clone()).or_default() += 1,
            Stmt::For(x, ..) => *n.entry(x.clone()).or_default() += 2,
            Stmt::If(_, a, b) => {
                count_sets(a, n);
                count_sets(b, n);
            }
            _ => {}
        }
    }
}

/// Fixed values: a number variable set once, to a constant, in the
/// straight run of statements the program starts with (before any label,
/// jump, IF or loop) and not read before that, holds that value wherever it
/// is read. Its reads become the number (so `NVOPT + &H240` is worked out
/// now) and it needs no RAM. A SLEEP restart runs the same lines again.
fn propagate(stmts: &[(usize, Stmt)]) -> Vec<(usize, Stmt)> {
    let mut sets = HashMap::new();
    count_sets(stmts, &mut sets);
    let mut c: HashMap<String, i64> = HashMap::new();
    let mut read = BTreeSet::new();
    let mut drop = BTreeSet::new();
    for (i, (_, s)) in stmts.iter().enumerate() {
        let s = sub_stmt(s, &c);
        match &s {
            Stmt::Label(_) | Stmt::If(..) | Stmt::IfBlock(_) | Stmt::ElseIf(_) | Stmt::Else | Stmt::EndIf | Stmt::For(..) | Stmt::Next(_)
            | Stmt::While(_) | Stmt::Wend | Stmt::Do(_) | Stmt::Loop(_) | Stmt::Exit(_) | Stmt::Goto(_) | Stmt::Gosub(_) | Stmt::Return
            | Stmt::End | Stmt::Sleep => break,
            Stmt::Let(Target::Var(n), e) if !is_str(e) && sets.get(n) == Some(&1) && !read.contains(n) => {
                if let Some(v) = fold(e) {
                    c.insert(n.clone(), v);
                    drop.insert(i);
                    continue;
                }
            }
            _ => {}
        }
        // what this statement reads (its other expressions)
        let mut r = BTreeSet::new();
        if let Stmt::Let(Target::Elem(_, x), _) = &s {
            reads(x, &mut r);
        }
        match &s {
            Stmt::Let(_, e) | Stmt::Pause(e) | Stmt::Dial(e) | Stmt::ModemOut(e) => reads(e, &mut r),
            Stmt::Say(a, b, c) => {
                reads(a, &mut r);
                b.iter().chain(c.iter()).for_each(|x| reads(x, &mut r));
            }
            Stmt::Out(a, b) | Stmt::Poke(a, b) | Stmt::NvPoke(a, b) => {
                reads(a, &mut r);
                reads(b, &mut r);
            }
            Stmt::Print(items, _) => items.iter().for_each(|it| {
                if let PrintItem::Expr(e) = it {
                    reads(e, &mut r)
                }
            }),
            _ => {}
        }
        read.extend(r);
    }
    stmts.iter().enumerate().filter(|(i, _)| !drop.contains(i)).map(|(_, (l, s))| (*l, sub_stmt(s, &c))).collect()
}

fn shown(label: &str) -> String {
    label.trim_start_matches("L_").trim_start_matches("U_").to_string()
}

impl Gen {
    pub fn new() -> Self {
        Gen {
            out: Vec::new(),
            vars: BTreeSet::new(),
            strvars: BTreeSet::new(),
            arrays: BTreeMap::new(),
            hidden: Vec::new(),
            strings: Vec::new(),
            string_ids: HashMap::new(),
            labels: BTreeSet::new(),
            jumps: Vec::new(),
            blocks: Vec::new(),
            temps: 0,
            dests: BTreeMap::new(),
            n: 0,
            line: 0,
        }
    }

    fn e(&mut self, s: impl Into<String>) {
        self.out.push(format!("        {}", s.into()));
    }
    fn label(&mut self, l: &str) {
        self.out.push(format!("{}:", l));
    }
    fn fresh(&mut self) -> String {
        self.n += 1;
        format!("G_{}", self.n)
    }
    fn err<T>(&self, m: impl Into<String>) -> R<T> {
        Err(format!("line {}: {}", self.line, m.into()))
    }
    fn temp(&mut self, d: usize) -> String {
        self.temps = self.temps.max(d + 1);
        format!("T_{}", d)
    }
    fn var(&mut self, n: &str) -> String {
        self.vars.insert(n.to_string());
        format!("V_{}", n)
    }
    fn strvar(&mut self, n: &str) -> String {
        self.strvars.insert(n.to_string());
        format!("S_{}", n.trim_end_matches('$'))
    }
    fn literal(&mut self, s: &str) -> R<String> {
        if s.len() > 255 {
            return self.err("text in quotes can be up to 255 characters");
        }
        if !s.is_ascii() {
            return self.err("text may only use plain (ASCII) characters");
        }
        let id = match self.string_ids.get(s) {
            Some(&i) => i,
            None => {
                self.strings.push(s.to_string());
                self.string_ids.insert(s.to_string(), self.strings.len() - 1);
                self.strings.len() - 1
            }
        };
        Ok(format!("STR_{}", id))
    }
    fn jump_to(&mut self, l: &str) {
        self.jumps.push((l.to_string(), self.line));
    }

    pub fn program(self, stmts: &[(usize, Stmt)], name: &str) -> R<String> {
        self.program_for(stmts, name, false)
    }

    /// The program's assembly. For an upgrade image (`upgrade`) the name goes
    /// after the image's marks and the code starts right after the runtime,
    /// flowing around its fixed SAY block (FLOW), all below the trampoline.
    pub fn program_for(mut self, stmts: &[(usize, Stmt)], name: &str, upgrade: bool) -> R<String> {
        let stmts = &propagate(stmts);
        // arrays first, so DIM can come anywhere
        for (line, s) in stmts {
            if let Stmt::Dim(v) = s {
                for (n, size) in v {
                    if *size < 0 || *size > 4000 {
                        return Err(format!("line {}: DIM {}({}): the size must be 0 to 4000", line, n, size));
                    }
                    if self.arrays.insert(n.clone(), size + 1).is_some() {
                        return Err(format!("line {}: the array {} is DIMmed twice", line, n));
                    }
                }
            }
        }
        // recordings carried in the program
        let mut prompts: BTreeMap<i64, Vec<u8>> = BTreeMap::new();
        for (line, s) in stmts {
            if let Stmt::Prompt(n, f) = s {
                let d = load_prompt(f).map_err(|e| format!("line {}: PROMPT {}: {}", line, n, e))?;
                if prompts.insert(*n, d).is_some() {
                    return Err(format!("line {}: PROMPT {} is given twice", line, n));
                }
            }
        }
        self.out.push("USER_MAIN:".into());
        for (line, s) in stmts {
            self.line = *line;
            self.stmt(s)?;
        }
        if let Some(b) = self.blocks.last() {
            let (what, line) = match b {
                Block::If { line, .. } => ("IF ... THEN without END IF", *line),
                Block::For { line, .. } => ("FOR without NEXT", *line),
                Block::While { line, .. } => ("WHILE without WEND", *line),
                Block::Do { line, .. } => ("DO without LOOP", *line),
            };
            return Err(format!("line {}: {}", line, what));
        }
        self.e("JP RT_END");
        let set = |t: &str| ["        PUSH HL".to_string(), format!("        LD HL,{}", t), "        LD (RT_SDEST),HL".to_string(), "        POP HL".to_string()];
        for (t, uses) in std::mem::take(&mut self.dests) {
            let call = format!("        CALL D_{}", t);
            if uses == 1 {
                // once: in place
                if let Some(i) = self.out.iter().position(|l| *l == call) {
                    self.out.splice(i..=i, set(&t));
                }
            } else {
                self.out.push(format!("D_{}:", t));
                self.out.extend(set(&t));
                self.out.push("        RET".into());
            }
        }
        for (l, line) in &self.jumps {
            if !self.labels.contains(l) {
                return Err(format!("line {}: there is no line or label {}", line, shown(l)));
            }
        }

        peephole(&mut self.out);
        if self.out.iter().any(|l| l.contains("RT_COLLECT") || l.contains("RT_REFUND"))
            && !self.out.iter().any(|l| l.contains("RT_CHARGENOW"))
        {
            // have the coin relay charged whenever the handset is lifted (a
            // program with CHARGE does it itself, when it wants)
            self.out.splice(1..1, ["        LD A,1".to_string(), "        LD (RT_COINUSE),A".to_string()]);
        }
        let mut asm = String::new();
        if upgrade {
            asm.push_str(&format!("; the program's name, after the upgrade image's marks\n        ORG 0C0h\n        DB {}0\n\n", name.bytes().take(60).map(|b| format!("{},", b)).collect::<String>()));
            asm.push_str("        ORG RT_FREE\n        FLOW\n");
        } else {
            asm.push_str(&format!("; the program's name\n        ORG 0A4h\n        DB {}0\n\n", name.bytes().take(80).map(|b| format!("{},", b)).collect::<String>()));
            asm.push_str(&format!("        ORG {:X}h\n", CODE_START));
        }
        for l in &self.out {
            asm.push_str(l);
            asm.push('\n');
        }
        asm.push_str("\n; text\n");
        for (i, s) in self.strings.iter().enumerate() {
            let mut b = vec![s.len().to_string()];
            b.extend(s.bytes().map(|c| c.to_string()));
            asm.push_str(&format!("STR_{}: DB {}\n", i, b.join(",")));
        }
        // the program's own prompts (PROMPT n, "file.wav"; SAY n, 2): a table
        // of start, length and the physical 64 KB bank the codec's DMA reads
        // them from (an upgrade image sits in the low RAM, 20000-27FFF; a ROM
        // build's program is the ROM itself, 00000-0DFFF), then the sound
        let bank = if upgrade { 2 } else { 0 };
        let count = prompts.keys().next_back().map(|n| n + 1).unwrap_or(0);
        asm.push_str(&format!("\n; the program's own prompts (SAY n, 2)\nRT_VCOUNT EQU {}\n", count));
        let table: Vec<String> = (0..count)
            .map(|n| match prompts.get(&n) {
                Some(d) => format!("VP_{},{},{}", n, d.len(), bank),
                None => "0,0,0".to_string(),
            })
            .collect();
        if table.is_empty() {
            asm.push_str("RT_VTAB:\n");
        } else {
            asm.push_str(&format!("RT_VTAB: DW {}\n", table.join(",")));
        }
        // one line each, so a prompt is never split; biggest first, so in an
        // upgrade image (where a prompt that would run into the SAY block
        // moves past it whole) the room below that block is filled best
        let mut order: Vec<(&i64, &Vec<u8>)> = prompts.iter().collect();
        order.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(b.0)));
        for (n, d) in order {
            asm.push_str(&format!("VP_{}: DB {}\n", n, d.iter().map(|b| b.to_string()).collect::<Vec<_>>().join(",")));
        }
        asm.push_str("\n; variables (RAM)\n");
        let mut at = RAM_START;
        let mut place = |name: String, size: u32, asm: &mut String| {
            asm.push_str(&format!("{} EQU {}\n", name, at));
            at += size;
        };
        for v in &self.vars {
            place(format!("V_{}", v), 2, &mut asm);
        }
        for h in &self.hidden {
            place(h.clone(), 2, &mut asm);
        }
        for (a, n) in &self.arrays {
            place(format!("A_{}", a), (*n as u32) * 2, &mut asm);
        }
        for s in &self.strvars {
            place(format!("S_{}", s.trim_end_matches('$')), STR_SIZE, &mut asm);
        }
        for t in 0..self.temps {
            place(format!("T_{}", t), STR_SIZE, &mut asm);
        }
        let end = if upgrade { RAM_END_UPGRADE } else { RAM_END };
        if at > end {
            return Err(format!("the variables need {} bytes of RAM; there are {} (make arrays smaller)", at - RAM_START, end - RAM_START));
        }
        Ok(asm)
    }

    fn stmt(&mut self, s: &Stmt) -> R<()> {
        match s {
            Stmt::Label(l) => {
                if !self.labels.insert(l.clone()) {
                    return self.err(format!("line number or label {} is used twice", shown(l)));
                }
                self.label(l);
            }
            Stmt::Let(t, e) => self.assign(t, e)?,
            Stmt::Print(items, newline) => {
                for it in items {
                    match it {
                        PrintItem::Tab => {
                            self.e("LD A,9");
                            self.e("CALL RT_PUTC");
                        }
                        PrintItem::Expr(e) if is_str(e) => {
                            self.str_ptr(e, 0)?;
                            self.e("CALL RT_PUTS");
                        }
                        PrintItem::Expr(e) => {
                            self.int(e, 0)?;
                            self.e("CALL RT_PRINTNUM");
                        }
                    }
                }
                if *newline {
                    self.e("CALL RT_NL");
                }
            }
            Stmt::If(c, then, els) => {
                let l_else = self.fresh();
                let l_end = self.fresh();
                self.cond(c, &l_else)?;
                for (line, s) in then {
                    self.line = *line;
                    self.stmt(s)?;
                }
                if !els.is_empty() {
                    self.e(format!("JP {}", l_end));
                }
                self.label(&l_else);
                for (line, s) in els {
                    self.line = *line;
                    self.stmt(s)?;
                }
                self.label(&l_end);
            }
            Stmt::IfBlock(c) => {
                let next = self.fresh();
                let end = self.fresh();
                self.cond(c, &next)?;
                self.blocks.push(Block::If { next: Some(next), end, line: self.line });
            }
            Stmt::ElseIf(c) => {
                let Some(Block::If { next, end, .. }) = self.blocks.pop() else {
                    return self.err("ELSEIF without IF ... THEN");
                };
                let Some(next) = next else {
                    return self.err("ELSEIF after ELSE");
                };
                self.e(format!("JP {}", end));
                self.label(&next);
                let n2 = self.fresh();
                self.cond(c, &n2)?;
                self.blocks.push(Block::If { next: Some(n2), end, line: self.line });
            }
            Stmt::Else => {
                let Some(Block::If { next, end, line }) = self.blocks.pop() else {
                    return self.err("ELSE without IF ... THEN");
                };
                let Some(next) = next else {
                    return self.err("two ELSEs for one IF");
                };
                self.e(format!("JP {}", end));
                self.label(&next);
                self.blocks.push(Block::If { next: None, end, line });
            }
            Stmt::EndIf => {
                let Some(Block::If { next, end, .. }) = self.blocks.pop() else {
                    return self.err("END IF without IF ... THEN");
                };
                if let Some(n) = next {
                    self.label(&n);
                }
                self.label(&end);
            }
            Stmt::For(v, a, b, step) => {
                for (x, what) in [(Some(a), "start"), (Some(b), "limit"), (step.as_ref(), "step")] {
                    if let Some(x) = x {
                        if is_str(x) {
                            return self.err(format!("the FOR {} must be a number", what));
                        }
                    }
                }
                let vl = self.var(v);
                let k = self.hidden.len();
                self.int(a, 0)?;
                // the check stores the counter from HL; a limit or step worked
                // out now may read the counter, so it is set first then
                let later = fold(b).is_none() || step.as_ref().is_some_and(|s| fold(s).is_none());
                if later {
                    self.e(format!("LD ({}),HL", vl));
                }
                // a fixed limit or step is written into the loop's code
                let lim = match fold(b) {
                    Some(n) => format!("{}", n & 0xFFFF),
                    None => {
                        let l = format!("F_LIM_{}", k);
                        self.hidden.push(l.clone());
                        self.int(b, 0)?;
                        self.e(format!("LD ({}),HL", l));
                        format!("({})", l)
                    }
                };
                let stp = match step {
                    None => Ok(1),
                    Some(s) => match fold(s) {
                        Some(n) => Ok(n),
                        None => {
                            let st = format!("F_STEP_{}", k);
                            self.hidden.push(st.clone());
                            self.int(s, 0)?;
                            self.e(format!("LD ({}),HL", st));
                            Err(st)
                        }
                    },
                };
                if later {
                    self.e(format!("LD HL,({})", vl));
                }
                let top = self.fresh();
                let check = self.fresh();
                let exit = self.fresh();
                // first check before the first pass (FOR I = 1 TO 0 runs no
                // times), with the counter's first value in HL
                self.e(format!("JP {}", check));
                self.label(&top);
                // the body follows; NEXT finishes it
                self.blocks.push(Block::For { var: v.clone(), lim, step: stp, body: top, check, exit, line: self.line });
            }
            Stmt::Next(v) => {
                let Some(Block::For { var, lim, step, body, check, exit, .. }) = self.blocks.pop() else {
                    return self.err("NEXT without FOR");
                };
                if let Some(v) = v {
                    if *v != var {
                        return self.err(format!("NEXT {} but the open loop is FOR {}", v, var));
                    }
                }
                let vl = format!("V_{}", var);
                self.e(format!("LD HL,({})", vl));
                match &step {
                    Ok(1) => self.e("INC HL"),
                    Ok(-1) => self.e("DEC HL"),
                    Ok(n) => {
                        self.e(format!("LD DE,{}", n & 0xFFFF));
                        self.e("ADD HL,DE");
                    }
                    Err(s) => {
                        self.e(format!("LD DE,({})", s));
                        self.e("ADD HL,DE");
                    }
                }
                // the check: HL holds the counter's new value
                self.label(&check);
                self.e(format!("LD ({}),HL", vl));
                match &step {
                    // going up: again while not (limit < counter)
                    Ok(n) if *n >= 0 => {
                        self.e("EX DE,HL");
                        self.e(format!("LD HL,{}", lim));
                        self.e("CALL RT_SCMP");
                        self.e(format!("JP NC,{}", body));
                    }
                    // going down: again while not (counter < limit)
                    Ok(_) => {
                        self.e(format!("LD DE,{}", lim));
                        self.e("CALL RT_SCMP");
                        self.e(format!("JP NC,{}", body));
                    }
                    Err(s) => {
                        self.e(format!("LD DE,{}", lim));
                        self.e(format!("LD BC,({})", s));
                        self.e("CALL RT_FORCHK");
                        self.e("LD A,H");
                        self.e("OR L");
                        self.e(format!("JP Z,{}", body));
                    }
                }
                self.label(&exit);
            }
            Stmt::While(c) => {
                let top = self.fresh();
                let exit = self.fresh();
                self.label(&top);
                self.cond(c, &exit)?;
                self.blocks.push(Block::While { top, exit, line: self.line });
            }
            Stmt::Wend => {
                let Some(Block::While { top, exit, .. }) = self.blocks.pop() else {
                    return self.err("WEND without WHILE");
                };
                self.e(format!("JP {}", top));
                self.label(&exit);
            }
            Stmt::Do(c) => {
                let top = self.fresh();
                let exit = self.fresh();
                self.label(&top);
                match c {
                    Some(Cond::While(e)) => self.cond(e, &exit)?,
                    Some(Cond::Until(e)) => self.cond_true(e, &exit)?,
                    None => {}
                }
                self.blocks.push(Block::Do { top, exit, line: self.line });
            }
            Stmt::Loop(c) => {
                let Some(Block::Do { top, exit, .. }) = self.blocks.pop() else {
                    return self.err("LOOP without DO");
                };
                match c {
                    None => self.e(format!("JP {}", top)),
                    Some(Cond::While(e)) => self.cond_true(e, &top)?,
                    Some(Cond::Until(e)) => self.cond(e, &top)?,
                }
                self.label(&exit);
            }
            Stmt::Exit(what) => {
                let exit = self.blocks.iter().rev().find_map(|b| match (b, what.as_str()) {
                    (Block::For { exit, .. }, "FOR") | (Block::Do { exit, .. }, "DO") | (Block::While { exit, .. }, "WHILE") => Some(exit.clone()),
                    _ => None,
                });
                match exit {
                    Some(x) => self.e(format!("JP {}", x)),
                    None => return self.err(format!("EXIT {} outside a {} loop", what, what)),
                }
            }
            Stmt::Goto(l) => {
                self.jump_to(l);
                self.e(format!("JP {}", l));
            }
            Stmt::Gosub(l) => {
                self.jump_to(l);
                self.e(format!("CALL {}", l));
            }
            Stmt::Return => self.e("RET"),
            Stmt::End => self.e("JP RT_END"),
            Stmt::Dim(_) => {}
            Stmt::Pause(e) => {
                self.int(e, 0)?;
                self.e("CALL RT_PAUSE");
            }
            Stmt::Say(n, page, most) => {
                if let Some(m) = most {
                    // RT_SAY takes it (and clears it) as it starts
                    self.int(m, 0)?;
                    self.e("LD (RT_SAYMAX),HL");
                }
                self.int(n, 0)?;
                match page {
                    Some(p) => {
                        self.e("PUSH HL");
                        self.int(p, 0)?;
                        self.e("EX DE,HL");
                        self.e("POP HL");
                    }
                    None => self.e("LD DE,0"),
                }
                self.e("LD A,L");
                self.e("CALL RT_SAY");
            }
            Stmt::Dial(e) => {
                if is_str(e) {
                    self.str_ptr(e, 0)?;
                } else {
                    // DIAL 911: the number's digits
                    self.int(e, 1)?;
                    let t = self.temp(0);
                    self.e(format!("LD DE,{}", t));
                    self.e("LD (RT_SDEST),DE");
                    self.e("XOR A");
                    self.e("LD (DE),A");
                    self.e("CALL RT_NUMSTR");
                    self.e(format!("LD HL,{}", t));
                }
                self.e("CALL RT_DIAL");
            }
            Stmt::Collect => self.e("CALL RT_COLLECT"),
            Stmt::Charge => self.e("CALL RT_CHARGENOW"),
            Stmt::Prompt(..) => {} // placed with the program's data
            Stmt::Refund => self.e("CALL RT_REFUND"),
            Stmt::ClearKeys => self.e("CALL RT_CLEARKEYS"),
            Stmt::Sleep => self.e("CALL RT_SLEEP"),
            Stmt::Answer => self.e("CALL RT_ANSWER"),
            Stmt::HangUp => self.e("CALL RT_HANGUP"),
            Stmt::ModemOut(e) => {
                if is_str(e) {
                    return self.err("MODEMOUT sends one byte: give it a number (0-255)");
                }
                self.int(e, 0)?;
                self.e("CALL RT_MODEMOUT");
            }
            Stmt::NvPoke(a, v) => {
                self.int(a, 0)?;
                self.load_de(v, 0)?;
                self.e("CALL RT_NVPOKE");
            }
            Stmt::Out(p, v) => {
                self.int(p, 0)?;
                self.load_de(v, 0)?;
                self.e("LD C,L");
                self.e("LD B,0");
                self.e("OUT (C),E");
            }
            Stmt::Poke(a, v) => {
                self.int(a, 0)?;
                self.load_de(v, 0)?;
                self.e("LD (HL),E");
            }
        }
        Ok(())
    }

    fn assign(&mut self, t: &Target, e: &Expr) -> R<()> {
        match t {
            Target::Var(n) => {
                if is_str(e) {
                    return self.err(format!("{} holds a number; use {}$ for text", n, n));
                }
                self.int(e, 0)?;
                let v = self.var(n);
                self.e(format!("LD ({}),HL", v));
            }
            Target::StrVar(n) => {
                if !is_str(e) {
                    return self.err(format!("{} holds text; use STR$() to turn a number into text", n));
                }
                if let Expr::Str(s) = e {
                    if s.len() > STR_MAX {
                        return self.err(format!("a text variable holds up to {} characters", STR_MAX));
                    }
                }
                self.str_ptr(e, 0)?;
                let v = self.strvar(n);
                self.e(format!("LD DE,{}", v));
                self.e(format!("LD BC,{}", STR_SIZE));
                self.e("LDIR");
            }
            Target::Elem(n, i) => {
                if is_str(e) {
                    return self.err("arrays hold numbers only");
                }
                if let (Some(k), Some(&size)) = (fold(i), self.arrays.get(n)) {
                    let k = k & 0xFFFF;
                    if k < size {
                        // a fixed element: stored like a variable
                        self.int(e, 0)?;
                        self.e(format!("LD (A_{}+{}),HL", n, k * 2));
                        return Ok(());
                    }
                }
                self.elem_addr(n, i)?;
                self.load_de(e, 0)?;
                self.e("LD (HL),E");
                self.e("INC HL");
                self.e("LD (HL),D");
            }
        }
        Ok(())
    }

    fn elem_addr(&mut self, n: &str, i: &Expr) -> R<()> {
        let Some(&size) = self.arrays.get(n) else {
            return self.err(format!("{}(...) is not a DIMmed array or a function", n));
        };
        if is_str(i) {
            return self.err("an array index must be a number");
        }
        if let Some(k) = fold(i) {
            let k = k & 0xFFFF;
            if k < size {
                // a fixed element: its address is known now
                self.e(format!("LD HL,A_{}+{}", n, k * 2));
                return Ok(());
            }
        }
        self.int(i, 0)?;
        self.e(format!("LD DE,A_{}", n));
        self.e(format!("LD BC,{}", size));
        self.e("CALL RT_IDX");
        Ok(())
    }

    /// Jump to `to` when the condition is false.
    fn cond(&mut self, c: &Expr, to: &str) -> R<()> {
        if is_str(c) {
            return self.err("a condition must be a number or comparison (compare text with = or <>)");
        }
        self.branch(c, to, false)
    }

    /// Jump to `to` when the condition is true.
    fn cond_true(&mut self, c: &Expr, to: &str) -> R<()> {
        if is_str(c) {
            return self.err("a condition must be a number or comparison");
        }
        self.branch(c, to, true)
    }

    /// Jump to `to` when the condition is `when` (true: not zero). A
    /// comparison sets the flags and jumps on them, without making its
    /// -1 / 0 first; AND and OR of comparisons stop as soon as the answer is
    /// known, when what they would skip has no side effects (KEY, COIN...).
    fn branch(&mut self, c: &Expr, to: &str, when: bool) -> R<()> {
        if let Some(v) = fold(c) {
            if (v != 0) == when {
                self.e(format!("JP {}", to));
            }
            return Ok(());
        }
        match c {
            Expr::Not(x) if boolean(x) => return self.branch(x, to, !when),
            Expr::Not(x) if !is_str(x) => {
                // NOT x is 0 only when x is -1 (FFFFh)
                self.int(x, 0)?;
                self.e("LD A,H");
                self.e("AND L");
                self.e("INC A");
                self.e(format!("JP {},{}", if when { "NZ" } else { "Z" }, to));
                return Ok(());
            }
            Expr::Bin("AND", l, r) if boolean(l) && boolean(r) && pure(r) => {
                if when {
                    let skip = self.fresh();
                    self.branch(l, &skip, false)?;
                    self.branch(r, to, true)?;
                    self.label(&skip);
                } else {
                    self.branch(l, to, false)?;
                    self.branch(r, to, false)?;
                }
                return Ok(());
            }
            Expr::Bin("OR", l, r) if boolean(l) && boolean(r) && pure(r) => {
                if when {
                    self.branch(l, to, true)?;
                    self.branch(r, to, true)?;
                } else {
                    let ok = self.fresh();
                    self.branch(l, &ok, true)?;
                    self.branch(r, to, false)?;
                    self.label(&ok);
                }
                return Ok(());
            }
            Expr::Bin(op, l, r) if matches!(*op, "=" | "<>") && is_str(l) && is_str(r) => {
                self.str_eq(l, r, 0)?;
                let holds = if *op == "=" { "Z" } else { "NZ" };
                let flag = if when { holds } else { invert(holds) };
                self.e(format!("JP {},{}", flag, to));
                return Ok(());
            }
            // a test of some bits of one byte: BIT, or AND
            Expr::Bin("AND", l, r)
                if !is_str(l) && fold(r).is_some_and(|k| {
                    let k = k & 0xFFFF;
                    k != 0 && (k <= 0xFF || k & 0xFF == 0)
                }) =>
            {
                let k = fold(r).unwrap_or(0) & 0xFFFF;
                self.int(l, 0)?;
                let (reg, b) = if k <= 0xFF { ("L", k) } else { ("H", k >> 8) };
                if b.count_ones() == 1 {
                    self.e(format!("BIT {},{}", b.trailing_zeros(), reg));
                } else {
                    self.e(format!("LD A,{}", reg));
                    self.e(format!("AND {}", b));
                }
                self.e(format!("JP {},{}", if when { "NZ" } else { "Z" }, to));
                return Ok(());
            }
            Expr::Bin(op, l, r) if matches!(*op, "=" | "<>" | "<" | ">" | "<=" | ">=") && !is_str(l) && !is_str(r) => {
                // against a constant, > n is >= n+1 and <= n is < n+1: no swap
                let mut op: &str = op;
                let k = fold(r);
                let k = match (op, k) {
                    (">", Some(n)) if n < 32767 => {
                        op = ">=";
                        Some(n + 1)
                    }
                    ("<=", Some(n)) if n < 32767 => {
                        op = "<";
                        Some(n + 1)
                    }
                    _ => k,
                };
                let rk = k.map(Expr::Num);
                let r: &Expr = match &rk {
                    Some(x) => x,
                    None => r,
                };
                self.int(l, 0)?;
                let zero = k == Some(0);
                // the flag that says the comparison holds
                let holds = if matches!(op, "=" | "<>") && matches!(k, Some(-3..=3)) {
                    // 0, or near it: counted down (or up) to 0
                    let n = k.unwrap_or(0);
                    for _ in 0..n.abs() {
                        self.e(if n > 0 { "DEC HL" } else { "INC HL" });
                    }
                    self.e("LD A,H");
                    self.e("OR L");
                    if op == "=" { "Z" } else { "NZ" }
                } else if zero && matches!(op, "<" | ">=") {
                    self.e("BIT 7,H");
                    if op == "<" { "NZ" } else { "Z" }
                } else {
                    self.load_de(r, 0)?;
                    match op {
                        "=" | "<>" => {
                            self.e("OR A");
                            self.e("SBC HL,DE");
                            if op == "=" { "Z" } else { "NZ" }
                        }
                        _ => {
                            // C when HL < DE (signed); > and <= swap the sides
                            if matches!(op, ">" | "<=") {
                                self.e("EX DE,HL");
                            }
                            self.e("CALL RT_SCMP");
                            if matches!(op, "<" | ">") { "C" } else { "NC" }
                        }
                    }
                };
                let flag = if when { holds.to_string() } else { invert(holds).to_string() };
                self.e(format!("JP {},{}", flag, to));
                return Ok(());
            }
            _ => {}
        }
        self.int(c, 0)?;
        self.e("LD A,H");
        self.e("OR L");
        self.e(format!("JP {},{}", if when { "NZ" } else { "Z" }, to));
        Ok(())
    }

    /// The right-hand side into DE, HL kept.
    fn load_de(&mut self, r: &Expr, d: usize) -> R<()> {
        match self.simple_de(r) {
            Some(s) => self.e(s),
            None => {
                self.e("PUSH HL");
                self.int(r, d)?;
                self.e("EX DE,HL");
                self.e("POP HL");
            }
        }
        Ok(())
    }

    /// Load DE with a simple value without touching HL.
    fn simple_de(&mut self, e: &Expr) -> Option<String> {
        if let Some(v) = fold(e) {
            return Some(format!("LD DE,{}", v & 0xFFFF));
        }
        match e {
            Expr::Var(v) => Some(format!("LD DE,({})", self.var(v))),
            _ => None,
        }
    }

    /// A number expression into HL. Text temporaries from depth `d` up.
    fn int(&mut self, e: &Expr, d: usize) -> R<()> {
        match e {
            Expr::Num(n) => {
                if *n < -32768 || *n > 65535 {
                    return self.err(format!("{} is outside -32768..32767", n));
                }
                self.e(format!("LD HL,{}", n & 0xFFFF));
            }
            Expr::Str(_) | Expr::StrVar(_) => return self.err("text used where a number is needed"),
            Expr::Var(v) => {
                let v = self.var(v);
                self.e(format!("LD HL,({})", v));
            }
            Expr::Neg(x) => {
                self.int(x, d)?;
                self.e("CALL RT_NEGHL");
            }
            Expr::Not(x) => {
                self.int(x, d)?;
                self.e("CALL RT_NOT");
            }
            Expr::Bin(op, l, r) => {
                if is_str(l) || is_str(r) {
                    if !(is_str(l) && is_str(r)) {
                        return self.err("text and a number can't be mixed (use STR$ or VAL)");
                    }
                    if *op != "=" && *op != "<>" {
                        if *op == "+" {
                            return self.err("text joined with + is text, not a number");
                        }
                        return self.err(format!("text can only be compared with = or <>, not {}", op));
                    }
                    self.str_eq(l, r, d)?;
                    if *op == "<>" {
                        self.e("CALL RT_NOT");
                    }
                    return Ok(());
                }
                if let Some(v) = fold(e) {
                    // all constant: worked out here
                    self.e(format!("LD HL,{}", v & 0xFFFF));
                    return Ok(());
                }
                self.int(l, d)?;
                // a small constant on the right: shorter forms
                let k = fold(r);
                match (*op, k) {
                    ("+", Some(n @ 1..=3)) | ("-", Some(n @ -3..=-1)) => {
                        for _ in 0..n.abs() {
                            self.e("INC HL");
                        }
                        return Ok(());
                    }
                    ("-", Some(n @ 1..=3)) | ("+", Some(n @ -3..=-1)) => {
                        for _ in 0..n.abs() {
                            self.e("DEC HL");
                        }
                        return Ok(());
                    }
                    ("+" | "-", Some(0)) | ("*", Some(1)) => return Ok(()),
                    ("*", Some(n)) if [2, 4, 8, 16, 32].contains(&n) => {
                        for _ in 0..(n as u32).trailing_zeros() {
                            self.e("ADD HL,HL");
                        }
                        return Ok(());
                    }
                    ("*", Some(256)) => {
                        self.e("LD H,L");
                        self.e("LD L,0");
                        return Ok(());
                    }
                    _ => {}
                }
                if !(matches!(*op, "AND" | "OR" | "XOR") && k.is_some()) {
                    self.load_de(r, d)?;
                }
                match *op {
                    "+" => self.e("ADD HL,DE"),
                    "-" => {
                        self.e("OR A");
                        self.e("SBC HL,DE");
                    }
                    "*" => self.e("CALL RT_MUL"),
                    "/" => self.e("CALL RT_DIV"),
                    "MOD" => self.e("CALL RT_MOD"),
                    "=" => self.e("CALL RT_EQ"),
                    "<>" => self.e("CALL RT_NE"),
                    "<" => self.e("CALL RT_LT"),
                    ">" => self.e("CALL RT_GT"),
                    "<=" => self.e("CALL RT_LE"),
                    ">=" => self.e("CALL RT_GE"),
                    "AND" | "OR" | "XOR" if k.is_some() => {
                        // with a constant: byte by byte, the bytes that can't change left alone
                        let k = k.unwrap_or(0) & 0xFFFF;
                        for (a, b) in [("L", k & 0xFF), ("H", k >> 8)] {
                            match (*op, b) {
                                ("AND", 0xFF) | ("OR" | "XOR", 0) => {}
                                ("AND", 0) => self.e(format!("LD {},0", a)),
                                ("OR", 0xFF) => self.e(format!("LD {},0FFh", a)),
                                _ => {
                                    self.e(format!("LD A,{}", a));
                                    self.e(format!("{} {}", op, b));
                                    self.e(format!("LD {},A", a));
                                }
                            }
                        }
                    }
                    "AND" => self.e("CALL RT_AND"),
                    "OR" => self.e("CALL RT_OR"),
                    "XOR" => self.e("CALL RT_XOR"),
                    _ => return self.err(format!("unknown operator {}", op)),
                }
            }
            Expr::Call(f, args) => {
                if function(f).is_none() {
                    return self.elem(f, &args[0]);
                }
                let simple = |s: &mut Self, call: &str| s.e(call.to_string());
                match f.as_str() {
                    "ABS" => {
                        self.int(&args[0], d)?;
                        self.e("CALL RT_ABS");
                    }
                    "RND" => {
                        self.int(&args[0], d)?;
                        self.e("CALL RT_RND");
                    }
                    "PEEK" => {
                        self.int(&args[0], d)?;
                        self.e("LD L,(HL)");
                        self.e("LD H,0");
                    }
                    "NVPEEK" => {
                        self.int(&args[0], d)?;
                        self.e("CALL RT_NVPEEK");
                    }
                    "MODEMIN" => simple(self, "CALL RT_MODEMIN"),
                    "CARRIER" => simple(self, "CALL RT_CARRIER"),
                    "IN" => {
                        self.int(&args[0], d)?;
                        self.e("LD C,L");
                        self.e("LD B,0");
                        self.e("IN L,(C)");
                        self.e("LD H,0");
                    }
                    "LEN" | "VAL" | "ASC" => {
                        if !is_str(&args[0]) {
                            return self.err(format!("{} needs text", f));
                        }
                        self.str_ptr(&args[0], d)?;
                        match f.as_str() {
                            "LEN" => {
                                self.e("LD L,(HL)");
                                self.e("LD H,0");
                            }
                            "VAL" => self.e("CALL RT_VAL"),
                            _ => self.e("CALL RT_ASC"),
                        }
                    }
                    "KEY" => simple(self, "CALL RT_KEY"),
                    "GETKEY" => simple(self, "CALL RT_GETKEY"),
                    "OFFHOOK" => simple(self, "CALL RT_OFFHOOK"),
                    "ONHOOK" => simple(self, "CALL RT_ONHOOK"),
                    "RINGING" => simple(self, "CALL RT_RINGING"),
                    "ANSWERED" => simple(self, "CALL RT_ANSWERED"),
                    "PROGBUTTON" => simple(self, "CALL RT_PROGBTN"),
                    "CREDIT" => simple(self, "LD HL,(RT_CREDIT)"),
                    "COIN" => simple(self, "CALL RT_COIN"),
                    "TICKS" => simple(self, "LD HL,(RT_TICKS)"),
                    "COINTICKS" => simple(self, "LD HL,(RT_COINT)"),
                    "HOUR" => simple(self, "CALL RT_HOURS"),
                    "MINUTE" => simple(self, "CALL RT_MINS"),
                    "TRUE" => simple(self, "LD HL,0FFFFh"),
                    "FALSE" => simple(self, "LD HL,0"),
                    _ => return self.err(format!("{} gives text, not a number", f)),
                }
            }
        }
        Ok(())
    }

    fn elem(&mut self, n: &str, i: &Expr) -> R<()> {
        if let (Some(k), Some(&size)) = (fold(i), self.arrays.get(n)) {
            let k = k & 0xFFFF;
            if k < size {
                self.e(format!("LD HL,(A_{}+{})", n, k * 2));
                return Ok(());
            }
        }
        self.elem_addr(n, i)?;
        self.e("LD A,(HL)");
        self.e("INC HL");
        self.e("LD H,(HL)");
        self.e("LD L,A");
        Ok(())
    }

    /// HL = address of the text (a variable, a constant, or temporary `d`).
    fn str_ptr(&mut self, e: &Expr, d: usize) -> R<()> {
        match e {
            Expr::Str(s) => {
                let l = self.literal(s)?;
                self.e(format!("LD HL,{}", l));
            }
            Expr::StrVar(v) => {
                let l = self.strvar(v);
                self.e(format!("LD HL,{}", l));
            }
            _ => {
                let t = self.temp(d);
                // HL isn't kept here, so no need to save it
                self.e(format!("LD HL,{}", t));
                self.e("LD (RT_SDEST),HL");
                self.e("LD (HL),0");
                self.append(e, d)?;
                self.e(format!("LD HL,{}", t));
            }
        }
        Ok(())
    }

    /// Make temporary `t` the text being built, keeping HL, DE, BC and the
    /// flags: a call to a small routine the program carries (D_T_0...).
    fn set_dest(&mut self, t: &str) {
        *self.dests.entry(t.to_string()).or_default() += 1;
        self.e(format!("CALL D_{}", t));
    }

    /// HL = true when two texts are equal, and Z set (RT_SEQ leaves it so).
    /// A constant or variable is loaded straight into DE.
    fn str_eq(&mut self, l: &Expr, r: &Expr, d: usize) -> R<()> {
        let simple = |e: &Expr| matches!(e, Expr::Str(_) | Expr::StrVar(_));
        // equal either way round, and a simple text has no side effects
        let (l, r) = if simple(l) && !simple(r) { (r, l) } else { (l, r) };
        self.str_ptr(l, d)?;
        match r {
            Expr::Str(s) => {
                let s = self.literal(s)?;
                self.e(format!("LD DE,{}", s));
            }
            Expr::StrVar(v) => {
                let s = self.strvar(v);
                self.e(format!("LD DE,{}", s));
            }
            _ => {
                self.e("PUSH HL");
                self.str_ptr(r, d + 1)?;
                self.e("POP DE");
            }
        }
        self.e("CALL RT_SEQ");
        Ok(())
    }

    /// Add text expression `e` to temporary `d` (already started).
    fn append(&mut self, e: &Expr, d: usize) -> R<()> {
        let t = format!("T_{}", d);
        match e {
            Expr::Bin("+", l, r) => {
                self.append(l, d)?;
                if !is_str(r) {
                    return self.err("text and a number can't be joined with + (use STR$)");
                }
                self.append(r, d)?;
            }
            Expr::Str(_) | Expr::StrVar(_) => {
                self.str_ptr(e, d + 1)?;
                self.set_dest(&t);
                self.e("CALL RT_SAPP");
            }
            Expr::Call(f, args) => {
                let tail = |s: &mut Self| s.set_dest(&t);
                match f.as_str() {
                    "CHR$" => {
                        self.int(&args[0], d + 1)?;
                        tail(self);
                        self.e("LD A,L");
                        self.e("CALL RT_SADDCH");
                    }
                    "STR$" => {
                        self.int(&args[0], d + 1)?;
                        tail(self);
                        self.e("CALL RT_NUMSTR");
                    }
                    "LEFT$" | "RIGHT$" | "MID$" => {
                        if !is_str(&args[0]) {
                            return self.err(format!("{} needs text first", f));
                        }
                        for a in &args[1..] {
                            if is_str(a) {
                                return self.err(format!("{} needs numbers after the text", f));
                            }
                        }
                        self.str_ptr(&args[0], d + 1)?;
                        self.e("PUSH HL");
                        match f.as_str() {
                            "LEFT$" => {
                                self.int(&args[1], d + 2)?;
                                self.e("LD B,H");
                                self.e("LD C,L");
                                self.e("LD HL,1");
                                self.e("POP DE");
                                tail(self);
                                self.e("CALL RT_SMID");
                            }
                            "RIGHT$" => {
                                self.int(&args[1], d + 2)?;
                                self.e("POP DE");
                                tail(self);
                                self.e("CALL RT_SRIGHT");
                            }
                            _ => {
                                if let Some(n) = args.get(2) {
                                    self.int(n, d + 2)?;
                                } else {
                                    self.e("LD HL,255");
                                }
                                self.e("PUSH HL");
                                self.int(&args[1], d + 2)?;
                                self.e("POP BC");
                                self.e("POP DE");
                                tail(self);
                                self.e("CALL RT_SMID");
                            }
                        }
                    }
                    _ => return self.err(format!("{} gives a number, not text", f)),
                }
            }
            _ => return self.err("expected text"),
        }
        Ok(())
    }
}

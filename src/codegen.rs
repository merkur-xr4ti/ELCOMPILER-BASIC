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
const STR_SIZE: u32 = 32;
const STR_MAX: usize = 31;

enum Block {
    If { next: Option<String>, end: String, line: usize },
    For { var: String, lim: String, step: String, body: String, check: String, exit: String, line: usize },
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

    pub fn program(mut self, stmts: &[(usize, Stmt)], name: &str) -> R<String> {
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
        for (l, line) in &self.jumps {
            if !self.labels.contains(l) {
                return Err(format!("line {}: there is no line or label {}", line, shown(l)));
            }
        }

        let mut asm = String::new();
        asm.push_str(&format!("; the program's name\n        ORG 0A4h\n        DB {}0\n\n", name.bytes().take(80).map(|b| format!("{},", b)).collect::<String>()));
        asm.push_str(&format!("        ORG {:X}h\n", CODE_START));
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
        if at > RAM_END {
            return Err(format!("the variables need {} bytes of RAM; there are {} (make arrays smaller)", at - RAM_START, RAM_END - RAM_START));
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
                let lim = format!("F_LIM_{}", k);
                let stp = format!("F_STEP_{}", k);
                self.hidden.push(lim.clone());
                self.hidden.push(stp.clone());
                self.int(a, 0)?;
                self.e(format!("LD ({}),HL", vl));
                self.int(b, 0)?;
                self.e(format!("LD ({}),HL", lim));
                match step {
                    Some(s) => self.int(s, 0)?,
                    None => self.e("LD HL,1"),
                }
                self.e(format!("LD ({}),HL", stp));
                let top = self.fresh();
                let check = self.fresh();
                let exit = self.fresh();
                // first check before the first pass (FOR I = 1 TO 0 runs no times)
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
                self.e(format!("LD DE,({})", step));
                self.e("ADD HL,DE");
                self.e(format!("LD ({}),HL", vl));
                self.label(&check);
                self.e(format!("LD HL,({})", vl));
                self.e(format!("LD DE,({})", lim));
                self.e(format!("LD BC,({})", step));
                self.e("CALL RT_FORCHK");
                self.e("LD A,H");
                self.e("OR L");
                self.e(format!("JP Z,{}", body));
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
            Stmt::Say(n, page) => {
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
            Stmt::Refund => self.e("CALL RT_REFUND"),
            Stmt::ClearKeys => self.e("CALL RT_CLEARKEYS"),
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
                self.e("PUSH HL");
                self.int(v, 0)?;
                self.e("EX DE,HL");
                self.e("POP HL");
                self.e("CALL RT_NVPOKE");
            }
            Stmt::Out(p, v) => {
                self.int(p, 0)?;
                self.e("PUSH HL");
                self.int(v, 0)?;
                self.e("EX DE,HL");
                self.e("POP HL");
                self.e("LD C,L");
                self.e("LD B,0");
                self.e("OUT (C),E");
            }
            Stmt::Poke(a, v) => {
                self.int(a, 0)?;
                self.e("PUSH HL");
                self.int(v, 0)?;
                self.e("EX DE,HL");
                self.e("POP HL");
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
                self.elem_addr(n, i)?;
                self.e("PUSH HL");
                self.int(e, 0)?;
                self.e("EX DE,HL");
                self.e("POP HL");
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
        self.int(c, 0)?;
        self.e("LD A,H");
        self.e("OR L");
        self.e(format!("JP Z,{}", to));
        Ok(())
    }

    /// Jump to `to` when the condition is true.
    fn cond_true(&mut self, c: &Expr, to: &str) -> R<()> {
        if is_str(c) {
            return self.err("a condition must be a number or comparison");
        }
        self.int(c, 0)?;
        self.e("LD A,H");
        self.e("OR L");
        self.e(format!("JP NZ,{}", to));
        Ok(())
    }

    /// Load DE with a simple value without touching HL.
    fn simple_de(&mut self, e: &Expr) -> Option<String> {
        match e {
            Expr::Num(n) => Some(format!("LD DE,{}", n & 0xFFFF)),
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
                self.e("LD A,H");
                self.e("CPL");
                self.e("LD H,A");
                self.e("LD A,L");
                self.e("CPL");
                self.e("LD L,A");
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
                    self.str_ptr(l, d)?;
                    self.e("PUSH HL");
                    self.str_ptr(r, d + 1)?;
                    self.e("POP DE");
                    self.e("CALL RT_SEQ");
                    if *op == "<>" {
                        self.e("LD A,H");
                        self.e("CPL");
                        self.e("LD H,A");
                        self.e("LD A,L");
                        self.e("CPL");
                        self.e("LD L,A");
                    }
                    return Ok(());
                }
                self.int(l, d)?;
                match self.simple_de(r) {
                    Some(s) => self.e(s),
                    None => {
                        self.e("PUSH HL");
                        self.int(r, d)?;
                        self.e("EX DE,HL");
                        self.e("POP HL");
                    }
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
                    "AND" | "OR" | "XOR" => {
                        for (a, b) in [("L", "E"), ("H", "D")] {
                            self.e(format!("LD A,{}", a));
                            self.e(format!("{} {}", op, b));
                            self.e(format!("LD {},A", a));
                        }
                    }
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
                    "TRUE" => simple(self, "LD HL,0FFFFh"),
                    "FALSE" => simple(self, "LD HL,0"),
                    _ => return self.err(format!("{} gives text, not a number", f)),
                }
            }
        }
        Ok(())
    }

    fn elem(&mut self, n: &str, i: &Expr) -> R<()> {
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
                self.set_dest(&t);
                self.e(format!("LD HL,{}", t));
                self.e("LD (HL),0");
                self.append(e, d)?;
                self.e(format!("LD HL,{}", t));
            }
        }
        Ok(())
    }

    /// Make temporary `t` the text being built, keeping HL, DE and BC.
    fn set_dest(&mut self, t: &str) {
        self.e("PUSH HL");
        self.e(format!("LD HL,{}", t));
        self.e("LD (RT_SDEST),HL");
        self.e("POP HL");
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

//! Reading BASIC: words, then statements.

#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    Num(i64),
    Str(String),
    /// A name in capitals, ending in `$` for text.
    Word(String),
    /// + - * / = <> < > <= >= ( ) , ; :
    Sym(&'static str),
}

/// One source line as words, with its line number in the file.
pub struct Line {
    pub number: usize,
    pub toks: Vec<Tok>,
}

pub fn lex(src: &str) -> Result<Vec<Line>, String> {
    let mut lines = Vec::new();
    for (i, text) in src.lines().enumerate() {
        let number = i + 1;
        let err = |m: String| format!("line {}: {}", number, m);
        let c: Vec<char> = text.chars().collect();
        let mut toks = Vec::new();
        let mut p = 0;
        while p < c.len() {
            let ch = c[p];
            if ch.is_whitespace() {
                p += 1;
            } else if ch == '\'' {
                break; // comment
            } else if ch.is_ascii_digit() {
                let s = p;
                while p < c.len() && c[p].is_ascii_digit() {
                    p += 1;
                }
                let t: String = c[s..p].iter().collect();
                toks.push(Tok::Num(t.parse().map_err(|_| err(format!("{} is too big", t)))?));
            } else if ch == '&' && p + 1 < c.len() && (c[p + 1] == 'H' || c[p + 1] == 'h') {
                p += 2;
                let s = p;
                while p < c.len() && c[p].is_ascii_hexdigit() {
                    p += 1;
                }
                let t: String = c[s..p].iter().collect();
                toks.push(Tok::Num(i64::from_str_radix(&t, 16).map_err(|_| err(format!("&H{} is not a hex number", t)))?));
            } else if ch == '"' {
                p += 1;
                let mut s = String::new();
                loop {
                    if p >= c.len() {
                        return Err(err("text is missing its closing \"".into()));
                    }
                    if c[p] == '"' {
                        if p + 1 < c.len() && c[p + 1] == '"' {
                            s.push('"');
                            p += 2;
                            continue;
                        }
                        p += 1;
                        break;
                    }
                    s.push(c[p]);
                    p += 1;
                }
                toks.push(Tok::Str(s));
            } else if ch.is_ascii_alphabetic() || ch == '_' {
                let s = p;
                while p < c.len() && (c[p].is_ascii_alphanumeric() || c[p] == '_') {
                    p += 1;
                }
                if p < c.len() && c[p] == '$' {
                    p += 1;
                }
                let w: String = c[s..p].iter().collect::<String>().to_ascii_uppercase();
                if w == "REM" {
                    break;
                }
                toks.push(Tok::Word(w));
            } else {
                let two: String = c[p..(p + 2).min(c.len())].iter().collect();
                let sym = match two.as_str() {
                    "<>" => Some("<>"),
                    "<=" => Some("<="),
                    ">=" => Some(">="),
                    _ => None,
                };
                if let Some(s) = sym {
                    toks.push(Tok::Sym(s));
                    p += 2;
                    continue;
                }
                let s = match ch {
                    '+' => "+",
                    '-' => "-",
                    '*' => "*",
                    '/' => "/",
                    '=' => "=",
                    '<' => "<",
                    '>' => ">",
                    '(' => "(",
                    ')' => ")",
                    ',' => ",",
                    ';' => ";",
                    ':' => ":",
                    '?' => {
                        toks.push(Tok::Word("PRINT".into()));
                        p += 1;
                        continue;
                    }
                    _ => return Err(err(format!("unexpected character '{}'", ch))),
                };
                toks.push(Tok::Sym(s));
                p += 1;
            }
        }
        lines.push(Line { number, toks });
    }
    Ok(lines)
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Num(i64),
    Str(String),
    Var(String),
    StrVar(String),
    /// Array element, or a function call with arguments.
    Call(String, Vec<Expr>),
    Neg(Box<Expr>),
    Not(Box<Expr>),
    Bin(&'static str, Box<Expr>, Box<Expr>),
}

#[derive(Debug, Clone)]
pub enum Target {
    Var(String),
    StrVar(String),
    Elem(String, Expr),
}

#[derive(Debug, Clone)]
pub enum PrintItem {
    Expr(Expr),
    /// `,` between items: a tab.
    Tab,
}

#[derive(Debug, Clone)]
pub enum Cond {
    While(Expr),
    Until(Expr),
}

#[derive(Debug, Clone)]
pub enum Stmt {
    Label(String),
    Let(Target, Expr),
    Print(Vec<PrintItem>, bool),
    If(Expr, Vec<(usize, Stmt)>, Vec<(usize, Stmt)>),
    IfBlock(Expr),
    ElseIf(Expr),
    Else,
    EndIf,
    For(String, Expr, Expr, Option<Expr>),
    Next(Option<String>),
    While(Expr),
    Wend,
    Do(Option<Cond>),
    Loop(Option<Cond>),
    Exit(String),
    Goto(String),
    Gosub(String),
    Return,
    End,
    Dim(Vec<(String, i64)>),
    Pause(Expr),
    /// Prompt, voice ROM page, and the most hundredths of a second to play.
    Say(Expr, Option<Expr>, Option<Expr>),
    Dial(Expr),
    Collect,
    Refund,
    /// Charge the coin relay now (instead of at every lift).
    Charge,
    /// A recording carried in the program: its number (SAY n, 2) and WAV file.
    Prompt(i64, String),
    Out(Expr, Expr),
    Poke(Expr, Expr),
    ClearKeys,
    /// Switch the board off until the handset is lifted or the line rings.
    Sleep,
    /// Take the line with the modem (answer a data call).
    Answer,
    /// Let go of the line and switch the modem off.
    HangUp,
    /// Send a byte through the modem.
    ModemOut(Expr),
    /// Write a byte of battery-backed RAM.
    NvPoke(Expr, Expr),
}

/// Built-in functions: name, number of arguments (min, max), gives text.
pub const FUNCTIONS: &[(&str, usize, usize, bool)] = &[
    ("ABS", 1, 1, false),
    ("RND", 1, 1, false),
    ("LEN", 1, 1, false),
    ("VAL", 1, 1, false),
    ("ASC", 1, 1, false),
    ("PEEK", 1, 1, false),
    ("IN", 1, 1, false),
    ("KEY", 0, 0, false),
    ("GETKEY", 0, 0, false),
    ("OFFHOOK", 0, 0, false),
    ("ONHOOK", 0, 0, false),
    ("RINGING", 0, 0, false),
    ("ANSWERED", 0, 0, false),
    ("PROGBUTTON", 0, 0, false),
    ("CREDIT", 0, 0, false),
    ("COIN", 0, 0, false),
    ("TICKS", 0, 0, false),
    ("COINTICKS", 0, 0, false),
    ("HOUR", 0, 0, false),
    ("MINUTE", 0, 0, false),
    ("MODEMIN", 0, 0, false),
    ("CARRIER", 0, 0, false),
    ("NVPEEK", 1, 1, false),
    ("TRUE", 0, 0, false),
    ("FALSE", 0, 0, false),
    ("CHR$", 1, 1, true),
    ("STR$", 1, 1, true),
    ("LEFT$", 2, 2, true),
    ("RIGHT$", 2, 2, true),
    ("MID$", 2, 3, true),
];

const KEYWORDS: &[&str] = &[
    "LET", "PRINT", "IF", "THEN", "ELSE", "ELSEIF", "END", "ENDIF", "FOR", "TO", "STEP", "NEXT", "WHILE", "WEND", "DO", "LOOP",
    "UNTIL", "EXIT", "GOTO", "GOSUB", "RETURN", "DIM", "PAUSE", "SAY", "DIAL", "COLLECT", "REFUND", "CHARGE", "PROMPT", "OUT", "POKE",
    "CLEARKEYS", "STOP", "AND", "OR", "XOR", "NOT", "MOD", "REM", "MODEMON", "MODEMOFF", "MODEMOUT", "NVPOKE", "SLEEP",
];

pub fn is_reserved(w: &str) -> bool {
    KEYWORDS.contains(&w) || FUNCTIONS.iter().any(|f| f.0 == w)
}

pub fn function(w: &str) -> Option<(usize, usize, bool)> {
    FUNCTIONS.iter().find(|f| f.0 == w).map(|f| (f.1, f.2, f.3))
}

struct P<'a> {
    t: &'a [Tok],
    p: usize,
    line: usize,
}

type R<T> = Result<T, String>;

impl<'a> P<'a> {
    fn err<T>(&self, m: impl Into<String>) -> R<T> {
        Err(format!("line {}: {}", self.line, m.into()))
    }
    fn peek(&self) -> Option<&Tok> {
        self.t.get(self.p)
    }
    fn at_end(&self) -> bool {
        self.p >= self.t.len()
    }
    fn is_word(&self, w: &str) -> bool {
        matches!(self.peek(), Some(Tok::Word(x)) if x == w)
    }
    fn is_sym(&self, s: &str) -> bool {
        matches!(self.peek(), Some(Tok::Sym(x)) if *x == s)
    }
    fn eat_word(&mut self, w: &str) -> bool {
        if self.is_word(w) {
            self.p += 1;
            true
        } else {
            false
        }
    }
    fn eat_sym(&mut self, s: &str) -> bool {
        if self.is_sym(s) {
            self.p += 1;
            true
        } else {
            false
        }
    }
    fn want_sym(&mut self, s: &str) -> R<()> {
        if self.eat_sym(s) {
            Ok(())
        } else {
            self.err(format!("expected \"{}\" {}", s, self.here()))
        }
    }
    fn want_word(&mut self, w: &str) -> R<()> {
        if self.eat_word(w) {
            Ok(())
        } else {
            self.err(format!("expected {} {}", w, self.here()))
        }
    }
    fn here(&self) -> String {
        match self.peek() {
            None => "at the end of the line".into(),
            Some(Tok::Num(n)) => format!("before {}", n),
            Some(Tok::Str(s)) => format!("before \"{}\"", s),
            Some(Tok::Word(w)) => format!("before {}", w),
            Some(Tok::Sym(s)) => format!("before \"{}\"", s),
        }
    }
    /// A statement ends here (end of line, ':' or ELSE).
    fn stmt_end(&self) -> bool {
        self.at_end() || self.is_sym(":") || self.is_word("ELSE")
    }

    fn name(&mut self) -> R<String> {
        match self.peek().cloned() {
            Some(Tok::Word(w)) if !is_reserved(&w) => {
                self.p += 1;
                Ok(w)
            }
            Some(Tok::Word(w)) => self.err(format!("{} is a BASIC word and can't be used as a name", w)),
            _ => self.err(format!("expected a name {}", self.here())),
        }
    }

    fn target_label(&mut self) -> R<String> {
        match self.peek().cloned() {
            Some(Tok::Num(n)) => {
                self.p += 1;
                Ok(format!("L_{}", n))
            }
            Some(Tok::Word(w)) if !is_reserved(&w) && !w.ends_with('$') => {
                self.p += 1;
                Ok(format!("U_{}", w))
            }
            _ => self.err(format!("expected a line number or label {}", self.here())),
        }
    }

    // ---- expressions, lowest precedence first ----
    fn expr(&mut self) -> R<Expr> {
        let mut l = self.and_expr()?;
        loop {
            let op = if self.eat_word("OR") {
                "OR"
            } else if self.eat_word("XOR") {
                "XOR"
            } else {
                return Ok(l);
            };
            let r = self.and_expr()?;
            l = Expr::Bin(op, Box::new(l), Box::new(r));
        }
    }
    fn and_expr(&mut self) -> R<Expr> {
        let mut l = self.not_expr()?;
        while self.eat_word("AND") {
            let r = self.not_expr()?;
            l = Expr::Bin("AND", Box::new(l), Box::new(r));
        }
        Ok(l)
    }
    fn not_expr(&mut self) -> R<Expr> {
        if self.eat_word("NOT") {
            return Ok(Expr::Not(Box::new(self.not_expr()?)));
        }
        self.cmp_expr()
    }
    fn cmp_expr(&mut self) -> R<Expr> {
        let l = self.add_expr()?;
        for op in ["=", "<>", "<=", ">=", "<", ">"] {
            if self.eat_sym(op) {
                let r = self.add_expr()?;
                return Ok(Expr::Bin(op, Box::new(l), Box::new(r)));
            }
        }
        Ok(l)
    }
    fn add_expr(&mut self) -> R<Expr> {
        let mut l = self.mul_expr()?;
        loop {
            let op = if self.eat_sym("+") {
                "+"
            } else if self.eat_sym("-") {
                "-"
            } else {
                return Ok(l);
            };
            let r = self.mul_expr()?;
            l = Expr::Bin(op, Box::new(l), Box::new(r));
        }
    }
    fn mul_expr(&mut self) -> R<Expr> {
        let mut l = self.unary()?;
        loop {
            let op = if self.eat_sym("*") {
                "*"
            } else if self.eat_sym("/") {
                "/"
            } else if self.eat_word("MOD") {
                "MOD"
            } else {
                return Ok(l);
            };
            let r = self.unary()?;
            l = Expr::Bin(op, Box::new(l), Box::new(r));
        }
    }
    fn unary(&mut self) -> R<Expr> {
        if self.eat_sym("-") {
            return Ok(match self.unary()? {
                Expr::Num(n) => Expr::Num(-n),
                e => Expr::Neg(Box::new(e)),
            });
        }
        if self.eat_sym("+") {
            return self.unary();
        }
        self.primary()
    }
    fn primary(&mut self) -> R<Expr> {
        match self.peek().cloned() {
            Some(Tok::Num(n)) => {
                self.p += 1;
                Ok(Expr::Num(n))
            }
            Some(Tok::Str(s)) => {
                self.p += 1;
                Ok(Expr::Str(s))
            }
            Some(Tok::Sym("(")) => {
                self.p += 1;
                let e = self.expr()?;
                self.want_sym(")")?;
                Ok(e)
            }
            Some(Tok::Word(w)) => {
                if let Some((min, max, _)) = function(&w) {
                    self.p += 1;
                    let mut args = Vec::new();
                    if max > 0 {
                        self.want_sym("(")?;
                        loop {
                            args.push(self.expr()?);
                            if !self.eat_sym(",") {
                                break;
                            }
                        }
                        self.want_sym(")")?;
                    }
                    if args.len() < min || args.len() > max {
                        return self.err(format!("{} takes {} value{}", w, if min == max { min.to_string() } else { format!("{} or {}", min, max) }, if max == 1 { "" } else { "s" }));
                    }
                    return Ok(Expr::Call(w, args));
                }
                let n = self.name()?;
                if self.eat_sym("(") {
                    let i = self.expr()?;
                    self.want_sym(")")?;
                    return Ok(Expr::Call(n, vec![i]));
                }
                Ok(if n.ends_with('$') { Expr::StrVar(n) } else { Expr::Var(n) })
            }
            _ => self.err(format!("expected a value {}", self.here())),
        }
    }

    // ---- statements ----
    /// Statements up to the end of the line (or ELSE, for one-line IFs).
    fn stmts(&mut self, out: &mut Vec<(usize, Stmt)>, inline: bool) -> R<()> {
        loop {
            while self.eat_sym(":") {}
            if self.at_end() || (inline && self.is_word("ELSE")) {
                return Ok(());
            }
            self.stmt(out)?;
            if !self.stmt_end() {
                return self.err(format!("unexpected {}", self.here().trim_start_matches("before ")));
            }
        }
    }

    fn stmt(&mut self, out: &mut Vec<(usize, Stmt)>) -> R<()> {
        let line = self.line;
        let Some(Tok::Word(w)) = self.peek().cloned() else {
            return self.err(format!("expected a statement {}", self.here()));
        };
        let push = |out: &mut Vec<(usize, Stmt)>, s: Stmt| out.push((line, s));
        if !is_reserved(&w) || w == "LET" {
            self.eat_word("LET");
            let n = self.name()?;
            let t = if self.eat_sym("(") {
                let i = self.expr()?;
                self.want_sym(")")?;
                Target::Elem(n, i)
            } else if n.ends_with('$') {
                Target::StrVar(n)
            } else {
                Target::Var(n)
            };
            self.want_sym("=")?;
            let e = self.expr()?;
            push(out, Stmt::Let(t, e));
            return Ok(());
        }
        self.p += 1;
        match w.as_str() {
            "PRINT" => {
                let mut items = Vec::new();
                let mut newline = true;
                while !self.stmt_end() {
                    if self.eat_sym(";") {
                        newline = false;
                        continue;
                    }
                    if self.eat_sym(",") {
                        items.push(PrintItem::Tab);
                        newline = false;
                        continue;
                    }
                    items.push(PrintItem::Expr(self.expr()?));
                    newline = true;
                }
                push(out, Stmt::Print(items, newline));
            }
            "IF" => {
                let c = self.expr()?;
                if self.eat_word("GOTO") {
                    let l = self.target_label()?;
                    let mut els = Vec::new();
                    if self.eat_word("ELSE") {
                        self.else_part(&mut els)?;
                    }
                    push(out, Stmt::If(c, vec![(line, Stmt::Goto(l))], els));
                    return Ok(());
                }
                self.want_word("THEN")?;
                if self.at_end() {
                    push(out, Stmt::IfBlock(c));
                    return Ok(());
                }
                let mut then = Vec::new();
                if let Some(Tok::Num(_)) = self.peek() {
                    then.push((line, Stmt::Goto(self.target_label()?)));
                } else {
                    self.stmts(&mut then, true)?;
                }
                let mut els = Vec::new();
                if self.eat_word("ELSE") {
                    self.else_part(&mut els)?;
                }
                push(out, Stmt::If(c, then, els));
            }
            "ELSEIF" => {
                let c = self.expr()?;
                self.want_word("THEN")?;
                push(out, Stmt::ElseIf(c));
            }
            "ELSE" => {
                if self.eat_word("IF") {
                    let c = self.expr()?;
                    self.want_word("THEN")?;
                    push(out, Stmt::ElseIf(c));
                } else {
                    push(out, Stmt::Else);
                }
            }
            "ENDIF" => push(out, Stmt::EndIf),
            "END" => {
                if self.eat_word("IF") {
                    push(out, Stmt::EndIf);
                } else {
                    push(out, Stmt::End);
                }
            }
            "STOP" => push(out, Stmt::End),
            "FOR" => {
                let v = self.name()?;
                if v.ends_with('$') {
                    return self.err("a FOR counter must be a number variable");
                }
                self.want_sym("=")?;
                let a = self.expr()?;
                self.want_word("TO")?;
                let b = self.expr()?;
                let s = if self.eat_word("STEP") { Some(self.expr()?) } else { None };
                push(out, Stmt::For(v, a, b, s));
            }
            "NEXT" => {
                let v = if self.stmt_end() { None } else { Some(self.name()?) };
                push(out, Stmt::Next(v));
            }
            "WHILE" => {
                let c = self.expr()?;
                push(out, Stmt::While(c));
            }
            "WEND" => push(out, Stmt::Wend),
            "DO" => {
                let c = self.cond()?;
                push(out, Stmt::Do(c));
            }
            "LOOP" => {
                let c = self.cond()?;
                push(out, Stmt::Loop(c));
            }
            "EXIT" => {
                let what = match self.peek() {
                    Some(Tok::Word(x)) if x == "FOR" || x == "DO" || x == "WHILE" => x.clone(),
                    _ => return self.err("EXIT needs FOR, DO or WHILE"),
                };
                self.p += 1;
                push(out, Stmt::Exit(what));
            }
            "GOTO" => {
                let l = self.target_label()?;
                push(out, Stmt::Goto(l));
            }
            "GOSUB" => {
                let l = self.target_label()?;
                push(out, Stmt::Gosub(l));
            }
            "RETURN" => push(out, Stmt::Return),
            "DIM" => {
                let mut v = Vec::new();
                loop {
                    let n = self.name()?;
                    if n.ends_with('$') {
                        return self.err("arrays hold numbers only (no text arrays)");
                    }
                    self.want_sym("(")?;
                    let size = match self.peek() {
                        Some(Tok::Num(k)) => *k,
                        _ => return self.err("DIM needs a plain number for the size"),
                    };
                    self.p += 1;
                    self.want_sym(")")?;
                    v.push((n, size));
                    if !self.eat_sym(",") {
                        break;
                    }
                }
                push(out, Stmt::Dim(v));
            }
            "PAUSE" => {
                let e = self.expr()?;
                push(out, Stmt::Pause(e));
            }
            "SAY" => {
                let n = self.expr()?;
                let page = if self.eat_sym(",") { Some(self.expr()?) } else { None };
                // SAY n, page, most: play at most `most` hundredths of a second
                let most = if page.is_some() && self.eat_sym(",") { Some(self.expr()?) } else { None };
                push(out, Stmt::Say(n, page, most));
            }
            "DIAL" => {
                let e = self.expr()?;
                push(out, Stmt::Dial(e));
            }
            "PROMPT" => {
                // PROMPT n, "file.wav": a recording carried in the program,
                // played with SAY n, 2
                let n = match self.peek() {
                    Some(Tok::Num(k)) if (0..=127).contains(k) => *k,
                    _ => return self.err("PROMPT needs a plain number 0-127 first: PROMPT 1, \"hello.wav\""),
                };
                self.p += 1;
                self.want_sym(",")?;
                let f = match self.peek() {
                    Some(Tok::Str(s)) => s.clone(),
                    _ => return self.err("PROMPT needs the WAV file's name in quotes: PROMPT 1, \"hello.wav\""),
                };
                self.p += 1;
                push(out, Stmt::Prompt(n, f));
            }
            "COLLECT" => push(out, Stmt::Collect),
            "CHARGE" => push(out, Stmt::Charge),
            "REFUND" => push(out, Stmt::Refund),
            "CLEARKEYS" => push(out, Stmt::ClearKeys),
            "SLEEP" => push(out, Stmt::Sleep),
            "MODEMON" => push(out, Stmt::Answer),
            "MODEMOFF" => push(out, Stmt::HangUp),
            "MODEMOUT" => {
                let e = self.expr()?;
                push(out, Stmt::ModemOut(e));
            }
            "NVPOKE" => {
                let a = self.expr()?;
                self.want_sym(",")?;
                let b = self.expr()?;
                push(out, Stmt::NvPoke(a, b));
            }
            "OUT" | "POKE" => {
                let a = self.expr()?;
                self.want_sym(",")?;
                let b = self.expr()?;
                push(out, if w == "OUT" { Stmt::Out(a, b) } else { Stmt::Poke(a, b) });
            }
            _ => {
                self.p -= 1;
                return self.err(format!("{} can't start a statement", w));
            }
        }
        Ok(())
    }

    fn else_part(&mut self, out: &mut Vec<(usize, Stmt)>) -> R<()> {
        if let Some(Tok::Num(_)) = self.peek() {
            let l = self.target_label()?;
            out.push((self.line, Stmt::Goto(l)));
            Ok(())
        } else {
            self.stmts(out, true)
        }
    }

    fn cond(&mut self) -> R<Option<Cond>> {
        if self.eat_word("WHILE") {
            Ok(Some(Cond::While(self.expr()?)))
        } else if self.eat_word("UNTIL") {
            Ok(Some(Cond::Until(self.expr()?)))
        } else {
            Ok(None)
        }
    }
}

/// The whole program as (source line, statement).
pub fn parse(src: &str) -> Result<Vec<(usize, Stmt)>, String> {
    let mut out = Vec::new();
    for l in lex(src)? {
        let mut p = P { t: &l.toks, p: 0, line: l.number };
        if let Some(Tok::Num(n)) = p.peek() {
            out.push((l.number, Stmt::Label(format!("L_{}", n))));
            p.p += 1;
        }
        // name: at the start of a line is a label
        if let (Some(Tok::Word(w)), Some(Tok::Sym(":"))) = (p.t.get(p.p), p.t.get(p.p + 1)) {
            if !is_reserved(w) && !w.ends_with('$') {
                out.push((l.number, Stmt::Label(format!("U_{}", w))));
                p.p += 2;
            }
        }
        p.stmts(&mut out, false)?;
        if !p.at_end() {
            // a stray ELSE outside a one-line IF
            return p.err(format!("unexpected {}", p.here().trim_start_matches("before ")));
        }
    }
    Ok(out)
}

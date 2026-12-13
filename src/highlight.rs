//! Syntax colouring for the editor: splits BASIC source into coloured spans.
//! It follows the same word rules as the compiler's reader (`basic::lex`),
//! but never fails: half-typed lines still colour as far as they can.
//! Positions are in UTF-16 units, as Windows edit controls count them.

/// What a span of source is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Statements and operators: PRINT, IF, FOR, AND, MOD...
    Keyword,
    /// The payphone's own words: OFFHOOK, KEY, COIN, SAY, DIAL...
    Phone,
    /// Built-in functions: CHR$, LEFT$, ABS, PEEK...
    Function,
    /// Text in quotes.
    Text,
    /// Numbers, decimal or `&H` hex.
    Number,
    /// `'` or `REM` to the end of the line.
    Comment,
    /// Labels (`Idle:`), line numbers, and the names after GOTO / GOSUB.
    Label,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Span {
    pub start: usize,
    pub len: usize,
    pub kind: Kind,
}

const KEYWORDS: &[&str] = &[
    "LET", "PRINT", "IF", "THEN", "ELSE", "ELSEIF", "END", "ENDIF", "FOR", "TO", "STEP", "NEXT", "WHILE", "WEND", "DO", "LOOP",
    "UNTIL", "EXIT", "GOTO", "GOSUB", "RETURN", "DIM", "PAUSE", "STOP", "AND", "OR", "XOR", "NOT", "MOD",
];

const PHONE: &[&str] = &[
    "OFFHOOK", "ONHOOK", "KEY", "GETKEY", "CLEARKEYS", "SLEEP", "COIN", "CREDIT", "COLLECT", "REFUND", "CHARGE", "PROMPT", "SAY", "DIAL", "ANSWERED", "RINGING",
    "PROGBUTTON", "TICKS", "COINTICKS", "HOUR", "MINUTE","MODEMON", "MODEMOFF", "MODEMOUT", "MODEMIN", "CARRIER",
];

const FUNCTIONS: &[&str] = &[
    "ABS", "RND", "LEN", "VAL", "ASC", "CHR$", "STR$", "LEFT$", "RIGHT$", "MID$", "TRUE", "FALSE", "PEEK", "POKE", "IN", "OUT", "NVPEEK", "NVPOKE",
];

fn word_kind(w: &str) -> Option<Kind> {
    if KEYWORDS.contains(&w) {
        Some(Kind::Keyword)
    } else if PHONE.contains(&w) {
        Some(Kind::Phone)
    } else if FUNCTIONS.contains(&w) {
        Some(Kind::Function)
    } else {
        None
    }
}

/// Colour the whole source. Plain names, operators and spaces get no span.
pub fn spans(src: &str) -> Vec<Span> {
    let c: Vec<char> = src.chars().collect();
    // pos[i] = UTF-16 offset of c[i]; pos[c.len()] = the end
    let mut pos = Vec::with_capacity(c.len() + 1);
    let mut n = 0;
    for ch in &c {
        pos.push(n);
        n += ch.len_utf16();
    }
    pos.push(n);

    let mut out = Vec::new();
    let mut push = |s: usize, e: usize, kind: Kind| {
        if e > s {
            out.push(Span { start: pos[s], len: pos[e] - pos[s], kind });
        }
    };
    let eol = |c: &[char], p: usize| c[p] == '\n' || c[p] == '\r';

    let mut p = 0;
    while p < c.len() {
        // one line
        let mut first = true; // nothing but spaces before this point on the line
        let mut after_jump = false; // the last word was GOTO or GOSUB
        while p < c.len() && !eol(&c, p) {
            let ch = c[p];
            if ch.is_whitespace() {
                p += 1;
                continue;
            }
            let line_start = first;
            first = false;
            let jump = after_jump;
            after_jump = false;
            if ch == '\'' {
                let s = p;
                while p < c.len() && !eol(&c, p) {
                    p += 1;
                }
                push(s, p, Kind::Comment);
            } else if ch == '"' {
                let s = p;
                p += 1;
                while p < c.len() && !eol(&c, p) {
                    if c[p] == '"' {
                        if p + 1 < c.len() && c[p + 1] == '"' {
                            p += 2;
                            continue;
                        }
                        p += 1;
                        break;
                    }
                    p += 1;
                }
                push(s, p, Kind::Text);
            } else if ch.is_ascii_digit() {
                let s = p;
                while p < c.len() && c[p].is_ascii_digit() {
                    p += 1;
                }
                // a line number, or a line number jumped to
                push(s, p, if line_start || jump { Kind::Label } else { Kind::Number });
            } else if ch == '&' && p + 1 < c.len() && (c[p + 1] == 'H' || c[p + 1] == 'h') {
                let s = p;
                p += 2;
                while p < c.len() && c[p].is_ascii_hexdigit() {
                    p += 1;
                }
                push(s, p, Kind::Number);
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
                    while p < c.len() && !eol(&c, p) {
                        p += 1;
                    }
                    push(s, p, Kind::Comment);
                } else if let Some(k) = word_kind(&w) {
                    push(s, p, k);
                    after_jump = w == "GOTO" || w == "GOSUB";
                } else if line_start && p < c.len() && c[p] == ':' {
                    p += 1;
                    push(s, p, Kind::Label);
                } else if jump {
                    push(s, p, Kind::Label);
                }
            } else if ch == '?' {
                push(p, p + 1, Kind::Keyword);
                p += 1;
            } else {
                p += 1;
            }
        }
        // the line break(s)
        while p < c.len() && eol(&c, p) {
            p += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{spans, Kind};

    fn kinds(src: &str) -> Vec<(String, Kind)> {
        let u: Vec<u16> = src.encode_utf16().collect();
        spans(src).into_iter().map(|s| (String::from_utf16_lossy(&u[s.start..s.start + s.len]), s.kind)).collect()
    }

    #[test]
    fn colours_a_line() {
        let k = kinds("Idle: IF OFFHOOK THEN PRINT \"COST \"; CHR$(K); &H1F ' note\n10 GOTO Idle : rem done");
        let want = [
            ("Idle:", Kind::Label),
            ("IF", Kind::Keyword),
            ("OFFHOOK", Kind::Phone),
            ("THEN", Kind::Keyword),
            ("PRINT", Kind::Keyword),
            ("\"COST \"", Kind::Text),
            ("CHR$", Kind::Function),
            ("&H1F", Kind::Number),
            ("' note", Kind::Comment),
            ("10", Kind::Label),
            ("GOTO", Kind::Keyword),
            ("Idle", Kind::Label),
            ("rem done", Kind::Comment),
        ];
        let want: Vec<(String, Kind)> = want.iter().map(|(t, k)| (t.to_string(), *k)).collect();
        assert_eq!(k, want);
    }

    #[test]
    fn unfinished_text_and_utf16() {
        // an unclosed quote stops at the end of its line; positions count UTF-16
        let k = kinds("PRINT \"é😀\r? 5");
        assert_eq!(k[1], ("\"é😀".to_string(), Kind::Text));
        assert_eq!(k[2], ("?".to_string(), Kind::Keyword));
        assert_eq!(k[3], ("5".to_string(), Kind::Number));
    }

    #[test]
    fn examples_colour_without_gaps_in_comments() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
        for f in std::fs::read_dir(dir).unwrap() {
            let p = f.unwrap().path();
            if p.extension().map(|e| e == "bas").unwrap_or(false) {
                let src = std::fs::read_to_string(&p).unwrap();
                let s = spans(&src);
                assert!(s.iter().any(|s| s.kind == Kind::Keyword), "{}", p.display());
                assert!(s.windows(2).all(|w| w[0].start + w[0].len <= w[1].start), "{}", p.display());
            }
        }
    }
}

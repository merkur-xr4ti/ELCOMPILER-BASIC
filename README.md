# ELCOMPILER

BASIC for the Elcotel Series 5 payphone. ELCOMPILER turns a BASIC program
into a 64 KB program ROM for the phone's Z180 (HD64180) board, the same size
and layout as the 27C512 the Elcotel firmware comes on. Run it in the
Elcotel Series 5 emulator, or burn it to a 27C512.

![The Compile tab](docs/screenshots/compile-tab.png)

- A small BASIC with statements for the handset, keypad, coins, coin relay,
  voice prompts, dialing and the modem.
- A compiler and Z80/Z180 assembler written in Rust, with no other crates.
- A Windows window with a syntax-coloured editor and a voice ROM editor.
- Examples, including the stock Elcotel firmware's call handling and its
  remote programming by PNM Plus, rewritten in BASIC.

## Quick start

Ready-built Windows programs are in `bin/`:

```
bin\elcompiler.exe hello.bas                       -> hello.bin
bin\elcompiler.exe hello.bas -o rom\hello.bin --list
```

`--list` also writes `hello.lst`, the generated assembly with addresses and
bytes. You can also drag a `.bas` file onto `elcompiler.exe`. Started with
nothing after it (double-clicked), `elcompiler.exe` opens the window;
`bin\elcompiler-gui.exe` opens the same window without a console.

Then put the `.bin` in the emulator's `rom/` folder and pick it in its
**FW ROM** tab (it shows as `ELCOMPILER: <name>`), or open it with **Open a
firmware file...** there. Use the **Call** tab as usual: lift the handset,
press keys, drop coins. What the program `PRINT`s shows in the Call tab's
**Program output** box, and its voice prompts play through the speaker.

## An example

```basic
' A coin phone in a few lines: 911 is free, any 7-digit number costs 25 cents.
PRICE = 25

Idle:
    CLEARKEYS
    DO WHILE ONHOOK                 ' wait for the handset to be lifted
    LOOP
    N$ = ""
    DO                              ' collect the number
        K = GETKEY                  ' 0 if the handset goes down
        IF K = 0 THEN GOTO HungUp
        N$ = N$ + CHR$(K)
    LOOP UNTIL LEN(N$) = 7 OR N$ = "911"
    PRINT "DIALED "; N$
    IF N$ <> "911" THEN GOSUB Pay
    IF ONHOOK THEN GOTO HungUp
    DIAL N$                         ' touch tones on the line
    DO WHILE OFFHOOK                ' talk until the handset goes down
    LOOP

HungUp:
    IF CREDIT >= PRICE THEN COLLECT ELSE REFUND
    GOTO Idle

' "Please deposit twenty-five cents" until the coins are in
Pay:
    DO WHILE CREDIT < PRICE AND OFFHOOK
        SAY 31                      ' the phone's own voice prompts
        SAY 22
        SAY 5
        SAY 34
        PAUSE 3000
    LOOP
    RETURN
```

This is `examples/coinphone.bas`. The prompt numbers are those of the
phone's own voice ROM (31 "please deposit", 22 "twenty", 5 "five", 34
"cents").

## The window

### Compile

![After compiling](docs/screenshots/compiled.png)

Write programs with the BASIC coloured as you type: statements in blue, the
payphone's own words (`KEY`, `COIN`, `SAY`...) in purple, functions in teal,
text in red, numbers in green, comments in green italics, and labels and
line numbers in orange. **Compile (F5)** saves the program and writes its ROM
to the **ROM file** shown under the buttons: next to the `.bas` unless you
**Choose...** another place (`.lst` goes beside it when *Also write the
listing* is ticked). The box at the bottom says how much ROM it used, or
what's wrong and on which line, and that line is selected. Ctrl+N, Ctrl+O,
Ctrl+S, Ctrl+Z/Y and the usual cut, copy and paste keys work.

### Voice ROM

![The Voice ROM tab](docs/screenshots/voice-rom-tab.png)

See and edit a voice ROM (a 27C010, 128 KB; a smaller dump repeats to fill
128 KB, as it would on the board). Both 64 KB pages are listed side by side:
each prompt's number as `SAY` uses it (`SAY &H26` is page 0, `SAY &H26, 1`
page 1), where it starts, its length in bytes and seconds, and how much of
each page is used and free. Double-click a prompt (or press Enter, or
**Play**) to hear it as the emulator plays it.

- **Replace with WAV...** puts a WAV file in the picked slot. Any WAV works
  (mono or stereo, 8 to 32-bit or float, any rate): it's mixed to mono,
  resampled to 19,200 Hz, brought to a steady loudness and coded as CVSD.
- **Add WAV...** puts one in the first free slot of the page.
- **Export WAV...** writes a prompt as a 16-bit, 19,200 Hz WAV.
- **Clear** empties a slot.
- **Save as...** writes the edited ROM as a new 128 KB file, and asks before
  replacing the file you opened.

An edit that doesn't fit in its page is refused. Other prompts keep their
sound byte for byte, and their addresses unless the index has to grow.

The format: each page starts with an index of 4-byte entries, the start
offset in the page and the length in bytes (16-bit, low byte first). The
number of entries is the first entry's start / 4 (at most 128); an entry
0, 0 ends the list and a length under 2 is an empty slot. Sound is 1-bit
CVSD, the lowest bit of each byte first, at 19,200 bits a second. Unused
bytes are FF, as on a blank EPROM.

## The language

One statement per line, or several separated by `:`. Line numbers are
optional; labels are a name and a colon at the start of a line (`Idle:`).
Capitals don't matter. `'` or `REM` starts a comment.

**Numbers** are whole numbers from -32768 to 32767 (`&H1F` for hex).
Variables are names (`PRICE`, `N2`, `call_count`) and start at 0.
**Text** variables end in `$` (`N$`) and hold up to 31 characters; text in
quotes can be up to 255. **Arrays** of numbers: `DIM SCORE(10)` gives
`SCORE(0)` to `SCORE(10)`. True is -1 and false is 0; `IF` treats anything
but 0 as true.

| Operators, highest first | |
|---|---|
| `-` (negative) | |
| `*` `/` `MOD` | `/` rounds toward 0 |
| `+` `-` | `+` also joins text |
| `=` `<>` `<` `>` `<=` `>=` | text can be compared with `=` and `<>` |
| `NOT` | |
| `AND` | |
| `OR` `XOR` | |

### Statements

| Statement | |
|---|---|
| `X = 5`, `LET X = 5`, `N$ = "911"`, `A(I) = 3` | set a variable |
| `PRINT "COST "; C; " CENTS"` | `;` joins, `,` adds a tab, a `;` at the end keeps the line open. `?` is short for `PRINT` |
| `IF X > 3 THEN PRINT "BIG" ELSE PRINT "SMALL"` | on one line |
| `IF ... THEN` / `ELSEIF ... THEN` / `ELSE` / `END IF` | over several lines |
| `FOR I = 1 TO 10 STEP 2` ... `NEXT` | |
| `WHILE X < 5` ... `WEND` | |
| `DO` ... `LOOP`, with `WHILE x` or `UNTIL x` after `DO` or `LOOP` | |
| `EXIT FOR`, `EXIT DO`, `EXIT WHILE` | leave the loop |
| `GOTO Idle`, `GOSUB 500`, `RETURN` | jump to a label or line number |
| `END` (or `STOP`) | stop; the program also stops at its last line |
| `PAUSE 500` | wait 500 milliseconds |

### The payphone

| | |
|---|---|
| `OFFHOOK`, `ONHOOK` | true while the handset is lifted / hung up |
| `KEY` | the next key pressed, as its character code (`ASC("5")`, `ASC("#")`...), or 0 when no key is waiting. Presses wait in line (up to 15) |
| `GETKEY` | waits for a key and gives it; gives 0 if the handset is hung up |
| `CLEARKEYS` | forget keys waiting and coins not yet read by `COIN` |
| `COIN` | cents dropped since `COIN` was last read (nickel 5, dime 10, quarter 25) |
| `CREDIT` | cents dropped since the last `COLLECT` or `REFUND` |
| `COLLECT`, `REFUND` | pulse the coin relay: coins into the cash box, or back out the coin return. Both set `CREDIT` to 0 |
| `SAY n` / `SAY n, 1` | play voice prompt `n` (0-127) from the voice ROM's first or second page, and wait until it ends. Hanging up stops it |
| `DIAL N$` / `DIAL 911` | dial the digits (and `*`, `#`, `A`-`D`) as touch tones on the line; `,` waits a second. In the emulator this places the internet call |
| `ANSWERED` | true once the far end has answered (the line reversed polarity) |
| `RINGING` | true while ring voltage is on the line |
| `PROGBUTTON` | true while the program button is held |
| `TICKS` | hundredths of a second since the start (wraps after 327 seconds; take differences) |

### The modem (data calls, remote programming)

| | |
|---|---|
| `MODEMON` | answer a ringing line with the modem, as the stock firmware does for PNM Plus |
| `MODEMOFF` | hang up the data call and switch the modem off |
| `CARRIER` | true while the calling modem's carrier is heard |
| `MODEMIN` | the next byte the caller sent (0-255), or -1 when none is waiting (up to 128 wait in line) |
| `MODEMOUT n` | send byte `n` to the caller |
| `NVPEEK(addr)`, `NVPOKE addr, v` | read / write a byte of the board's battery-backed RAM (`addr` 0-32767, physical 30000 on), which keeps its contents when the power is off |

### Functions

| | |
|---|---|
| `ABS(x)`, `RND(n)` (0 to n-1) | |
| `LEN(t$)`, `VAL(t$)`, `ASC(t$)` | length, number in the text, code of its first character |
| `CHR$(n)`, `STR$(n)` | a character, a number as text |
| `LEFT$(t$, n)`, `RIGHT$(t$, n)`, `MID$(t$, start [, n])` | parts of text (`start` 1 = first character) |
| `TRUE`, `FALSE` | -1 and 0 |
| `PEEK(addr)`, `POKE addr, v` | read / write a byte of memory |
| `IN(port)`, `OUT port, v` | read / write an I/O port (below 40h: the Z180's own registers; 80-8F: the MSM6242 clock) |

## Examples

| File | What it does |
|---|---|
| `examples/hello.bas` | prints every key and coin, plays a prompt, refunds when you hang up |
| `examples/coinphone.bas` | the example above |
| `examples/payphone.bas` | a small coin phone: collects a number, free 911 and 1-800, 25 cents for the rest, dials it, keeps the coins only if the call was answered |
| `examples/prompts.bas` | type a prompt number and `#` to hear it (`*` first for the second page) |
| `examples/quiz.bas` | a 25-cent quiz: five spoken multiple choice questions, answered with 1, 2 or 3 on the keypad, then your score. Uses its own voice ROM, `examples/quiz-voice.bin` |
| `examples/elcotel.bas` | the stock Elcotel firmware's call handling (PCM 05.04.04) and its remote programming by PNM Plus, rewritten in BASIC: see [docs/elcotel.md](docs/elcotel.md) |

### The quiz's voice ROM

`examples/quiz-voice.bin` holds only the quiz's own recordings, made with
Windows' speech voice: page 0 has the talking (welcome, right, wrong, the
score) and page 1 the five questions. Choose it in the emulator's **Voice
ROM** tab to hear the quiz. The WAV files are in `examples/quiz-voice`. To
change the words, edit `examples/quiz-voice/record.ps1` and run it (or record
your own WAVs under the same names), then rebuild the ROM:

```
powershell -ExecutionPolicy Bypass -File examples\quiz-voice\record.ps1
cargo run --release --example quiz_voice
```

## What the ROM contains

| Address | |
|---|---|
| 0000 | start: sets up the memory map, the 10 ms timer and the serial port, clears RAM |
| 0040 | Z180 interrupt vectors (the 10 ms tick scans the keypad and coin switches; the modem's serial port) |
| 0098 | `ELCOMPILER` (where the Elcotel firmware keeps its version) and, at 00A4, the program's name |
| 0100 | the runtime: keypad, coins, coin relay, dialing, modem, arithmetic, text, `PRINT` |
| 63A3 | `SAY` (the same address as the stock firmware's prompt routine, so the emulator shows which prompt is playing) |
| 6500-DFFF | your program and its text (up to 31 KB) |

RAM is 8 KB of the board's low RAM at E000-FFFF: the runtime's own values
(and 128 bytes for what the modem receives), then your variables, then the
stack. The battery-backed RAM is only written by `NVPOKE`, and the EEPROM
never. `PRINT` goes out of the Z180's second serial port (ASCI1) at
9600 bit/s, 8N1.

The board's hardware (ports, the voice codec, the DTMF dialer, the coin
relay, the modem) was worked out from the Elcotel firmware for the
emulator; it has not been checked on a real board.

## Building

```
cargo build --release
```

This makes `target/release/elcompiler.exe` and
`target/release/elcompiler-gui.exe` (the window is Windows only: it uses
Windows' own controls). No other crates are needed. `cargo test` compiles
the examples and checks the assembler, the editor's colouring and the voice
ROM code, all on made-up ROMs.

| Source | |
|---|---|
| `src/basic.rs` | reading BASIC: words, then statements |
| `src/codegen.rs` | statements to Z180 assembly |
| `src/asm.rs` | the Z80/Z180 assembler |
| `src/runtime.asm` | the board runtime every ROM starts with |
| `src/highlight.rs` | syntax colouring for the editor |
| `src/voice.rs` | voice ROMs, CVSD and WAV files |
| `src/gui/` | the window (Windows) |

## Credits

Elcotel and PNM Plus are Elcotel's names; this project isn't connected
with Elcotel. It contains no Elcotel firmware, voice recordings or rate
files: programs that use the phone's own prompts need the phone's own voice
ROM.

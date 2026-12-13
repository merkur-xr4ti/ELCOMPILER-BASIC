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
- Firmware update files (.V94): a program sent to a stock phone over the
  line, as PNM Plus sends Elcotel's own updates.

## Quick start

Ready-built Windows programs are in `bin/`:

```
bin\elcompiler.exe examples\coinphone.bas         -> examples\coinphone.bin
bin\elcompiler.exe examples\coinphone.bas -o rom\coinphone.bin --list
```

`--list` also writes `coinphone.lst`, the generated assembly with addresses and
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
Ctrl+S, Ctrl+Z/Y and the usual cut, copy and paste keys work. **Make update
(.V94)** writes a firmware update file instead (see below).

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
| `SLEEP` | with the handset down: after a quiet second, switch the board off as the stock firmware does. Lifting the handset or a ring starts the program again **from its first line, with its variables cleared** (`NVPOKE` keeps values). Does nothing if the handset is up or is lifted first. Use it in the loop that waits for a caller: `DO WHILE ONHOOK` / `SLEEP` / `LOOP`. In an update file (.V94) a ring during `SLEEP` goes to the stock firmware, which answers, so the phone can still be called and sent [another program](#calling-in-to-change-the-program). A program that answers calls itself checks `RINGING` before `SLEEP` |
| `COIN` | cents dropped since `COIN` was last read (nickel 5, dime 10, quarter 25) |
| `CREDIT` | cents dropped since the last `COLLECT` or `REFUND` |
| `COLLECT`, `REFUND` | pulse the coin relay: coins into the cash box, or back out the coin return. Both set `CREDIT` to 0. They work in a call and after the handset is hung up |
| `CHARGE` | charge the coin relay now, staying on the line. A program with `COLLECT` or `REFUND` normally has it charged at every lift, as the stock firmware does (on the line, off for a second, on again: dial tone comes about 1.2 s after the lift, up to 6 s if the phone never signals the charge is done). A program with `CHARGE` skips that, so the handset gets the line at once, and charges when it says, for example after the first coin. `COLLECT` and `REFUND` still charge first if it hasn't been. Keys and coins are still counted while it charges |
| `PROMPT n, "file.wav"` | carry a recording in the program itself as its own prompt `n` (0-127), played with `SAY n, 2`. The WAV file (any rate, mono or stereo, 8 to 32-bit) is found next to the program, made into the phone's voice format (2,400 bytes a second) and put into the ROM or the .v94 update, so it reaches the phone with the program and the phone's voice ROM stays as it is. Room: about 10 s of sound in a small program's update, less as the program grows (the compiler says how much of the image is still free). `PROMPT` lines can go anywhere; they take no time when the program runs |
| `SAY n` / `SAY n, 1` / `SAY n, 2` | play voice prompt `n` (0-127) from the voice ROM's first or second page, or (`, 2`) one of the program's own `PROMPT`s, and wait until it ends. Hanging up stops it. `SAY n, page, t` plays at most `t` hundredths of a second of it, breaking off mid-word |
| `DIAL N$` / `DIAL 911` | dial the digits (and `*`, `#`, `A`-`D`) as touch tones on the line; `,` waits a second. With the handset down it takes the line first and gives it two seconds for dial tone; `MODEMOFF` or `SLEEP` lets go again. In the emulator this places the internet call |
| `ANSWERED` | true once the far end has answered (the line reversed polarity) |
| `RINGING` | true while ring voltage is on the line |
| `PROGBUTTON` | true while the program button is held |
| `TICKS` | hundredths of a second since the start (wraps after 327 seconds; take differences) |
| `COINTICKS` | `TICKS` when the last coin came in, even one dropped while a `SAY` was playing |
| `HOUR` | the hour on the board's clock chip, 0-23 (PNM sets the clock at logon; the emulator starts it from the computer's clock) |
| `MINUTE` | the minute on the clock chip, 0-59. If the turn of the hour matters, read `HOUR`, then `MINUTE`, then `HOUR` again, and read both again if the hour changed |

### The modem (data calls, remote programming)

| | |
|---|---|
| `MODEMON` | answer a ringing line with the modem, as the stock firmware does for PNM Plus |
| `MODEMOFF` | hang up the data call and switch the modem off |
| `CARRIER` | true while the calling modem's carrier is heard |
| `MODEMIN` | the next byte the caller sent (0-255), or -1 when none is waiting (up to 128 wait in line) |
| `MODEMOUT n` | send byte `n` to the caller |
| `NVPEEK(addr)`, `NVPOKE addr, v` | read / write a byte of the board's battery-backed RAM (`addr` 0-65535, physical 30000 on), which keeps its contents when the power is off |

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
| `examples/coinphone.bas` | the example above |
| `examples/dial1234.bas` | an example firmware update: dial `*1234` and the phone says 6, 9, 4, 2, 0. `examples/dial1234.v94` is the update file, made with `--v94` |
| `examples/codelock.bas` | a code lock with its own spoken prompts (`PROMPT`, from the WAV files in `examples/codelock-voice/`, made with Windows' built-in voice): "Please insert a quarter", "Enter your code", "Now insert a dime"; key 5465 between the coins and the phone says 3, 4, 3, 2 (with a pause between the numbers), "Code accepted" and gives the coins back. The coin relay is charged when the first coin goes in (`CHARGE`), not at the lift. A wrong code or coin, a coin or key out of turn, or 30 seconds with nothing gets "Invalid entry. Please hang up and try again." and the coins back; hanging up part way gives them back too. `examples/codelock.v94` is its update file |
| `examples/polski.bas` | a coin phone at 50 cents a call that speaks Polish, from its own prompts in `examples/polski-voice/`: dial the number, then "Proszę wrzucić pięćdziesiąt centów" (asked again every 10 seconds, "Proszę wrzucić resztę należności" once part is in); paid, it says "Dziękuję, Pete" and dials. 911 and toll-free numbers are free; 30 seconds without paying, or a number that stops short, gets "Proszę odłożyć słuchawkę i spróbować ponownie" and the coins back. The coins are kept once the call is answered or 10 seconds after dialing. The recordings were made by `examples/polski-voice/make-voices.ps1` with an English voice given the Polish pronunciation (no Polish voice was installed); add Polski under Windows Settings → Time & language → Speech → Add voices, run the script again and compile again for a native voice. `examples/polski.v94` is its update file |
| `examples/elcotel.bas` | the stock Elcotel firmware's call handling (PCM 05.04.04), its technician codes and its remote programming by PNM Plus, rewritten in BASIC: see [docs/elcotel.md](docs/elcotel.md) |

## Reliability on a real phone

The Elcotel emulator now runs code as strictly as the board does (the Z180's
own instruction times and wait states, TRAP on instructions the Z180 lacks,
random memory at power-up), and ELCOMPILER was checked against it and
against the z180emu Z180 core's instruction tables:

- **Only instructions the Z180 has.** The assembler refuses anything a Z180
  would stop on with a TRAP, which a Z80 would run: the IXH/IXL/IYH/IYL
  registers, SLL, the `DD CB d op` forms that also copy into a register and
  the duplicate ED codes (the documented Z180 set, checked against z180emu's
  tables less the undocumented forms it also runs). Every example runs
  through calls, keys and coins in the emulator without a TRAP.
- **Encodings checked against SDCC.** `tests/tz80.asm` is SDCC's own test of
  its Z80 / HD64180 assembler, which lists every instruction with its bytes.
  A unit test assembles each of its Z80 and Z180 lines here: the 566 forms
  this assembler takes all give exactly SDCC's bytes (the rest are forms the
  compiler never uses, such as IX/IY and the block instructions).
- **Multiplying with the Z180's MLT.** `*` takes three 8 x 8 `MLT`s instead of a
  16-step loop: the same results, more than twice as fast.
- **Tighter code from the compiler.** An `IF`, `WHILE` or `LOOP UNTIL` test
  jumps on the comparison's flags instead of making -1 / 0 first, and `AND` /
  `OR` of comparisons stop as soon as the answer is known (when the part they
  skip reads no key, coin or modem byte). Constants are worked out while
  compiling, `+ 1` becomes `INC`, `* 4` becomes doubling, `AND 255` touches
  one byte, a fixed array element (`V(3)`) is a plain address, and a last
  pass removes jumps to the next line and loads of a value already held.
  The firmware rewrite went from 28,233 to 24,974 bytes and a loop of tests
  runs about 30% faster; a test program printing hundreds of comparisons,
  sums and bit operations over the edge values gives the same output as
  before. A number outside -32768..65535 is now refused everywhere (one
  inside a comparison used to slip through).
- **Fixed values, leaner loops and tests.** A number variable set once, to a
  constant, at the top of the program (before any label, jump, `IF` or loop)
  and not read before that is used as the number itself, so `NVOPT + &H240`
  is worked out while compiling and the variable needs no RAM. A `FOR` with a
  fixed limit or step keeps them in the code (no stored step, no `RT_FORCHK`).
  `X > 5` is tested as `X >= 6` (no swap), `X = 2` counts down to 0, `IF M AND
  8` tests one bit, `IF NOT X` is one test of FFFFh, a text compared with a
  constant or variable skips the stack and jumps on `RT_SEQ`'s flag, a fixed
  array element is stored like a variable, and `AND` / `OR` / `XOR` / `NOT`
  of two values and setting where text is built are shared routines. The
  firmware rewrite's update went from 3,986 to 7,328 bytes free (its ROM
  program from 25,232 to 21,865 bytes); a test program of loops up and down,
  a loop that runs no times, a variable step, text compares, bit tests and
  edge comparisons prints the right answers in the emulator, and the call,
  hang-up and ring hand-over tests behave as before.
- **The firmware rewrite's timing, measured against the original.** Run side
  by side in the emulator, the rewrite now takes a number as complete when
  the original does (5 s after the last key with a rate file, 6 s on a new
  board, 4 or 5 s for `0` alone, and 1 and a toll-free number or 950 and four
  digits at once), says "please deposit" at the original's times (9.7 s, then
  every 10 s, and 2.9 s after a coin short of the price counted from when it
  came in), and gives up 30 s after the first ask or 15 s after the last
  coin, breaking off the prompt mid-word as the original does. Its prompts
  now start within about a tenth of a second of the original's. For this,
  `SAY` takes a most time to play and `COINTICKS` gives when the last coin
  came in. Still different: the free-call dialing delay after "thank you",
  the tone length when dialing (0.18 s against 0.19 s), and a few refusals'
  exact pauses.
- **Full speed from the first instructions.** Wait states (DCNTL 7Ch) and
  DRAM refresh off (RCR 00) come right after DI, as on the stock board. A
  board left at its reset values (3 memory waits, refresh on) runs at well
  under half speed; builds from before 22 November do, so rebuild them.
- **Nothing counts on memory being clear.** The runtime clears its RAM at
  every start, and the firmware rewrite checks a mark and checksums on
  everything it keeps in battery RAM, so a board starting with random
  memory sets itself up as a new one.
- **Update files hand over cleanly.** The loader stops DMA, the serial
  ports' interrupts and the timers before it restarts the phone (jumping to
  0000 isn't a reset), and a whole download finishes in the emulator.
- **Timing comes from the 10 ms timer and the clock chip**, never from
  counting instructions, so the Z180's slower instructions and the wait
  states don't change it.
- **The board's outputs are set as the stock firmware sets them.** Ports 60,
  61, A0, A1, A2 and A8 get its values at start-up, when the handset is lifted
  or put down, at the first key and around each prompt, and the modem (still
  sending after a download) is reset. Builds from before 11 December left these
  ports at 0. The emulator doesn't mind, but a real phone may then look frozen:
  rebuild and send those programs again.
- **A lifted handset is connected to the line.** The runtime reads port B0 50 ms
  after a lift is recognised, and port A8 when it's hung up, as the stock
  firmware does: B0 puts the phone on the line, which is where dial tone comes
  from, and A8 takes it off. The stock firmware's pulse dialing makes and
  breaks the line with the same two reads. Programs need nothing for this, but
  ones built before it never took the line, so there was no dial tone:
  rebuild them. The emulator ignores both reads, so only a real phone shows
  the difference.
- **Coins are kept and returned the stock firmware's way.** The coin relay
  works from a charge it takes from the line. A program that uses `COLLECT` or
  `REFUND` charges it when the handset is lifted, then lets go of the line for a
  second and takes it again, so dial tone comes about 1.2 seconds after the
  lift, as on the original. After a hang-up the relay is charged first and the
  line is let go once the coins have dropped. Builds from before this only
  pulsed the relay, with no charge behind it: rebuild them.
- **`SLEEP` switches the board off while the handset is down**, with the stock
  firmware's own sequence (2D33-2DC3: the outputs at rest, the clock chip on
  its hourly pulse, the on-chip I/O stopped, port B8), and stays off until the
  handset is lifted, a call rings or the hourly pulse comes. Then the phone
  starts through the EPROM again, so holding the program button works. The
  last steps run from RAM and put the board latch back to 02, the value the
  stock firmware has when it switches off; an update file otherwise runs with
  60h.
  On a real phone the board kept coming back up after a hang-up, several times
  a second with a click each time, until a call handed the phone to the stock
  firmware. The one remaining difference from the stock firmware was that
  latch, so it's the likely cause. One build kept the board on instead, but
  that drew too much current at rest and the program button no longer worked.
  If the power still hasn't gone off half a second after port B8 is read, the
  phone no longer resets over and over. It waits with the outputs at rest,
  reading port A0, until the handset has been lifted for 70 ms or the line
  rings for 0.2 seconds. Then it starts through the EPROM. Rebuild update files
  made before this. `dial1234`, `codelock` and `polski` use `SLEEP`. A program
  without it runs at full power on hook, which a line-powered phone may not
  be able to feed.

- **The handset's switch has to settle before it's believed.** It must read the
  same for 70 ms (the stock firmware checks it again after 62 ms), and it isn't
  looked at for 0.3 seconds after the phone takes the line or lets go of it.
  Earlier builds believed it at once. With a simulated board whose switch signal
  flickers for 0.1 seconds when the line is let go, they took the line and
  dropped it nine times a second after the first hang-up, with a click each
  time; now nothing happens. `ONHOOK`, `OFFHOOK`, `SLEEP`, `GETKEY` and `SAY` all
  use the settled reading.
- **A phone that is woken for nothing stays quiet.** Every start switches the
  board's outputs on and off, which can be heard in the handset. After two
  starts in a row with nobody lifting the handset, the next ones only look at
  the hook and the ring with the outputs left off, and go back to sleep; a
  lift, a ring or the hourly wake-up starts the program as usual. A ring has to
  last 0.2 seconds before an update file hands the phone to the stock firmware:
  a flicker on the line used to be enough, and the phone then answered a call
  that wasn't there. The runtime also reads port A0 at every clock tick, as the
  stock firmware does (most likely the board's watchdog).
- **The board keeps count of what it did.** E062-E068 hold seven counts (starts,
  lifts, the line taken, switch-offs tried, switch-offs that didn't take, starts
  that went straight back off, rings handed to the stock firmware), each up to
  255. The RAM clear at the start leaves E060-E06F alone, so they last while the
  board is off; `PEEK` reads them, so a program can speak them. On a real
  phone that clicks after a code was dialled, they show whether the board is
  starting over and over or taking the line over and over.
- **A voice prompt leaves the board as it found it.** A prompt switches on two
  lines of port 60 and timer 1, whose output pin is also an address line
  (A18). Earlier builds left one port 60 line on and the pin as the timer's
  output after every prompt while the handset was up; the stock firmware does
  the first too, so this is an experiment against clicking heard after a code
  was entered. Now port 60 and the timer go back exactly as they were before
  the prompt.
- **The ring input's resting level is learned, not assumed.** Earlier builds
  took a high ring input (port 60 bit 3) for a ring. The stock firmware only
  counts that input's changes, so on a board where it rests high, every start
  looked like a call. An update file then handed the phone to the stock
  firmware, which switched its relays every few seconds and the handset
  clicked. Now `SLEEP` takes a level as the resting one once it has held for
  4 seconds (longer than a ring burst), and remembers it from one start to the
  next. Until then, only a change after 0.2 seconds at one level counts as a
  ring. `RINGING` and the ring memory use the learned level too. On a simulated
  board whose input rests high, the old `dial1234.v94` switched relays or the
  line 124 times in the minute after hanging up. Now it lets go of the line
  once and nothing more, the same as on a normal board, and calls are still
  handed over and answered.
- **A ring is a change, not a level.** On a real phone the ring input moved
  and stayed there after a code was dialled. a test program reading these counts then counted
  5 starts, no switch-offs and 5 rings handed over: each `SLEEP` took the moved
  level for a ring and handed the phone to the stock firmware, which started
  the program again, with a click each time. Now the input only counts as
  ringing once it has been seen at rest in that `SLEEP` and then moves away for
  0.2 seconds. A level that is already away when `SLEEP` starts, and stays,
  becomes the new resting level after 4 seconds, and the board switches off.
  A ring that wakes the board is already in its burst: the first `SLEEP` after
  a start from sleep with the handset down counts that burst at once, so the
  stock firmware gets the call 0.2 seconds after the program is up, in the
  first ring (simulated: answered at 2.9 seconds, the stock firmware alone at
  2.6). A level that moved after a code always comes after a use of the
  phone, and lifting the handset turns this off. Otherwise `SLEEP` waits up to
  6 seconds at rest for the next burst and hands the phone over 0.2 seconds
  into it.
- **Two wakes close together are a ring.** On a real phone the program never
  saw the ring input move: the test program counted 30 starts over two
  calls, 26 of them straight back off, and no ring handed over. Each burst
  of ringing woke the board, though. So the board now keeps the time of each
  start with the handset down that the hourly clock didn't cause (seconds into
  the hour, from the clock chip). A second one less than 10 seconds after the
  last is taken as ringing, and the phone goes straight to the stock firmware,
  which sees the ring itself and answers. Simulated with the ring input hidden
  from the program: answered 8.6 seconds into the ringing.
- **Every ring of a call goes to the stock firmware.** The next try counted
  17 rings handed over and no answer, alternating with starts that went
  straight back off. The stock firmware can be set to answer after a number
  of rings (C240 bit 0, the count at CA1D), and it only counts a ring 4 to 7
  seconds after the last one it counted (C54A, 3ACB). Between rings it
  switches off, and the next ring starts this program, which handed over only
  every other ring, 12 seconds apart, so the count started again each time.
  Now a ring that is handed over is kept as the last wake, so the next one 6
  seconds later goes too. The check runs at every start, also after a hand-over
  `SLEEP` made itself. Simulated with that setting on: the old build handed
  over 5 times in a minute and never answered, as on the real phone. The new
  one answers on the 3rd ring (14.6 seconds), or 20.6 seconds with the ring
  input hidden from the program (it needs one ring more then), and on the 6th
  in 38.6 seconds.
  On the real phone a 30-second call then counted 25 starts, 22 rings handed
  over and no answer: every ring goes to the stock firmware now, several
  times, and it still doesn't answer. To see why, the test program also read
  out how many hand-overs found the stock firmware's resume
  mark (3E000 = C3, so it carries its ring count on), the most rings it had
  counted (3F038), the board's inputs at the starts (ORed and ANDed, to see
  whether the ring input is ever on at a start), and its answer settings
  (C240, the rings at CA1D, the window at CA1F/CA20).
  The phone read 0, 0, 9, 8, 20, 1, 0, 0. Its settings answer at once
  (C240 bit 0 off). None of the hand-overs found the resume mark, so the stock
  firmware never once switched itself off cleanly after one. The ring input
  (port 60 bit 3) was on at every start, the lift included. In the simulator
  the stock firmware does switch off cleanly between rings, and answers at the
  next even with that input stuck on: its own switch-off clears its copy of the
  input, so each start looks like a ring. So on the phone something ends its
  run first. `*1` now says what it left after the last hand-over (read at the
  next start, before anything else): its latch copy E019 (40h: its start-up
  ran the program again, 60h: it restarted it at 3169, 02: neither), its
  resume mark E000, its last 64 Hz look at the inputs F217 (0: it never
  ticked), F196 (0Ah: it took a ring) and F0A3. The counts now take
  E060-E07F, and the RAM is cleared from E080.

- **A dialled call connects the mouthpiece.** On a real phone the caller
  heard the far end but couldn't be heard. The stock firmware's dialing
  script switches the speech path on once the number is sent: port A0 bit 3
  puts the line on the earpiece (its code 28h, 2C4C) and bits 0-1 put the
  mouthpiece on the line (code 0Fh, 2C60), so A0 is 0Bh for the whole call,
  and its prompts leave port 60 bit 2 on (A5h). The runtime left A0 at 01h
  after `DIAL`, the keypad's setting. Now `DIAL` with the handset up ends with
  A0 = 0Bh and port 60 = A5h. A key pressed in the call and a `SAY` in it keep
  them, and hanging up puts both back at rest. Rebuild programs that `DIAL`
  (such as `dial1234`, `polski` and `elcotel`). Seen in the emulator: A0 01h -> 0Bh and
  port 60 A1h -> A5h as the last digit goes, both back to rest at the hang-up.
  On the real phone the far end now hears the caller.
- **Hanging up ends the call, also when coins are moved.** On the real phone a
  call hung up with coins to give back went on until the far end hung up.
  To move coins with the handset down, the relay is charged from the line, so
  the phone lets go of the line, takes it again, works the relay and lets go.
  The stock firmware takes it again 0.5 s after the hang-up (traced in the
  emulator: A8 read at 104.35 s, B0 at 104.85 s), and the runtime did the same.
  Many lines take a break that short for a hook flash and hold the call
  instead of ending it. Now the phone stays off the line for 2 seconds first,
  long enough for any line to end the call; the coins drop about 2.5 seconds
  after the hang-up. Coins kept in the call (`COLLECT` with the handset up)
  never let go of the line, so they don't need it.

Still to know before a phone runs it for good: an earlier `dial1234.v94` with
these outputs and `SLEEP` ran on a real phone, but the rest (the hand-over of
calls, the coin relay, the latch at switch-off and the wait when the power stays on included) was only checked in the
emulator. The runtime never writes the EEPROM, so the chip's
page rules don't apply. The firmware rewrite (`elcotel.bas`) uses `SLEEP`
too (see below). Try a ROM on a spare EPROM before sending an update file.

- **The firmware rewrite sleeps, and can be replaced by calling it.**
  `elcotel.bas` used to stay at full power while hung up and answer every
  call with its own modem, which can't take a new program: once sent as an
  update, only the program button (and factory options) brought the stock
  firmware back. Now it sleeps while the handset is down, as the original does
  between calls. Every lift, ring or hourly wake-up starts it again from the
  top, so it remembers in battery RAM (`NVSTATE`, 60F4-60F6) whether a start is
  a wake-up. Only a real power-up gives back the escrow and checks the
  memory, and the inactivity alarm's hour count and the handset alarm's count
  carry over. It tells an update from a ROM by the Z180's CBR register (2Ah in
  an update, 12h in a ROM). As an update, a ring goes to the stock firmware
  like in the other examples, so PNM Plus can send rate files, options (the
  two share them) and another program. Rate files sent that way stay with
  the stock firmware: the rewrite prices calls by its own settings until one
  is sent to it in a ROM. As a ROM it answers PNM itself, as before. The
  update has about 4 KB of its 32 KB to spare. Seen in the emulator: as a
  ROM, it goes to sleep 8 seconds after power-up and a lift wakes it. A paid
  call has the mouthpiece connected, and the coins are kept 2 seconds after
  the hang-up, then it sleeps again. As an update, a call ringing in went to
  the stock firmware, which answered on the 5th ring, the factory setting.
- **A hang-up's coins wait 2 seconds from letting go of the line**, not 2
  seconds after the program's own pause, so the rewrite's stock-timed pauses
  (0.75 and 0.95 s) don't add to it.
## Starting with the stock firmware's start-up

With your own dump of the stock Elcotel EPROM (PCM 05.04.04), a compiled ROM
can begin with the stock firmware's own start-up code instead of
ELCOMPILER's copy of its steps:

```
bin\elcompiler.exe examples\coinphone.bas --stock Elcotel_PGM_5.4.4_1999_27C512.BIN
```

or, in the window, **Build > Start ROMs with the stock firmware's
start-up...** and pick the dump once (the window remembers it; **Start ROMs
with ELCOMPILER's own start-up** goes back). When the ROM is compiled, three
pieces are copied from the dump to their own addresses: the reset entry at
0000 (NOP, DI, JP 2F3A), the first instructions at 2F3A-2F64 (wait states,
interrupt mode, the stock memory map, the stack at FC52, the board latch)
and the hardware set-up routine at 3369-33A1 (refresh, the serial ports, the
interrupt controller, the MSM6242 clock chip). At power-up the Z180 runs
them as the stock firmware does. Where the stock firmware would go on to
check the program button and its update area, a jump hands over to the
runtime, which calls the stock 3369, sets its own memory map, clears its RAM,
starts the 10 ms tick and runs the program. The dump must be PCM 05.04.04
(the pieces are checked); no stock code is kept in ELCOMPILER itself, only
in the ROMs you build. An update file (.V94) needs none of this: on the
phone the stock EPROM itself starts first and then hands over to it.

## Firmware update files (.V94)

A phone running the stock Elcotel EPROM (PCM 05.04.04) can also take a BASIC
program as a firmware update, sent over the phone line like a rate file,
with no chip to burn:

```
bin\elcompiler.exe examples\dial1234.bas --v94     -> dial1234.v94, dial1234.upgrade.bin
```

or **Make update (.V94)** in the window. Send the `.v94` with PNM Plus
("Download Program") or the Payphone Network Manager (Download Program, or
`payphone-manager --call ... program:dial1234.v94`). It's laid out the way both
of them and the stock firmware read a PNM program file:

- **The header**, 168 bytes: byte 2 = 2 (a program), byte 5 = 80h, `LP` (the
  Series 5) in bytes 8-9 and the version digits `050200` in 10-15, the same
  version the image carries.
- **The version**, 05.02.00 unless `--version` picks another from 05.01.07 to
  05.02.02; anything else is refused. That's the window the Payphone Network
  Manager (and PNM Plus) treat as one (for a phone in it they write the
  phone's own version into the header), inside what the stock EPROM runs: its
  own major version 05, and before 05.02.03, from which it wants Elcotel's
  page checks.
- **The body**, packed with zero runs: 4 KB the phone keeps in battery RAM at
  38000 (the image's first 256 bytes, then a loader at 100h that the firmware
  calls after each block and that installs the image at the end), then the
  rest of the image for the phone's 32 KB low RAM.
- **The image**: the runtime and the program laid out like the EPROM's lower
  half (0000-7FFF), marked `PCM 05.02.00` at 98 and `ELCOTEL,` at B6, with the
  EPROM's trampoline at 7FEA and the word sum at 7FFE. At every start the
  EPROM checks it and runs it in place of its own lower half (its upper half
  stays). The variables move to battery RAM 38000-39CFF (`NVPEEK` addresses
  8000-9CFF; 6 KB of it for a program's own variables), since the image fills
  the low RAM. The stock firmware's call records start right after, at 39D00,
  and stay as they are. A program has about 30 KB,
  less the runtime: the BASIC rewrite of the stock firmware fits with 3 KB
  to spare. Holding the program button while the phone starts goes back to
  the stock firmware; a damaged image raises alarm 14 and isn't run.

### Calling in to change the program

The stock firmware is still in the EPROM under your program, and it's what
answers PNM. A program that uses `SLEEP` while the handset is down (as
`dial1234`, `codelock` and `polski` do) lets it: when the line rings, the runtime puts
the EPROM's lower half back and starts the stock firmware, which answers and
takes options, rates or the next program as usual. Once it has been idle for
a while (under a minute in the emulator) it switches the board off, and the
next time the handset is lifted the phone runs your program again, or the new
one if you sent it. So:

- To change the program, send the new `.v94` the same way as the first.
- For up to a minute or so after a call the phone behaves as the stock phone.
- A program without `SLEEP` can't be called (**Make update** and `--v94` say
  so), and neither can one that has crashed. Then the way back is to hold the
  program button while the phone starts, which also resets the phone's
  settings to the factory ones.
- Update files from an earlier ELCOMPILER don't do this, and their variables
  overwrote the stock firmware's call records: make them again.

In the emulator, `dial1234` was sent to a phone, then another program over it,
then a third over that. Each time the phone answered, installed the new
program and ran it, and the stock firmware's call records were unchanged.

`dial1234.upgrade.bin` is the 32 KB image itself. The Elcotel emulator runs it
the way the phone would after a download: with `ELCOTEL_ROM` set to the stock
5.4.4 dump, `IMAGE=dial1234.upgrade.bin` and `VERSION=keep`, `elcotel-emu
--programtest` has the stock EPROM check the image and run the program, which
then handles a call.

The download works in the emulator: its `--programtest` with `PNM=1` and
`V94=dial1234.v94` (or the FW ROM tab's **Send a .V94 update...**) sends the
file over the emulated modem as PNM Plus does, block by block. The stock
firmware takes it, runs the loader, restarts and runs the program; the BASIC
rewrite of the stock firmware (31 blocks, about nine and a half minutes at
modem speed) and `examples/dial1234.v94` both finish and then handle a
call. Elcotel's own loader isn't available, so the file brings the one the
emulator worked out: after each block it goes on at the firmware's receiver
(A94D) with its stack as it was, so a full 1 KB staging buffer is copied out
before the next block, and the 4 KB first part ends with FFh, since a part
that ends inside a run of zeros makes the receiver store one zero twice.
Nothing has been tried on a real phone yet.


## What the ROM contains
| Address | |
|---|---|
| 0000 | start: does what the stock firmware does first (its 0000, 2F3A, 3156 and 3369), in its order: DI, wait states (DCNTL 7Ch), IM 1, the memory map, the stack, the board latch (02; 60h in an update, as stock for a downloaded program), DRAM refresh off, the serial ports' interrupts off, the interrupt controller (vectors at 0020h, INT1 on), the MSM6242 clock chip (a 64 Hz interrupt, 24-hour time) and the second serial port (9600 bit/s). Then it clears RAM, starts the 10 ms timer and runs the program |
| 0020 | Z180 interrupt vectors, where the stock firmware has them (INT1 the clock chip's 64 Hz tick; the 10 ms tick scans the keypad and coin switches; the modem's serial port) |
| 0098 | `ELCOMPILER` (where the Elcotel firmware keeps its version) and, at 00A4, the program's name |
| 0100 | the runtime: keypad, coins, coin relay, dialing, modem, arithmetic, text, `PRINT` |
| 63A3 | `SAY` (the same address as the stock firmware's prompt routine, so the emulator shows which prompt is playing) |
| 6500-DFFF | your program and its text (up to 31 KB) |

The memory map is the one place it differs from the stock start-up: the stock firmware puts battery RAM at B000-DFFF and E000-FFFF, but here the program's code runs up to DFFF and the stock firmware's own values (the alarms, the options) stay in battery RAM where it keeps them. So RAM is 8 KB of the board's low RAM at E000-FFFF: the runtime's own values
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

`tests/tz80.asm` is from SDCC (Small Device C Compiler): its ASxxxx assembler's
Z80 / HD64180 test, by Alan R. Baldwin, under the GNU GPL v3. It's kept
unchanged as test data and isn't part of the built programs (see
`tests/README.md`).

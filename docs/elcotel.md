# The stock firmware in BASIC

`examples/elcotel.bas` does what the phone's own firmware (PCM 05.04.04,
`Elcotel_PGM_5.4.4_1999_27C512.BIN`) does with a call, with the phone's own
voice prompts, and answers remote programming from PNM Plus the way the
original does. Play it with the phone's usual voice ROM.

## How it was worked out

The original firmware was run in the Elcotel Series 5 emulator with
scripted calls (lift, dial, drop coins, answer, hang up, PNM sessions), and
every prompt, dialed digit, coin relay pulse and modem reply was recorded,
both on a new board and with a PNM rate file (the 517-299 file) loaded.
The number classifier was read from the firmware's code (4166-47A3 hex) and
its digit tables (430A-434E). The BASIC version was then run through the
same calls and compared prompt by prompt and byte by byte.

## What it does, as the original does

- **Collecting the number:** dial tone comes from the line; the number is
  complete 5 seconds after the last key with a rate file, 6 on a new board
  (`0` alone a second sooner). 1 and a toll-free number, and 950 and four
  digits, are complete straight away (about a second later on a new board,
  which then refuses them). `#` is not "end of dialing": it makes the number
  invalid.
- **Free calls:** 911, and toll-free numbers (800, 822, 833, 844, 855, 866,
  877, 888) once rates are loaded: "thank you", then dialed. `0` alone dials
  the operator as 0 then `#`.
- **Refused calls:** international (011), 0+ and 00, 10XXX carrier access,
  411, 1-411, 0-411, 555-1212, 976, 950, 900, other states, Canada and the
  Caribbean (the out-of-state block is on unless PNM clears it), and the area
  codes the rate file doesn't allow: "this call is not allowed, please hang
  up and try again".
- **Paid calls:** "please deposit 50 cents for 3 minutes", again 9.7, 19.7
  and 29.7 seconds later, giving up 30 seconds after the first time (in the
  middle of a word if need be) and returning the coins. Coins dropped before
  dialing count. A coin short of the price gets the rest asked 2.9 seconds
  after it came in (then every 10 seconds), and the phone gives up 15 seconds
  after the last coin. Paid: "thank you", then dialed (with a rate file,
  7-digit numbers get the area code in front and 1+ numbers lose the 1).
- **Paid time:** counted from the end of dialing. 28 and 6 seconds before it
  runs out it asks for the next period; paying gives "thank you" and more
  time; not paying cuts the call 2 seconds after the end. The coins stay in
  escrow until then (or until hang-up) and are collected together. Coins
  beyond the price buy no extra time, and coins count towards the next
  period only once it has been asked for.
- **The far end hanging up:** when the line loses its loop current for 2
  seconds in a call, the call ends: the coins are collected (or returned,
  with answer supervision on and no answer), the call is recorded, and the
  phone waits for the handset to go down.
- **Dial-around:** a carrier code (`10XXX` or `101XXXX`) before a 0+ or 1+
  number is call type 9 or 16: refused, with an extra pause, unless the
  options give it a route and there are rates; then it's free ("thank you")
  and dialed at once.
- **950-XXXX carrier access** (also 1-950 and with an area code): free, call
  type 13, when there are rates; refused on a new phone.
- **Speed dial:** `*` and a code 20-69 dials the number PNM put in the
  speed-dial table (BA0E, 17 bytes each: digit count, 11 digits with 11 for *
  and 12 for #, the initial rate in nickels or F4 for the rate file's, its
  minutes, the additional rate and minutes, the call type), when the options
  route call type 17 (C261). The number is then priced and dialed as if it had
  been keyed, a paid one with one more pause before "please deposit".
- **Cash vault code:** `#` and the 3 digits in option CA0A raise alarm 3 and
  answer "thank you"; with no key in the next 4.1 seconds, "please hang up
  and try again".
- **Prices:** once PNM Plus has downloaded a rate file, from that file, read
  the way the original reads it: the band of each area code, the exchange
  tables of the area codes priced exchange by exchange, and each band's
  price and minutes. Until then the settings at the top of the program
  decide: `RATEFILE = 1` (the default) prices as the 517-299 rate file does;
  `RATEFILE = 0` as a new board, which charges 25 cents for 5 minutes and
  then 25 cents a minute for local 7-digit calls and allows nothing else that
  costs money. Other settings lift the out-of-state block and turn on refunds
  for unanswered calls.

## Remote programming (PNM Plus)

With the handset down, the modem answers on the second ring, as the
original does, and PNM Plus (or Elcotel Manager, or the emulator's Rate file
tab) can:

| PNM sends (hex) | The phone answers |
|---|---|
| `02` station id `03` | `07` (logon) |
| `02 90 03`, then the password frame | `06`, then `06` (or `15` for a wrong password) |
| `02 A3 03`, then a frame | `06`, then `06` (`15`: send it again). The first frame is a file's 52-byte header, the next ones its packed body. The header says what it is: `06` first, a rate file; type 3 (byte 2) with `20` (byte 1), an options file, a 4 KB image of options C000-CFFF; with `30`, the dialing patterns; with `35`, the speed dials (to BA0E). Any other kind: `1B` |
| `02 22 03` (read options) | `06` + 512 bytes: options C040-C23F, each byte coded as the password is |
| `02 A2 03`, then a frame | `06`, then `06`: 512 coded bytes become options C040-C23F |
| `02 29 03` (store) | `06 0B` (`0C` with no whole rate file) |
| `02 08 03` (reload) | `06`, alarm 5 raised (`19` with nothing stored) |
| `02 13 03` (versions) | `06` + 16 bytes as the original sends them: program 05.04.04, serial number, letter (`B` for this rewrite, a space on the original), ROM chip 05.04.04 and its letter, model |
| `02 20 03` (status) | `06` + 48 bytes: cash box, last collection, the 32 alarms, clock, totalizer |
| `02 A0 03` (status, alarms reported) | as `20`, after taking the alarms as reported (see Alarms) and zeroing the last collection |
| `02 09 03` (clock) | `06` + 6 bytes: minute, hour, weekday, day, month, year (BCD) |
| `02 21 03` (call counters) | `06` + 304 bytes: 150 counts by call type, then the money taken |
| `02 0D 03` / `02 0E 03` (call records) | a 64-byte header, then the records, 64 bytes each; `0F` when there are none (a new board keeps none) |
| `02 2B 03`, then a frame | `06`, then `06`: the cash box set to its 2 bytes (5-cent units) |
| `02 91 03`, then a frame | `06`, then `06`: the totalizer set to its 4 bytes |
| `02 27 03` | `06`: the cash box, last collection and call counters cleared (not the totalizer); the alarms taken as reported, as with A0 |
| `02 28 03` | every alarm cleared, then the status as for `20` |
| `02 24 03` | `0F` (nothing to send) |
| `02 26 03` | `06` (the settings are in battery RAM already) |
| `02 89 03`, then a frame | `06`, then `06`: accepted as the original accepts it; what the original does with it isn't known, so it's ignored |
| `02 01 03` | `06`, and hangs up |
| anything else | `18` (unknown command) |

A frame is its length (2 bytes, low first), the data, and the sum of the
data. The station id, password and payphone number are kept in battery RAM
where the stock firmware keeps them (logical C0D5, C0DB, C0E6); a new phone
gets 9999 and 99999999, as PNM expects. The rates, cash box, counters and
call records are kept in battery RAM the stock firmware doesn't use. The
board's clock (the MSM6242) is set from the time PNM sends at logon when bit 0
of the flags byte after the phone number is set (PNM always sets it), as on the
original.

Call types, as the original counts them (only calls it dials): 1
emergency, 4 local, the rate file's band n as type n + 3 (5, 6, ...), 10 toll
free, 36 operator.

### Options

The options are kept where the original keeps them, battery RAM 1000-1FFF
(logical C000-CFFF), with the original's checksum at CFFE (the byte sum of
C000-CFFD, low byte first; 0 counts as 1). At power-up options that fail it
are replaced by the original's factory options (its table at 9883: C240 =
11h, bypass code, station id and password all 9s with their checksum bytes
at C0DA and C0E4, CA1D, CA35, CA95, CA96, C0F1, and the routing table), and
alarm 17 is raised. Holding the program button while lifting the handset
does the same, as on the original. An options file or an A2 block is used at once, as the
original uses it:

| Where | What |
|---|---|
| C000 | the signature `RATES FOR PCM 5 (C) COPYRIGHT BY`: PNM has programmed the options. Without it the switches and routing below are ignored and the settings at the top of the program decide |
| C0CC | the telemetry bypass code: length, digits |
| C240 bit 4 | remote voice telemetry (on in the factory options) |
| C240 bit 6 | technician mode only with the upper housing open (and the right code); clear, an open housing lets any 8 digits in |
| C0D5 / C0DB / C0E6 | station id, password (characters or digits), payphone number |
| C242 bit 2 | refuse coin calls out of the phone's state (a reload takes C242 from CAB8) |
| C243 bit 1 | answer supervision: give the coins back for calls nobody answered |
| C250 + call type | the call's route: `00` refused (an extra pause, then "this call is not allowed"); bit 0 "thank you" then dialed as on a new phone; `10` alone dialed at once with no prompt (the operator as 0 without #) |
| CACA | the cash box limit (5-cent units) for alarm 6 |
| CACC | the inactivity alarm's hours (0 off) |
| CA0A | the cash vault code: 3 digits (1-9, 10 for 0) |
| C259, C260, C261 | the routes of dial-around 0+ and 1+ (call types 9 and 16: a route number in the low half is needed) and speed dial (17) |

### Alarms

32 alarm bytes at battery RAM F356 + n, where the original keeps them (so the
emulator's live alarm list shows them), as in the status reply (bytes 4-35):
bit 0 the alarm is raised, bit 1 PNM has been told (A0). The names are
Elcotel's, from the LP firmware manual. The original raises about 30 (the
calls to 3656 list them all); this version raises the ones it can tell:

| Alarm | Name | When |
|---|---|---|
| 2 | handset | sound on the line-energy detector (port 61 bit 6) through all 13 samples at two hang-ups in a row (a handset off its cradle); a quiet hang-up clears it |
| 3 | cash vault / bypass code | `#` and the 3-digit cash vault code (option CA0A) keyed |
| 4 | program running from ROM | every start, and the program button's reset |
| 5 | rate RAM reload | the settings were reloaded (command 08) |
| 6 | cash box trigger | the cash box reached the options' limit (CACA) |
| 7 | cash box full | the cash box reached 3400 units, $170 |
| 8 | inactivity | no completed call for the hours in option CACC: each completed call starts the count again (at F32C) and clears the alarm, each new hour on the clock counts it down, and at 0 it starts again and raises the alarm |
| 10 | bad rates | no rate file |
| 11 | call counts cleared | the cash box and counters were set up afresh |
| 17 | bad registers and options | the options failed their checksum: factory options in use |
| 28 | low battery | the battery check (the stock firmware's CD72), once a second while idle: when port 40 bit 4 lets it run (active low when bit 6 is set), bit 7 low raises it, and ten good readings clear it. The original raises it in the same state, checked with code 967 |

On A0 each raised alarm 1-30 is kept and marked told (`03`) or forgotten, as
the original's table at 6ACA says: kept 2, 4, 6-10, 14-17, 20, 21, 27, 28;
forgotten the others. The technician's code 967 lists the raised alarms
("50", a pause, the number, a pause; "0, 50" when there are none) and 972
clears them all.

## Technician codes (telemetry)

Off hook, `#` and the bypass code (8 digits, `99999999` on a new phone, kept
in battery RAM where the stock firmware keeps it, 5 seconds after the last
key) answer four pauses and "thank you". With no key in the next 4.1 seconds
the phone says "please hang up and try again" and goes back to taking a
number. Each 3-digit code (complete 5 seconds after its last key) is said back
(its first digit, then the other two as a number) with its value, said again
2.6 seconds after it ends until a key is pressed; a key stops whatever is being
said and starts the next code:

| Code | The phone says / does |
|---|---|
| 404 | the payphone number, digit by digit ("0" with none set) |
| 800 | the cash box: dollars ("dollars"), then cents ("cents") if any |
| 801 | the money taken, in 5-cent units, as two halves (hundreds, the rest) |
| 967 | prompt 54, all ten digits of the payphone number, then the alarms (see Alarms) |
| 986 | "1", not said back first |
| any other 3 digits | said back, then "0" |
| 962 | empties the cash box: "thank you" |
| 972 | clears the alarms: "thank you" |
| 965 / 966 | pulses the coin relay to return / collect the coins in escrow |
| 963 | back to dialing a number, as after picking up |
| not 3 digits | "please hang up and try again", again and again |

A wrong code of the bypass code's length isn't refused at once: the phone
waits 5 seconds more for keys, as for a number, then says "please hang up and
try again". With the upper housing open (port 61 bit 4 low) and option C240
bit 6 clear, any 8 digits after # let the technician in, with no "thank you"
first; with bit 6 set, technician mode needs the housing open and the right
code.

### Remote voice telemetry

A caller with an ordinary touch-tone phone can use the same codes. When the
modem answers a ring and no modem has answered back after 30 seconds, and
option C240 bit 4 is on (it is in the factory options), the phone takes its
modem off the line but holds the call (aux relays, port A2 = 3; the original's
flag EC65 bit 4), and listens for # and the bypass code from the line's tones.
Then it says "thank you" and the codes' reports down the line, each at most
three times; it hangs up 30 seconds after the last key, or once a report has
been said three times.

## Checked against the original

Prompt for prompt, digits dialed, coins collected or returned: unpaid local
and long-distance calls, refused and invalid numbers, 911, 1-800, paid local
and long-distance calls, overtime paid and cut off, hanging up mid-call and
part-paid. Remote programming: a full rate download (header, blocks, store,
reload, hang up) with calls priced as the original prices them afterwards; a
real software modem calling at 1200 and 300 bit/s; wrong passwords; the
versions, status, clock, counters (after the same calls) and call record
replies. Technician mode: the bypass code and every code above, including
codes that aren't 3 digits, prompt for prompt, with the original's timings.
Options: options files and A2 blocks changing the bypass code and the routing
of 911 and the operator (refused, "thank you" and dialed, dialed at once);
the 22 reply; the alarms in the status before and after A0, in code 967 before
and after 972, on a new board and after a reload; commands 2B, 91, 27, 28, 24,
26 and 89, byte for byte; the versions reply. With the emulator's own tests:
remote voice telemetry (the bypass code and register 404 keyed from a SIP
phone: the same prompts, repeats and hang-up as the original) and the
inactivity alarm (raised after the set idle hours, cleared by a call, exactly
as the original). Technician mode with the housing open, a wrong bypass code,
and the program button held while lifting the handset. With the emulator's
vault, handset and clock tests (including the clock left alone with the
flags bit clear); speed dial with the same prompts and digits as the
emulator's speed-dial test on the original; dial-around and 950 numbers on a
new phone and with rates, routed and not.

Rechecked after the runtime took on the stock start-up sequence (wait states,
interrupt mode, the clock chip's 64 Hz interrupt): everything above again,
with the same results. Rechecked again with the emulator counting the Z180's
own instruction times and wait states, and starting from random memory
(`RANDOMRAM`), as a real board does after its battery is removed: it sets
itself up the same way (the voice telemetry flag the emulator watches is
cleared at every start). As an update file (`elcompiler examples\elcotel.bas
--v94`, 3 KB of the 32 KB image to spare), a whole download over the
emulated modem finishes, and the stock 05.04.04 EPROM then checks it, runs
it in place of its own lower half and it handles a call (the emulator's
`--programtest` with `PNM=1`). Remote programming differs from the original in one way the
tests show: the stock firmware switches its modem serial port between two
speeds during a call, and this version keeps the slower, so the 512-byte
reply to command 22 takes about 9 seconds.

Since then the phone sleeps while the handset is down (`SLEEP`, the board off
as the original switches itself off), and starts again at a lift, a ring or
the hourly wake-up. Only a real power-up refunds the escrow and checks the
memory (`NVSTATE` at 60F4 tells the two apart), and the inactivity alarm's
hour and the handset alarm's count are kept there over sleeps. As an update
file it hands rings to the stock firmware (which answers PNM Plus and can
take another program), and as a ROM its own modem answers, as before. A
dialled call connects the mouthpiece (the runtime sets port A0 to 0Bh, as
the original's dialing script does). A hang-up whose coins have to move stays
off the line 2 seconds before taking it again to charge the coin relay (the
original takes 0.5 s, which some lines treat as a hook flash).

## What is inferred, not proven

- The prompts' wording. The recordings are too muffled for speech
  recognition, so each prompt is named by how the firmware uses it: 0-19 and
  22-29 are numbers, 31 "please deposit", 34 "cents", 32 "dollars", 36
  "for", 37 "one minute", 40 "minutes", 38 "thank you", 41 42 "please hang up
  and try again", 58 56 "this call is not allowed".
- A new board's overtime price, 25 cents a minute, comes from the prompt it
  plays ("for one minute"). How $1.00 exactly is spoken wasn't heard.
- The built-in 517-299 setting (before any download) prices Michigan
  exchanges other than the phone's own at 50 cents per 3 minutes; a
  downloaded file is read exactly instead.
- Call records: a call's length is the whole seconds from the end of dialing,
  less 5 for a paid call and 1 for a free one, as the original's records
  show. Bytes 32-34 are copied from the original's records (08 10, then 41
  for a paid call and 04 for a free one) without knowing their meaning; bytes
  24 and 31 are left at 0. The header's first three bytes (05 01 07) are
  copied from the original.
- The far end hanging up: the emulator's trace mode can't take the loop
  current away, so this follows the emulator's description of the original
  (loop current gone for a while ends the call) rather than a recorded run.
- Technician codes 801 (money taken, from the totalizer) and 986, 975 and
  the other "0" codes: what the values mean is guessed.
- The alarms' names are Elcotel's (the LP firmware manual, via the emulator
  and the payphone manager's notes); when this version raises them is read
  from the code that raises them on the original. What counts as a completed
  call for alarm 8 is taken as any call the phone dials, and the remote voice
  telemetry's hang-up times are measured on one run. Routes other than 00, 01
  and 10, and every route of coin calls but 00, aren't known: they're dialed
  as before. Alarm 8 and 9's entries in the A0 table (01, 00) do something
  else on the original; here they're kept like the others.
- The original starts sending a number's first digits down the line while
  the caller is still dialing and paying (one every 2.5 seconds), and the
  rest once paid. This version dials the whole number once paid.
- When a coin pays during "please deposit...", the original lets the
  current word or two finish before "thank you"; this version stops at the
  next word.

## What the original does that this doesn't

Most of the options an options file holds (only those in the Options table
are used); commands 23 and 2A (they start transfers whose next steps aren't
known), what command 89 does, and the data block (command 25); the alarms it
can't tell (coin and line faults, the SMDR and billing buffers, alarm 9 coin
jam / walk away, counted down from option CACD by the call handling in a way
not yet clear, and alarm 28 low battery); calling home on alarms; the second
language (option CA4B plays every prompt from the voice ROM's second page);
running a downloaded program; the service menus behind prompts 43-61; the
EEPROM copy of the settings (they stay in battery RAM); sleeping between
calls; the line checks; and listening for busy and intercept tones.
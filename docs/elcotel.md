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
  complete 6 seconds after the last key (`#` is not "end of dialing": it
  makes the number invalid).
- **Free calls:** 911, and toll-free numbers (800, 822, 833, 844, 855, 866,
  877, 888) once rates are loaded: "thank you", then dialed. `0` alone dials
  the operator as 0 then `#`.
- **Refused calls:** international (011), 0+ and 00, 10XXX carrier access,
  411, 1-411, 0-411, 555-1212, 976, 950, 900, other states, Canada and the
  Caribbean (the out-of-state block is on unless PNM clears it), and the area
  codes the rate file doesn't allow: "this call is not allowed, please hang
  up and try again".
- **Paid calls:** "please deposit 50 cents for 3 minutes", again every
  10 seconds, giving up after 30 seconds and returning the coins. Coins
  dropped before dialing count. A coin short of the price gets the rest asked
  2.8 seconds later. Paid: "thank you", then dialed (with a rate file,
  7-digit numbers get the area code in front and 1+ numbers lose the 1).
- **Paid time:** counted from the end of dialing. 28 and 6 seconds before it
  runs out it asks for the next period; paying gives "thank you" and more
  time; not paying cuts the call 2 seconds after the end. The coins stay in
  escrow until then (or until hang-up) and are collected together.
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
| `02 A3 03`, then a frame | `06`, then `06` (`15`: send it again). The first frame is the rate file's 52-byte header, the next ones its packed body |
| `02 29 03` (store) | `06 0B` (`0C` with no whole rate file) |
| `02 08 03` (reload) | `06` |
| `02 13 03` (versions) | `06` + a frame: program 05.04.04, letter B |
| `02 20 03` (status) | `06` + 48 bytes: cash box, 32 alarms, clock, totalizer |
| `02 09 03` (clock) | `06` + 6 bytes: minute, hour, weekday, day, month, year (BCD) |
| `02 21 03` (call counters) | `06` + 304 bytes: 150 counts by call type, then the money taken |
| `02 0D 03` / `02 0E 03` (call records) | a 64-byte header, then the records, 64 bytes each; `0F` when there are none (a new board keeps none) |
| `02 01 03` | hangs up |
| anything else | `18` (unknown command) |

A frame is its length (2 bytes, low first), the data, and the sum of the
data. The station id, password and payphone number are kept in battery RAM
where the stock firmware keeps them (logical C0D5, C0DB, C0E6); a new phone
gets 9999 and 99999999, as PNM expects. The rates, cash box, counters and
call records are kept in battery RAM the stock firmware doesn't use. The
board's clock (the MSM6242) is set from the time PNM sends at logon.

Call types, as the original counts them (only calls it dials): 1
emergency, 4 local, the rate file's band n as type n + 3 (5, 6, ...), 10 toll
free, 36 operator.

## Checked against the original

Prompt for prompt, digits dialed, coins collected or returned: unpaid local
and long-distance calls, refused and invalid numbers, 911, 1-800, paid local
and long-distance calls, overtime paid and cut off, hanging up mid-call and
part-paid. Remote programming: a full rate download (header, blocks, store,
reload, hang up) with calls priced as the original prices them afterwards; a
real software modem calling at 1200 and 300 bit/s; wrong passwords; the
versions, status, clock, counters (after the same calls) and call record
replies.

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
- Call records: a call's length is counted from the end of dialing; the
  original counts it from another moment, not yet known. Record bytes 24 and
  31-34 (meaning unknown) are left at 0; the header's first three bytes
  (05 01 07) are copied from the original.
- The original starts sending a number's first digits down the line while
  the caller is still dialing and paying (one every 2.5 seconds), and the
  rest once paid. This version dials the whole number once paid.
- When a coin pays during "please deposit...", the original lets the
  current word or two finish before "thank you"; this version stops at the
  next word.

## What the original does that this doesn't

PNM's options downloads (call routing and option switches: this version
takes them from its settings), the data block (command 25), the alarms in
the status, the telemetry bypass code and its service menus (prompts 43-61
and page 1), the EEPROM copy of the settings (they stay in battery RAM), the
clock's hourly wake-ups, sleeping between calls, the line and housing
checks, and listening for busy and intercept tones.

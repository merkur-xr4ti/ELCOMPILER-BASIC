' ELCOTEL: the call handling of the stock Elcotel Series 5 firmware,
' PCM 05.04.04 ("Elcotel_PGM_5.4.4_1999_27C512.BIN"), rewritten in BASIC.
'
' How it was worked out (see docs/elcotel.md):
' the original was run in the Elcotel emulator with scripted calls (lift,
' dial, drop coins, answer, hang up) and every voice prompt, dialed digit and
' coin relay pulse was recorded, on a new board (factory settings) and with
' the 517-299 rate file loaded the way PNM Plus loads it. The number
' classifier was read from the firmware's own code (4166-47A3) and its digit
' tables (430A-434E). Timings below are the ones measured on the original.
'
' Hung up, the phone sleeps with the board off, as the original does between
' calls, so it can run on the line's power. As an update file (.V94) it
' hands every ring to the stock firmware, as the other examples do: PNM
' Plus then talks to the stock firmware (rate files sent that way stay with
' it; options are shared, below), and can send another program.
'
' Remote programming, in a ROM: like the original, the phone answers a call
' with its modem on the second ring while the handset is down, and PNM Plus (or
' Elcotel Manager, or the emulator's Rate file tab) can log on with the
' station id and password, download a rate file, read the versions, status,
' clock, call counters and call records, store and reload, and hang up (see
' "Remote programming" at the end). Downloaded rates are kept in battery RAM
' and price the calls from then on, exactly as the original reads them; the
' board's clock is set from PNM's logon. PNM's options files (A3) and
' option blocks (22 / A2) go where the original keeps its options, and set
' the bypass code, station id, password, switches and call routing; the
' phone raises the original's alarms (program running from ROM, bad rates,
' bad options, counts cleared, rate reload, cash box, inactivity), which PNM
' reads in the status and the technician hears with code 967. A caller with
' a touch-tone phone instead of a modem gets remote voice telemetry. What
' the stock firmware also does but this doesn't is listed in docs/elcotel.md.
'
' Play it with the phone's own voice ROM: the SAY numbers are the original's.
' What each prompt says was inferred from where the firmware uses it (the
' recordings are too muffled for speech recognition): listen in the
' emulator's Voice ROM tab to check.
'   0-19   the numbers zero to nineteen        22-29  twenty .. ninety
'   30     a short pause (80 ms)                31     "please deposit"
'   32     "dollars"                            34     "cents"
'   36     "for"                                37     "one minute"
'   38     "thank you"                          40     "minutes"
'   41 42  "please hang up and try again"       58 56  "this call is not allowed"

' ---- settings -------------------------------------------------------------

RATEFILE = 1        ' until a rate file is downloaded: 1 price calls as the
                    '    firmware does with the 517-299 rate file loaded;
                    '    0 as a new board (factory settings)
ANSWERRINGS = 2     ' the modem answers on this ring (0: never) for PNM Plus
OUTOFSTATE = 1      ' 1: allow coin calls to other states, Canada and the
                    '    Caribbean (the firmware blocks them unless PNM clears
                    '    option C242 bit 2)
ANSWERSUP = 0       ' 1: give the coins back when the call was never answered
                    '    (option C243 bit 1; off on a new board)
                    ' Once PNM has sent an options file, these two come from
                    ' it (C242 bit 2, C243 bit 1) instead.
HOMENPA$ = "517"    ' the phone's area code and exchange: calls to its own
HOMENXX$ = "299"    ' exchange are local (rate band 1)

' timings measured on the original, in hundredths of a second
DIGITWAIT = 615     ' the number is complete 6 s after the last key (and the
                    '    original is 0.15 s more starting to speak)
RATEDWAIT = 510     ' ... 5 s with a rate file
OPWAIT = 500        ' 0 alone (the operator): 5 s
RATEDOP = 408       ' ... 4 s with a rate file
EARLY950 = 112      ' 950 and 4 digits: complete 1.1 s after the last key
RATED950 = 27       ' ... 0.3 s with a rate file
EARLYFREE = 102     ' 1 and a toll-free number: 1 s after the last key
RATEDFREE = 0       ' ... at once with a rate file
TELEDIGIT = 500     ' ... 5 s for the bypass code (# first) and technician codes
TELEGAP = 260       ' a technician report is said again 2.6 s after it ends
VTWAIT = 3000       ' remote voice telemetry: hang up after 30 s with no key
REPEATSAY = 1000    ' "please deposit..." again 10 s after it last started
FIRSTSAY = 972      ' ... the first repeat 9.72 s after the first time
PAYWAIT = 3000      ' given up 30 s after the first time, mid-word if need be
COINWAIT = 1500     ' ... or 15 s after the last coin
COINSAY = 290       ' a coin short of the price: the rest is asked 2.9 s
                    '    after it came in
TELEWAIT = 410      ' technician mode: the first code must start within 4.1 s
' and in seconds, around the end of each paid period
WARN1 = 28          ' first "please deposit" 28 s before the time runs out
WARN2 = 6           ' and again 6 s before
GRACE = 2           ' cut off 2 s after it ran out

' the rate file's price bands: cents and minutes for the first period
' (minutes 0 = no time limit), then cents and minutes for each period after
DIM BP(7)
DIM BM(7)
DIM BAP(7)
DIM BAM(7)
BP(1) = 25 : BM(1) = 0 : BAP(1) = 0 : BAM(1) = 0          ' local exchange
BP(2) = 25 : BM(2) = 3 : BAP(2) = 25 : BAM(2) = 3
BP(3) = 50 : BM(3) = 3 : BAP(3) = 50 : BAM(3) = 3         ' Michigan
BP(4) = 50 : BM(4) = 3 : BAP(4) = 50 : BAM(4) = 3         ' other states
BP(5) = 75 : BM(5) = 3 : BAP(5) = 75 : BAM(5) = 3         ' Canada
BP(6) = 250 : BM(6) = 1 : BAP(6) = 250 : BAM(6) = 3       ' Caribbean
BP(7) = 0 : BM(7) = 0 : BAP(7) = 0 : BAM(7) = 0           ' toll free

' Battery-backed RAM (NVPEEK / NVPOKE addresses; they survive power-off).
' The station id, PNM password and payphone number are where the stock
' firmware keeps them (logical C0D5, C0DB, C0E6), so PNM and the emulator
' find them the same way; the rest is in RAM the stock firmware never uses.
NVOPT = &H1000      ' the options, logical C000-CFFF as on the original: the
                    ' signature PNM writes ("RATES FOR PCM 5 (C) COPYRIGHT
                    ' BY"), the fields below, the switches at C240-C24B, the
                    ' call routing at C250 + call type, and the checksum at
                    ' CFFE (the byte sum of C000-CFFD, low byte first)
NVBYPASS = &H10CC   ' telemetry bypass code: how many digits, then them
NVID = &H10D5       ' station id: how many bytes, then the digits
NVPW = &H10DB       ' PNM password: how many characters, then them
NVNUM = &H10E6      ' payphone number, 10 digits (PNM sends the last 7)
NVMAGIC = &H4000    ' "EB" once a whole rate file is in, then its length
NVHEAD = &H4010     ' the rate file's 52-byte header ("517299" at 18-23)
RB = &H4100         ' the rate file's body, unpacked (up to 5F00h)
NVCASH = &H6000     ' cash box, last cash box collection (5-cent units, 2 bytes
                    ' each), totalizer (4 bytes)
NVCOUNT = &H6100    ' the calls placed, by call type (150 x 2 bytes), then the
                    ' money taken (4 bytes, 5-cent units): PNM's counters
NVREC = &H6400      ' call records for PNM, 64 bytes each, at most 32
NVRECN = &H6C00     ' how many records, and how many sent in this PNM call
NVALARM = &HF356    ' the 32 alarms, one byte each (bit 0 raised, bit 1
                    ' reported to PNM), at the original's F356 + n
NVINACT = &HF32C    ' the inactivity alarm's hours left (the original's F32C)
NVEC65 = &HEC65     ' the original's incoming-call flags (bit 4: remote voice
                    ' telemetry), where the emulator looks for them
NVMEM = &H60F0      ' "C2" once the cash box, counters and alarms are set up
NVSCR = &H7000      ' scratch: options coming with command A2 (512 bytes)
SIG1$ = "RATES FOR PCM 5 "  ' the signature, in two halves
SIG2$ = "(C) COPYRIGHT BY"

DIM CB(16)          ' a PNM command
DIM PD(31)          ' the password frame
DIM FD(64)          ' a reply's data
DIM PW(7)           ' powers of two, for the exchange tables
DIM CK(5)           ' the clock, as PNM reads it
DIM RC(5)           ' the clock when the call was dialed, for its record
PW(0) = 1 : PW(1) = 2 : PW(2) = 4 : PW(3) = 8
PW(4) = 16 : PW(5) = 32 : PW(6) = 64 : PW(7) = 128

' ---- the phone ------------------------------------------------------------

' While the handset is down the phone sleeps (SLEEP: the board off, as the
' original switches itself off), and every lift, ring or hourly wake-up
' starts this program again from here, with its variables cleared. NVSTATE
' says whether this start is such a wake-up (A5h) or a power-up, and keeps
' the hour the inactivity count last saw and the handset alarm's count.
NVSTATE = &H60F4
' In an update file (.V94; its RAM is mapped with CBR 2Ah, a ROM's with 12h)
' a ring while the phone sleeps goes to the stock firmware, which answers
' PNM Plus, takes rate files and options, and can be sent another program.
' In a ROM there is no stock firmware: this program's own modem answers.
ISUPD = IN(&H38) = &H2A
WOKE = NVPEEK(NVSTATE) = &HA5
NVPOKE NVSTATE, 0
PRINT "ELCOTEL PCM 05.04.04 CALL HANDLING IN BASIC"
LASTHR = -1                 ' the hour the inactivity count last saw
IF WOKE THEN
    Y = NVPEEK(NVSTATE + 1)
    IF Y >= 1 AND Y <= 24 THEN LASTHR = Y - 1
    HN = NVPEEK(NVSTATE + 2)
ELSE
    REFUND                  ' at power-up the original empties the escrow
    GOSUB CheckMemory
END IF
GOSUB LoadSettings
IF NOT NVOK THEN
    AN = 10                 ' bad rates: no rate file
    GOSUB RaiseAlarm
END IF
IF NVOK THEN PRINT "USING THE DOWNLOADED RATE FILE "; HOMENPA$; HOMENXX$

Idle:
    IF BOOTED THEN GOSUB HandsetCheck
    BOOTED = TRUE
    CLEARKEYS
    RINGS = 0
    WASRING = 0
    LASTRING = TICKS - 100
    DO WHILE ONHOOK
        ' ringing while the handset is down: the modem answers (PNM Plus).
        ' In an update file the stock firmware does, from SLEEP.
        RNOW = FALSE
        IF NOT ISUPD THEN
            IF RINGING THEN LASTRING = TICKS
            RNOW = TICKS - LASTRING < 30
            IF RNOW AND NOT WASRING THEN
                RINGS = RINGS + 1
                RSTART = TICKS
                PRINT "RING "; RINGS
            END IF
            IF WASRING AND NOT RNOW AND ANSWERRINGS > 0 AND RINGS >= ANSWERRINGS THEN
                GOSUB Remote
                RINGS = 0
                LASTRING = TICKS - 100
            END IF
            WASRING = RNOW
            IF RINGS > 0 AND NOT RNOW AND TICKS - RSTART > 900 THEN RINGS = 0
        END IF
        GOSUB HourCheck
        ' nothing going on (the hourly job done, no ring being counted): the
        ' board off until a lift, a ring or the next hour
        IF HCDONE AND RINGS = 0 AND NOT RNOW THEN
            NVPOKE NVSTATE, &HA5
            SLEEP
            NVPOKE NVSTATE, 0   ' still on: the handset was lifted, or a ring came
        END IF
    LOOP
    PRINT "OFF HOOK"
    PRE$ = ""
    RETRIED = FALSE
    IF PROGBUTTON THEN
        ' the program button held while the handset is lifted: the original
        ' starts again with its factory options
        PRINT "PROGRAM BUTTON: FACTORY OPTIONS"
        GOSUB FactoryOptions
        GOSUB LoadSettings
        AN = 4
        GOSUB RaiseAlarm
    END IF
Number:
    ' dial tone comes from the line; the firmware only listens for digits
    GOSUB GetNumber
    IF N$ = "" THEN GOTO HungUp
    ' # and the telemetry bypass code: the technician's codes. With option
    ' C240 bit 6 clear, an open upper housing (port 61 bit 4 low) lets any 8
    ' digits in and the phone says nothing first; closed, the code must
    ' match. With bit 6 set, only an open housing and the right code do.
    TOK = FALSE
    TELEQUIET = FALSE
    IF LEFT$(N$, 1) = "#" AND LEN(N$) = LEN(BYPASS$) THEN
        HOPEN = (IN(&H61) AND &H10) = 0
        IF NVPEEK(NVOPT + &H240) AND &H40 THEN
            IF HOPEN AND N$ = BYPASS$ THEN TOK = TRUE
        ELSEIF HOPEN THEN
            TOK = TRUE
            TELEQUIET = TRUE
        ELSEIF N$ = BYPASS$ THEN
            TOK = TRUE
        END IF
    END IF
    IF NOT TOK AND NOT RETRIED AND LEFT$(N$, 1) = "#" AND LEN(N$) = LEN(BYPASS$) THEN
        ' a code of the bypass code's length that isn't it: the original goes
        ' on waiting for more keys, as for a number, before giving up
        RETRIED = TRUE
        PRE$ = N$
        GOTO Number
    END IF
    IF TOK THEN
        GOSUB Telemetry
        IF TELEXIT THEN GOTO Number
        GOTO HungUp
    END IF
    ' # and the cash vault code (3 digits, option CA0A): alarm 3, "thank
    ' you", and with no key soon after "please hang up and try again"
    IF LEN(N$) = 4 AND LEFT$(N$, 1) = "#" THEN
        V$ = ""
        FOR J = 0 TO 2
            Y = NVPEEK(NVOPT + &HA0A + J)
            IF Y >= 1 AND Y <= 10 THEN V$ = V$ + CHR$(48 + (Y MOD 10))
        NEXT
        IF LEN(V$) = 3 AND MID$(N$, 2) = V$ THEN
            PRINT "CASH VAULT CODE"
            AN = 3
            GOSUB RaiseAlarm
            SAY 30
            SAY 38
            T5 = TICKS
            K = 0
            DO WHILE K = 0 AND TICKS - T5 < TELEWAIT AND OFFHOOK
                K = KEY
            LOOP
            IF ONHOOK THEN GOTO HungUp
            IF K = 0 THEN GOTO Invalid
            GOTO WaitHangUp
        END IF
    END IF
    ' * and two digits: speed dial 20-69 from the table PNM sent (BA0E, 17
    ' bytes each: digit count, 11 digits with 11 = *, 12 = #, initial rate in
    ' nickels or F4 for the rate file's, its minutes, additional rate and
    ' minutes, call type), when the options route call type 17 (C261)
    SPEED = FALSE
    IF LEN(N$) = 3 AND LEFT$(N$, 1) = "*" THEN
        SC = VAL(MID$(N$, 2))
        SE = &HA0E + (SC - 20) * 17
        IF SC >= 20 AND SC <= 69 AND NVPEEK(NVOPT + &H261) <> 0 THEN
            SN = NVPEEK(SE)
            IF SN >= 1 AND SN <= 11 THEN
                S$ = ""
                FOR J = 1 TO SN
                    Y = NVPEEK(SE + J)
                    IF Y <= 10 THEN S$ = S$ + CHR$(48 + (Y MOD 10))
                    IF Y = 11 THEN S$ = S$ + "*"
                    IF Y = 12 THEN S$ = S$ + "#"
                NEXT
                PRINT "SPEED DIAL "; SC; ": "; S$
                N$ = S$
                SPEED = TRUE
            END IF
        END IF
    END IF
    ROUTE = 1
    GOSUB Classify
    IF SPEED AND KIND = 4 AND NVPEEK(SE + 12) <> &HF4 THEN
        ' the entry's own price
        PRICE = NVPEEK(SE + 12) * 5
        MINS = NVPEEK(SE + 13)
        ADDP = NVPEEK(SE + 14) * 5
        ADDM = NVPEEK(SE + 15)
    END IF
    IF KIND = 0 THEN GOTO Invalid
    IF KIND = 1 THEN GOTO Refused
    ' an options file routes each call type (C250 + type): 0 refuses it, bit
    ' 0 says "thank you" and dials it as a new phone does, bit 4 alone dials
    ' at once (the operator without the #)
    IF KIND = 3 THEN CTYPE = 36
    IF OPTOK AND CTYPE >= 0 AND CTYPE < 56 THEN ROUTE = NVPEEK(NVOPT + &H250 + CTYPE)
    ' dial-around needs a route number (the low half), even on a new phone
    IF AROUND THEN ROUTE = NVPEEK(NVOPT + &H250 + CTYPE) AND 15
    IF ROUTE = 0 THEN
        SPECIAL = TRUE
        GOTO Refused
    END IF
    IF KIND = 2 THEN GOTO FreeCall
    IF KIND = 3 THEN GOTO Operator
    GOTO CoinCall

' A number the firmware doesn't know (too short, 611, a # in it...)
Invalid:
    PRINT N$; ": NOT A NUMBER"
    SAY 30
    SAY 41
    SAY 42
    SAY 30
    SAY 30
    SAY 30
    SAY 38
    GOTO WaitHangUp

' A call the phone's settings don't allow
Refused:
    PRINT N$; ": NOT ALLOWED FROM THIS PHONE"
    SAY 30
    ' refused by the special-number checks of a rate file, or by the
    ' options' call routing: one more pause
    IF SPECIAL AND (RATEFILE = 1 OR NVOK OR ROUTE = 0 OR AROUND) THEN SAY 30
    SAY 58
    SAY 56
    SAY 30
    SAY 30
    SAY 41
    SAY 42
    GOTO WaitHangUp

' 911 and toll-free numbers: dialed at once, no coins
FreeCall:
    PRINT N$; ": FREE CALL"
    ' 911 routed 10h is dialed with no prompt; other free calls say thank you
    IF (ROUTE AND 1) OR CTYPE <> 1 THEN
        SAY 30
        SAY 38
    END IF
    DIAL N$
    GOSUB CountCall
    GOSUB InCall
    PU = 0
    GOSUB SaveRecord
    GOTO WaitHangUp

' 0 on its own: the operator. The original dials 0 and then # (end of
' dialing), without a prompt.
Operator:
    PRINT "0: OPERATOR"
    IF ROUTE AND 1 THEN DIAL "0#" ELSE DIAL "0"
    CTYPE = 36
    GOSUB CountCall
    GOSUB InCall
    PU = 0
    GOSUB SaveRecord
    GOTO WaitHangUp

' A paid call: PRICE cents for MINS minutes (0 = no limit), then ADDP cents
' for each ADDM minutes more.
CoinCall:
    IF SPEED THEN SAY 30            ' a speed dial: one more pause first
    PRINT N$; ": "; PRICE; " CENTS";
    IF MINS > 0 THEN PRINT " FOR "; MINS; " MIN, THEN "; ADDP; " PER "; ADDM; " MIN" ELSE PRINT ", NO TIME LIMIT"
    IF CREDIT >= PRICE THEN GOTO Paid
    ' times in ticks from T0: NEXTSAY the next "please deposit", DL when it's
    ' given up (that breaks off a prompt mid-word, as the original does)
    T0 = TICKS
    C = COIN                        ' coins from before are in CREDIT already
    LC = COINTICKS
    NEXTSAY = 0
    DL = PAYWAIT
    DO
        IF ONHOOK THEN GOTO HungUp
        C = COIN
        IF C THEN
            PRINT "COIN "; C; " CENTS, "; CREDIT; " OF "; PRICE
            IF CREDIT >= PRICE THEN GOTO Paid
            ' timed from when the coin came in, even during a prompt
            LC = COINTICKS
            NEXTSAY = LC - T0 + COINSAY
            DL = LC - T0 + COINWAIT
        END IF
        E = TICKS - T0
        IF E >= DL THEN GOTO NotPaid
        IF E >= NEXTSAY THEN
            A = PRICE - CREDIT
            M = MINS
            SAYSTOP = PRICE
            DLON = TRUE
            GOSUB SayDeposit
            DLON = FALSE
            IF NEXTSAY = 0 THEN NEXTSAY = FIRSTSAY ELSE NEXTSAY = NEXTSAY + REPEATSAY
        END IF
    LOOP

NotPaid:
    PRINT "NOT PAID IN TIME"
    SAY 30
    SAY 41
    IF CREDIT > 0 THEN REFUND       ' the original's coins drop as "try again" starts
    SAY 42
    SAY 30
    SAY 30
    SAY 30
    SAY 38
    GOTO WaitHangUp

Paid:
    PRINT "PAID - DIALING "; D$
    SAY 30
    SAY 38
    DIAL D$
    GOSUB CountCall
    ' the paid time counts from the end of dialing
    SECS = 0
    LASTT = TICKS
    ' coins beyond the price buy no more time: they all pay the first period,
    ' and only coins after a warning extend the call (as the original does)
    PAIDFOR = CREDIT
    ENDS = MINS * 60
    W = 0
    ANS = 0
    LG = FALSE
    DO
        GOSUB Tick
        IF ONHOOK THEN GOTO CallOver
        GOSUB LoopCheck
        IF FAREND THEN
            PRINT "THE FAR END HUNG UP"
            GOSUB Settle
            GOTO WaitHangUp
        END IF
        IF ANSWERED AND ANS = 0 THEN
            ANS = 1
            PRINT "ANSWERED"
        END IF
        K = KEY
        IF K THEN DIAL CHR$(K)      ' keys pressed in the call go down the line
        IF MINS > 0 THEN
            C = COIN
            IF W > 0 AND ADDP > 0 AND CREDIT >= PAIDFOR + ADDP THEN
                PAIDFOR = CREDIT
                ENDS = ENDS + ADDM * 60
                W = 0
                PRINT "PAID FOR "; ADDM; " MIN MORE"
                SAY 30
                SAY 38
            END IF
            IF W = 0 AND SECS >= ENDS - WARN1 THEN
                W = 1
                A = ADDP
                M = ADDM
                SAYSTOP = PAIDFOR + ADDP
                GOSUB SayDeposit
            END IF
            IF W = 1 AND SECS >= ENDS - WARN2 THEN
                W = 2
                A = ADDP
                M = ADDM
                SAYSTOP = PAIDFOR + ADDP
                GOSUB SayDeposit
            END IF
            IF SECS >= ENDS + GRACE THEN
                PRINT "TIME UP - COLLECTING "; CREDIT; " CENTS"
                SAY 30
                SAY 38
                GOSUB CashIn
                PU = CREDIT / 5
                COLLECT                 ' the coins in escrow end the call
                GOSUB SaveRecord
                GOTO WaitHangUp
            END IF
        END IF
    LOOP

' Hung up during a paid call: the coins go to the cash box about a second
' later (or back, with answer supervision on and no answer).
CallOver:
    PAUSE 950
    GOSUB Settle
    GOTO Idle

' The coins of a paid call that's over: into the cash box, or back with
' answer supervision on and no answer; then its record.
Settle:
    PU = 0
    IF CREDIT > 0 THEN
        IF ASUP = 1 AND ANS = 0 THEN
            PRINT "NOT ANSWERED - REFUND "; CREDIT
            REFUND
        ELSE
            PRINT "COLLECTING "; CREDIT
            GOSUB CashIn
            PU = CREDIT / 5
            COLLECT
        END IF
    END IF
    GOSUB SaveRecord
    RETURN

' FAREND once the line has given no loop current (port 60 bits 1 and 2) for
' 2 seconds while the handset is up: the far end hung up. (The emulator
' signals it this way; the original settles the coins and drops the call,
' its exact timing wasn't measured.)
LoopCheck:
    FAREND = FALSE
    IF (IN(&H60) AND 6) = 0 THEN
        IF NOT LG THEN
            LG = TRUE
            LGT = TICKS
        ELSEIF TICKS - LGT > 200 THEN
            FAREND = TRUE
        END IF
    ELSE
        LG = FALSE
    END IF
    RETURN

' Any other time: wait for the handset to go down, give back unused coins
WaitHangUp:
    DO WHILE OFFHOOK
    LOOP
HungUp:
    PRINT "HUNG UP"
    PAUSE 750
    IF CREDIT > 0 THEN
        PRINT "GIVING BACK "; CREDIT; " CENTS"
        REFUND
    END IF
    GOTO Idle

' ---- pieces ---------------------------------------------------------------

' The number dialed, into N$: it's complete DWAIT after the last key (at
' once for 1 and a toll-free number, or 950 and 4 digits).
' N$ = "" if the handset went down first. PRE$ holds a key already pressed.
GetNumber:
    N$ = PRE$
    PRE$ = ""
    EW = -1
    T = TICKS
    DO
        IF ONHOOK AND NOT VT THEN
            N$ = ""
            RETURN
        END IF
        IF VT AND LEN(N$) = 0 AND TICKS - T > VTWAIT THEN
            N$ = ""                ' remote voice telemetry: nobody keying
            RETURN
        END IF
        K = KEY
        IF K THEN
            IF LEN(N$) < 24 THEN N$ = N$ + CHR$(K)
            T = TICKS
            ' 1 and a toll-free number, or 950 and 4 digits: complete sooner
            EW = -1
            IF NOT TELE AND NOT VT THEN
                L = LEN(N$)
                IF L = 7 AND LEFT$(N$, 3) = "950" THEN EW = W950
                IF L = 11 AND LEFT$(N$, 1) = "1" THEN
                    A$ = MID$(N$, 2, 3)
                    GOSUB NpaBand
                    IF B = 7 THEN EW = WFREE
                END IF
            END IF
        END IF
        DW = DWAIT
        IF N$ = "0" THEN DW = OWAIT
        IF EW >= 0 THEN DW = EW
        IF (TELE OR LEFT$(N$, 1) = "#") AND NOT VT THEN DW = TELEDIGIT
        IF VT THEN DW = 530         ' keys from the line: 5.3 s
        IF LEN(N$) > 0 AND TICKS - T > DW THEN RETURN
    LOOP

' A free call (911, operator, toll free) until the handset goes down; keys
' go down the line.
InCall:
    LG = FALSE
    DO WHILE OFFHOOK
        GOSUB Tick
        GOSUB LoopCheck
        IF FAREND THEN
            PRINT "THE FAR END HUNG UP"
            RETURN
        END IF
        K = KEY
        IF K THEN DIAL CHR$(K)
    LOOP
    RETURN

' What kind of call N$ is, in the firmware's order (its classifier at 41CD):
' KIND 0 not a number, 1 not allowed, 2 free, 3 operator, 4 paid (PRICE,
' MINS, ADDP, ADDM).
Classify:
    KIND = 0
    AROUND = FALSE
    SPECIAL = FALSE                 ' refused by the special-number checks
    D$ = N$                         ' what a paid call dials
    L = LEN(N$)
    IF N$ = "911" THEN
        KIND = 2                    ' emergency (call type 1)
        CTYPE = 1
        RETURN
    END IF
    ' international, 0+1, 00 (operator), 10XXX carrier access, directory
    ' assistance: refused by the call routing of both a new board and the
    ' 517-299 rate file
    ' dial-around: a carrier code, 10XXX or 101XXXX, then a 0+ or 1+ number:
    ' call type 9 (10XXX 0+) or 16 (10XXX 1+), free and dialed at once when
    ' the options route that type (C259, C260) and there are rates (a new
    ' phone refuses them, as it does toll-free numbers)
    IF LEFT$(N$, 2) = "10" THEN
        IF LEFT$(N$, 3) = "101" THEN R$ = MID$(N$, 8) ELSE R$ = MID$(N$, 6)
        IF LEFT$(R$, 1) = "0" OR LEFT$(R$, 1) = "1" THEN
            IF LEFT$(R$, 1) = "0" THEN CTYPE = 9 ELSE CTYPE = 16
            AROUND = TRUE
            IF RATEFILE = 1 OR NVOK THEN KIND = 2 ELSE KIND = 1
            SPECIAL = TRUE
            RETURN
        END IF
    END IF
    ' 950-XXXX carrier access (also as 1-950 or with an area code): free, call
    ' type 13, when there are rates; refused on a new phone
    X$ = N$
    IF (L = 8 OR L = 11) AND LEFT$(N$, 1) = "1" THEN X$ = MID$(N$, 2)
    IF LEN(X$) = 10 THEN X$ = MID$(X$, 4)
    IF (RATEFILE = 1 OR NVOK) AND LEN(X$) = 7 AND LEFT$(X$, 3) = "950" THEN
        KIND = 2
        CTYPE = 13
        RETURN
    END IF
    IF LEFT$(N$, 3) = "011" OR LEFT$(N$, 2) = "01" OR LEFT$(N$, 2) = "00" OR LEFT$(N$, 2) = "10" THEN
        KIND = 1
        SPECIAL = TRUE
        RETURN
    END IF
    IF N$ = "411" OR N$ = "1411" OR N$ = "0411" THEN
        KIND = 1
        SPECIAL = TRUE
        RETURN
    END IF
    IF N$ = "0" THEN
        KIND = 3
        RETURN
    END IF
    IF LEFT$(N$, 1) = "0" THEN
        KIND = 1                    ' 0 + number (operator assisted)
        SPECIAL = TRUE
        RETURN
    END IF
    ' 1 + 10 digits or 10 digits: area code, exchange, line
    X$ = N$
    IF L = 11 AND LEFT$(N$, 1) = "1" THEN X$ = MID$(N$, 2)
    IF LEN(X$) = 10 THEN
        A$ = LEFT$(X$, 3)
        NXX$ = MID$(X$, 4, 3)
        GOSUB AreaBand
        IF FREEB THEN
            ' toll free (the firmware's own list: 800 822 833 ... 888)
            IF RATEFILE = 1 OR NVOK THEN KIND = 2 ELSE KIND = 1
            CTYPE = B + 3
            RETURN
        END IF
        IF MID$(X$, 4) = "5551212" THEN
            KIND = 1                ' directory assistance
            SPECIAL = TRUE
            RETURN
        END IF
        IF A$ = "900" OR MID$(X$, 4, 3) = "976" OR MID$(X$, 4, 3) = "950" THEN
            KIND = 1
            RETURN
        END IF
        IF RATEFILE = 0 AND NOT NVOK THEN
            KIND = 1                ' a new board allows no long distance
            RETURN
        END IF
        IF B = 0 THEN
            KIND = 1
            RETURN
        END IF
        IF NOT INSTATE AND OOS = 0 THEN
            KIND = 1                ' out of state
            RETURN
        END IF
        D$ = X$                     ' dialed as 10 digits, without the 1
        GOSUB UseBand
        RETURN
    END IF
    ' 7 digits starting 2-9: a call in the phone's own area code
    IF L = 7 AND ASC(N$) >= ASC("2") AND ASC(N$) <= ASC("9") THEN
        IF N$ = "5551212" THEN
            KIND = 1                ' directory assistance
            SPECIAL = TRUE
            RETURN
        END IF
        IF LEFT$(N$, 3) = "976" OR LEFT$(N$, 3) = "950" THEN
            KIND = 1
            RETURN
        END IF
        IF RATEFILE = 0 AND NOT NVOK THEN
            ' a new board: 25 cents for 5 minutes, then 25 cents a minute
            KIND = 4
            CTYPE = 4
            PRICE = 25
            MINS = 5
            ADDP = 25
            ADDM = 1
            RETURN
        END IF
        A$ = HOMENPA$
        NXX$ = LEFT$(N$, 3)
        GOSUB AreaBand
        IF B = 0 THEN
            KIND = 1
            RETURN
        END IF
        D$ = HOMENPA$ + N$          ' dialed with the area code in front
        GOSUB UseBand
        RETURN
    END IF
    RETURN

' The price of rate band B (a free band makes it a free call).
UseBand:
    IF NVOK THEN
        GOSUB NvBandPrice
        PRICE = BPRICE
        MINS = BMINS
        ADDP = BADD
        ADDM = BADDM
    ELSE
        PRICE = BP(B)
        MINS = BM(B)
        ADDP = BAP(B)
        ADDM = BAM(B)
    END IF
    KIND = 4
    IF PRICE = 0 THEN KIND = 2
    CTYPE = B + 3                   ' the original counts band n as call type n + 3
    RETURN

' The band of area code A$, exchange NXX$, into B (0: not allowed), with
' FREEB (a free band) and INSTATE (the area code is priced exchange by
' exchange: the phone's own state). From the downloaded rate file if there
' is one, else the built-in 517-299 tables.
AreaBand:
    FREEB = FALSE
    IF NVOK THEN
        NPA = VAL(A$)
        B = 0
        IF NPA >= 200 THEN B = NVPEEK(RB + NPA - 200)
        INSTATE = B = 254
        IF B = 254 THEN GOSUB NvExchange
        IF B > NVPEEK(RB + 888) THEN B = 0
        IF B > 0 THEN
            GOSUB NvBandPrice
            IF BPRICE = 0 AND BADD = 0 THEN FREEB = TRUE
        END IF
        RETURN
    END IF
    GOSUB NpaBand
    INSTATE = B = 254
    IF B = 254 THEN
        ' Michigan: priced exchange by exchange
        B = 3
        IF A$ = HOMENPA$ AND NXX$ = HOMENXX$ THEN B = 1
    END IF
    IF B = 7 THEN FREEB = TRUE
    RETURN

' A downloaded rate file's band for exchange NXX$ of area code NPA. The file
' lists the area codes priced by exchange (body bytes 890 on, 6 each: the
' area code, then its default band at +3); each has an exchange table (at the
' offset in bytes 879-880, 103 bytes each: its band, two bytes, then one bit
' per exchange 200-999). The first table of the area code holding the
' exchange gives the band, else the default band. Checked against the
' original: 517-202 and 517-299 band 1, 517-222 band 2, 517-555, 313-222
' and 734-555 band 3.
NvExchange:
    NXX = VAL(NXX$)
    NE = NVPEEK(RB + 887)
    TB = NVPEEK(RB + 879) + NVPEEK(RB + 880) * 256
    DEFB = 0
    B = 0
    IF NE = 0 THEN RETURN
    FOR EN = 0 TO NE - 1
        P = RB + 890 + EN * 6
        IF NVPEEK(P) + NVPEEK(P + 1) * 256 = NPA THEN
            IF DEFB = 0 THEN DEFB = NVPEEK(P + 3)
            IF NXX >= 200 THEN
                T = RB + TB + EN * 103
                Y = NVPEEK(T + 3 + (NXX - 200) / 8)
                IF (Y / PW((NXX - 200) MOD 8)) MOD 2 = 1 THEN
                    B = NVPEEK(T)
                    RETURN
                END IF
            END IF
        END IF
    NEXT
    B = DEFB
    RETURN

' The prices of downloaded band B: the band table's offset is in body bytes
' 877-878, 4 bytes a band (first period in 5-cent units, its minutes (FE: no
' limit), each later period in 5-cent units, its minutes).
NvBandPrice:
    P = RB + NVPEEK(RB + 877) + NVPEEK(RB + 878) * 256 + (B - 1) * 4
    BPRICE = NVPEEK(P) * 5
    BMINS = NVPEEK(P + 1)
    IF BMINS = 254 THEN BMINS = 0
    BADD = NVPEEK(P + 2) * 5
    BADDM = NVPEEK(P + 3)
    RETURN

' The 517-299 rate file's band for area code A$, into B: 0 not allowed,
' 4 other states (anything not listed), 5 Canada, 6 Caribbean, 7 toll free,
' 254 Michigan (decided by the exchange).
NpaBand:
    B = 4
    FOR I = 1 TO 24 STEP 3
        IF MID$("800822833844855866877888", I, 3) = A$ THEN B = 7
    NEXT
    FOR I = 1 TO 36 STEP 3
        IF MID$("231248269313517586616734810906947989", I, 3) = A$ THEN B = 254
    NEXT
    FOR I = 1 TO 177 STEP 3
        IF MID$("204226236249250257263273289306343354365367368382403416418428431437438450468474506514519548568579581584587604613633639647672683705709742753778780782807819825851867873879902905942", I, 3) = A$ THEN B = 5
    NEXT
    FOR I = 1 TO 81 STEP 3
        IF MID$("242246264268284340345441473649658664670671684721758767784787809829849868869876939", I, 3) = A$ THEN B = 6
    NEXT
    FOR I = 1 TO 255 STEP 3
        IF MID$("200211221222230232233237238241243244245247255258259261265266271275277278280282285286287288290291292293294295296297298299300311322328333335338342344348349355356358359362366370371372373374375376377378379381383384387388389390391392393394395396397398399400411", I, 3) = A$ THEN B = 0
        IF MID$("420421422426427429433439444446449452453454455456459460461462466467476477481482485486487488489490491492493494495496497498499500511521522523524525526527528529532533535536537538542543544545546547549550552553554555556558560566569576577578583588589590591592593", I, 3) = A$ THEN B = 0
        IF MID$("594595596597598599600611622625627632634635637638642643644648652653654655663665666668673674675676677679685687688690691692693694695696697698699700710711722723733735736739741744745746749750751752755756759764766768776777783788789790791792793794795796797798799", I, 3) = A$ THEN B = 0
    NEXT
    FOR I = 1 TO 231 STEP 3
        IF MID$("811823824827834836841842846852853871874875880881882883884885886887889890891892893894895896897898899900911921922923926927932933935944946950953955957958960961962963964965966967968969974976977981982987988990991992993994995996997998999", I, 3) = A$ THEN B = 0
    NEXT
    RETURN

' "Please deposit A cents for M minutes" as the original builds it:
' dollars, a pause and "dollars"; then the cents; then "for one minute" or
' "for N minutes" (nothing when the time is unlimited). Like the original, it
' stops at the end of a word once CREDIT reaches SAYSTOP (a coin paid it).
SayDeposit:
    P = 30
    GOSUB Say1
    P = 31
    GOSUB Say1
    IF A >= 100 THEN
        X = A / 100
        GOSUB SayNumber
        P = 30
        GOSUB Say1
        P = 32
        GOSUB Say1
    END IF
    IF A MOD 100 > 0 THEN
        X = A MOD 100
        GOSUB SayNumber
        P = 34
        GOSUB Say1
    END IF
    IF M = 1 THEN
        P = 36
        GOSUB Say1
        P = 37
        GOSUB Say1
    END IF
    IF M > 1 THEN
        P = 36
        GOSUB Say1
        X = M
        GOSUB SayNumber
        P = 40
        GOSUB Say1
    END IF
    RETURN

' X (0-99) spoken: 0-19 are prompts 0-19, the tens are prompts 22-29.
SayNumber:
    IF X < 20 THEN
        P = X
        GOSUB Say1
    ELSE
        P = 20 + X / 10
        GOSUB Say1
        IF X MOD 10 > 0 THEN
            P = X MOD 10
            GOSUB Say1
        END IF
    END IF
    RETURN

' Prompt P, unless the coins asked for have come in.
' In technician mode a key pressed stops the rest (kept in TK).
' Asking for coins (DLON), it's cut short when time runs out (CoinCall's DL).
Say1:
    IF TELE THEN
        IF TK = 0 THEN TK = KEY
        IF TK THEN RETURN
    END IF
    IF CREDIT >= SAYSTOP THEN RETURN
    IF DLON THEN
        IF COINTICKS <> LC THEN DL = COINTICKS - T0 + COINWAIT
        R = T0 + DL - TICKS
        IF R > 0 THEN SAY P, 0, R
        RETURN
    END IF
    SAY P
    RETURN

' Whole seconds since LASTT was set, kept in SECS (TICKS wraps every 327 s).
Tick:
    D = TICKS - LASTT
    IF D >= 100 THEN
        SECS = SECS + D / 100
        LASTT = LASTT + (D / 100) * 100
    END IF
    RETURN

' ---- settings kept in battery RAM -----------------------------------------

' Read what PNM left: the station id's length (IDN), and whether a whole
' rate file is there (NVOK, with the phone's area code and exchange from its
' header). A phone with no station id or password gets the defaults PNM
' uses for a new phone, 9999 and 99999999, kept where the stock firmware
' keeps them.
LoadSettings:
    IDN = NVPEEK(NVID) AND 15
    IF IDN = 0 OR IDN > 5 THEN
        NVPOKE NVID, 4
        FOR I = 1 TO 4
            NVPOKE NVID + I, 9
        NEXT
        IDN = 4
        GOSUB OptSum
    END IF
    IDDEF = FALSE
    Y = NVPEEK(NVPW)
    IF Y < 1 OR Y > 8 THEN
        NVPOKE NVPW, 8
        FOR I = 1 TO 8
            NVPOKE NVPW + I, 57
        NEXT
        GOSUB OptSum
    END IF
    ' the telemetry bypass code: # and its digits (99999999 on a new phone)
    Y = NVPEEK(NVBYPASS)
    IF Y < 1 OR Y > 8 THEN
        NVPOKE NVBYPASS, 8
        FOR I = 1 TO 8
            NVPOKE NVBYPASS + I, 9
        NEXT
        Y = 8
        GOSUB OptSum
    END IF
    BYPASS$ = "#"
    FOR I = 1 TO Y
        BYPASS$ = BYPASS$ + CHR$(48 + (NVPEEK(NVBYPASS + I) MOD 10))
    NEXT
    ' an options file from PNM carries the signature: then its switches and
    ' call routing decide; before that, the settings at the top
    OPTOK = TRUE
    FOR I = 0 TO 31
        IF I < 16 THEN Y = ASC(MID$(SIG1$, I + 1, 1)) ELSE Y = ASC(MID$(SIG2$, I - 15, 1))
        IF NVPEEK(NVOPT + I) <> Y THEN OPTOK = FALSE
    NEXT
    OOS = OUTOFSTATE
    ASUP = ANSWERSUP
    IF OPTOK THEN
        IF NVPEEK(NVOPT + &H242) AND 4 THEN OOS = 0 ELSE OOS = 1
        IF NVPEEK(NVOPT + &H243) AND 2 THEN ASUP = 1 ELSE ASUP = 0
    END IF
    NVOK = NVPEEK(NVMAGIC) = 69 AND NVPEEK(NVMAGIC + 1) = 66
    ' with a rate file the original takes a number as complete 1 s sooner
    IF NVOK OR RATEFILE THEN
        DWAIT = RATEDWAIT
        OWAIT = RATEDOP
        W950 = RATED950
        WFREE = RATEDFREE
    ELSE
        DWAIT = DIGITWAIT
        OWAIT = OPWAIT
        W950 = EARLY950
        WFREE = EARLYFREE
    END IF
    IF NVOK THEN
        H$ = ""
        FOR I = 18 TO 23
            Y = NVPEEK(NVHEAD + I)
            IF Y >= 48 AND Y <= 57 THEN H$ = H$ + CHR$(Y)
        NEXT
        IF LEN(H$) = 6 THEN
            HOMENPA$ = LEFT$(H$, 3)
            HOMENXX$ = RIGHT$(H$, 3)
        END IF
    END IF
    RETURN

' At power-up, as the original checks its memory: options that fail their
' checksum are replaced by the factory options (alarm 17, bad registers and
' options), a cash box and counters never set up are cleared (alarm 11, call
' counts cleared), and alarm 4 (program running from ROM) is raised at every
' start. (No rate file is alarm 10, bad rates, raised after LoadSettings.)
' The names are Elcotel's, from the LP firmware manual.
CheckMemory:
    IF NVPEEK(NVMEM) <> 67 OR NVPEEK(NVMEM + 1) <> 50 THEN
        FOR J = 0 TO 15
            NVPOKE NVCASH + J, 0
        NEXT
        FOR J = 0 TO 303
            NVPOKE NVCOUNT + J, 0
        NEXT
        FOR J = 0 TO 31
            NVPOKE NVALARM + J, 0
        NEXT
        NVPOKE NVINACT, 0
        NVPOKE NVRECN, 0
        NVPOKE NVRECN + 1, 0
        NVPOKE NVMEM, 67
        NVPOKE NVMEM + 1, 50
        AN = 11
        GOSUB RaiseAlarm
    END IF
    GOSUB OptCount
    IF NVPEEK(NVOPT + &HFFE) <> SL OR NVPEEK(NVOPT + &HFFF) <> SH THEN
        GOSUB FactoryOptions
        AN = 17                 ' bad registers and options
        GOSUB RaiseAlarm
    END IF
    ' no call is being taken: the voice telemetry flag the emulator watches
    ' starts clear (battery RAM may hold anything after a power cut)
    NVPOKE NVEC65, 0
    AN = 4
    GOSUB RaiseAlarm
    RETURN

' The handset alarm (2): each time the phone goes idle after a call, the
' line-energy detector (port 61 bit 6) is sampled 13 times, as the original
' does (CD03); sound throughout two hang-ups in a row raises alarm 2 (a
' handset that doesn't sit in its cradle), and a quiet one clears it.
HandsetCheck:
    NS = 0
    FOR J = 1 TO 13
        IF IN(&H61) AND &H40 THEN NS = NS + 1
        PAUSE 10
    NEXT
    IF NS = 13 THEN
        IF HN < 2 THEN HN = HN + 1
        NVPOKE NVSTATE + 2, HN      ' kept while the phone sleeps
        IF HN >= 2 THEN
            AN = 2
            GOSUB RaiseAlarm
        END IF
    ELSE
        HN = 0
        NVPOKE NVSTATE + 2, 0
        IF NVPEEK(NVALARM + 2) THEN
            NVPOKE NVALARM + 2, 0
            PRINT "HANDSET QUIET AGAIN"
        END IF
    END IF
    RETURN
' The inactivity alarm (8): option CACC is the hours without a completed call
' that raise it (0: off). Each call the phone completes starts the count
' again and clears the alarm (the original's B9F7); the hourly job counts
' it down, and at 0 starts it again and raises alarm 8.
InactRestart:
    Y = NVPEEK(NVOPT + &HACC)
    IF Y = 0 THEN RETURN
    NVPOKE NVINACT, Y
    NVPOKE NVALARM + 8, 0
    RETURN

' The battery check (the stock firmware's CD72), once a second while idle:
' port 40 bit 4 says whether the check may run (active high, or active low
' when bit 6 is set); then bit 7 low is a low battery, alarm 28, and ten good
' readings in a row clear it.
BattCheck:
    B4 = IN(&H40)
    IF B4 AND &H40 THEN BACT = (B4 AND &H10) = 0 ELSE BACT = (B4 AND &H10) <> 0
    IF NOT BACT THEN RETURN
    IF (B4 AND &H80) = 0 THEN
        BOK = 0
        IF (NVPEEK(NVALARM + 28) AND 1) = 0 THEN
            PRINT "BATTERY LOW"
            AN = 28
            GOSUB RaiseAlarm
        END IF
    ELSE
        BOK = BOK + 1
        IF BOK >= 10 THEN
            BOK = 0
            IF NVPEEK(NVALARM + 28) THEN
                NVPOKE NVALARM + 28, 0
                PRINT "BATTERY GOOD AGAIN"
            END IF
        END IF
    END IF
    RETURN

' Once a second while idle: a new hour on the clock chip runs the hourly job.
HourCheck:
    IF TICKS - HCT < 100 THEN RETURN
    HCT = TICKS
    HCDONE = TRUE
    GOSUB BattCheck
    HR = (IN(&H85) AND 3) * 10 + (IN(&H84) AND 15)  ' the hour (24-hour time)
    IF HR = LASTHR THEN RETURN
    IF LASTHR >= 0 THEN
        Y = NVPEEK(NVINACT)
        IF Y > 0 THEN
            Y = Y - 1
            NVPOKE NVINACT, Y
            IF Y = 0 THEN
                GOSUB InactRestart
                PRINT "NO COMPLETED CALL FOR "; NVPEEK(NVOPT + &HACC); " HOURS"
                AN = 8
                GOSUB RaiseAlarm
            END IF
        END IF
    END IF
    LASTHR = HR
    NVPOKE NVSTATE + 1, HR + 1      ' kept while the phone sleeps
    RETURN

' The original's factory options (its table at 9883): all of C000-CFFD
' cleared, then option C240 = 11h, bypass code 99999999, station id 9999,
' password 99999999 (each with its checksum byte), CA1D, CA35, CA95, CA96,
' C0F1, and the call routing at C250. No signature: a new phone.
FactoryOptions:
    PRINT "OPTIONS: FACTORY SETTINGS"
    FOR J = 0 TO &HFFD
        NVPOKE NVOPT + J, 0
    NEXT
    NVPOKE NVOPT + &H240, &H11
    NVPOKE NVBYPASS, 8
    NVPOKE NVID, 4
    NVPOKE NVPW, 8
    FOR J = 1 TO 8
        NVPOKE NVBYPASS + J, 9
        NVPOKE NVPW + J, 9
        IF J <= 4 THEN NVPOKE NVID + J, 9
    NEXT
    NVPOKE NVID + 5, &H28           ' 4 + 9 + 9 + 9 + 9
    NVPOKE NVPW + 9, &H50           ' 8 + 8 x 9
    NVPOKE NVOPT + &HA1D, 5
    NVPOKE NVOPT + &HA35, 5
    NVPOKE NVOPT + &HA95, 2
    NVPOKE NVOPT + &HA96, 4
    NVPOKE NVOPT + &HF1, 2
    ' routing by call type 0-55: 0 = 00, 1 = 10h, 2 = 11h
    R1$ = "0101111111111111101002000000"
    R2$ = "0000001111111111111111111111"
    FOR J = 0 TO 55
        IF J < 28 THEN Y = ASC(MID$(R1$, J + 1, 1)) - 48 ELSE Y = ASC(MID$(R2$, J - 27, 1)) - 48
        IF Y = 1 THEN NVPOKE NVOPT + &H250 + J, &H10
        IF Y = 2 THEN NVPOKE NVOPT + &H250 + J, &H11
    NEXT
    GOSUB OptSum
    RETURN

' The options' checksum: the byte sum of C000-CFFD (0 counts as 1) into SL
' (low byte) and SH; OptSum also stores it at CFFE.
OptCount:
    SL = 0
    SH = 0
    FOR J = 0 TO &HFFD
        SL = SL + NVPEEK(NVOPT + J)
        IF SL > 255 THEN
            SL = SL - 256
            SH = (SH + 1) AND 255
        END IF
    NEXT
    IF SL = 0 AND SH = 0 THEN SL = 1
    RETURN

OptSum:
    GOSUB OptCount
    NVPOKE NVOPT + &HFFE, SL
    NVPOKE NVOPT + &HFFF, SH
    RETURN

' Alarm AN raised (bit 0 of its byte; an alarm already raised stays as it
' is, except 18, as on the original). The technician's code 967 lists them,
' PNM reads them in the status (20 or A0) and 972 clears them.
RaiseAlarm:
    Y = NVPEEK(NVALARM + AN)
    IF (Y AND 1) = 0 OR AN = 18 THEN NVPOKE NVALARM + AN, Y OR 1
    PRINT "ALARM "; AN
    RETURN

' The coins about to be collected, counted in the cash box and the
' totalizer that PNM's status request reads, and in the money total at the
' end of the call counters (all in 5-cent units, as the original keeps them).
CashIn:
    V = CREDIT / 5
    NA = NVCASH
    NB = 2
    GOSUB NvAdd
    NA = NVCASH + 4
    NB = 4
    GOSUB NvAdd
    NA = NVCOUNT + 300
    NB = 4
    GOSUB NvAdd
    ' the cash box over the options' limit (CACA, 5-cent units): alarm 6;
    ' over 3400 units ($170, the original's own limit): alarm 7
    U = NVPEEK(NVCASH) + NVPEEK(NVCASH + 1) * 256
    IF U < 0 THEN U = 32767
    CLIM = NVPEEK(NVOPT + &HACA) + (NVPEEK(NVOPT + &HACB) AND 127) * 256
    IF CLIM > 0 AND U >= CLIM THEN
        AN = 6
        GOSUB RaiseAlarm
    END IF
    IF U >= 3400 THEN
        AN = 7
        GOSUB RaiseAlarm
    END IF
    RETURN

' One more call of type CTYPE placed (the original counts only calls it
' dials: 1 emergency, 4 local, band n + 3 for the rate file's bands, 10 toll
' free, 36 operator).
CountCall:
    GOSUB ReadClock                 ' when it was dialed, for its record
    FOR J = 0 TO 5
        RC(J) = CK(J)
    NEXT
    SECS = 0                        ' and how long it lasts
    LASTT = TICKS
    IF CTYPE < 1 OR CTYPE > 149 THEN RETURN
    V = 1
    NA = NVCOUNT + CTYPE * 2
    NB = 2
    GOSUB NvAdd
    RETURN

' The call just over, as a record for PNM (once a rate file is loaded: the
' original keeps none on a new board). Layout of the original's 64 bytes:
'   0-11 FF   12-19 the number dialed, two digits a byte, F after the last
'   20-23 month, day, hour, minute it was dialed (BCD)   25-26 seconds long
'   27-28 money taken (5-cent units)   29 call type   30 2 paid, 1 free
'   39-44 FF   46 year (BCD)   47-56 FF (dial-around)   the rest 0
' The length is counted as the original counts it: from the end of dialing,
' less 5 seconds for a paid call and 1 for a free one (measured on calls of
' different lengths). Bytes 32-33 are 08 10 and byte 34 41 (paid) or 04
' (free) in all the original's records; bytes 24 and 31 vary and their
' meaning isn't known, so they're left at 0.
SaveRecord:
    GOSUB InactRestart              ' a completed call
    IF NOT NVOK THEN RETURN
    RN = NVPEEK(NVRECN)
    IF RN >= 32 THEN RETURN         ' full until PNM collects them
    P0 = NVREC + RN * 64
    FOR J = 0 TO 63
        Y = 0
        IF J <= 11 OR (J >= 39 AND J <= 44) OR (J >= 47 AND J <= 56) THEN Y = 255
        NVPOKE P0 + J, Y
    NEXT
    FOR J = 0 TO 7
        K = 2 * J + 1
        GOSUB Nibble
        HI = Y
        K = 2 * J + 2
        GOSUB Nibble
        NVPOKE P0 + 12 + J, HI * 16 + Y
    NEXT
    NVPOKE P0 + 20, RC(4)
    NVPOKE P0 + 21, RC(3)
    NVPOKE P0 + 22, RC(1)
    NVPOKE P0 + 23, RC(0)
    IF KIND = 4 THEN DUR = SECS - 5 ELSE DUR = SECS - 1
    IF DUR < 0 THEN DUR = 0
    NVPOKE P0 + 25, DUR MOD 256
    NVPOKE P0 + 26, DUR / 256
    NVPOKE P0 + 32, 8
    NVPOKE P0 + 33, 16
    IF KIND = 4 THEN NVPOKE P0 + 34, &H41 ELSE NVPOKE P0 + 34, 4
    NVPOKE P0 + 27, PU MOD 256
    NVPOKE P0 + 28, PU / 256
    NVPOKE P0 + 29, CTYPE
    IF KIND = 4 THEN NVPOKE P0 + 30, 2 ELSE NVPOKE P0 + 30, 1
    NVPOKE P0 + 46, RC(5)
    NVPOKE NVRECN, RN + 1
    PRINT "CALL RECORD "; RN + 1; " KEPT FOR PNM"
    RETURN

' Character K of N$ as a record nibble: 0-9, * = B, # = C, F past the end.
Nibble:
    Y = 15
    IF K > LEN(N$) THEN RETURN
    Y = ASC(MID$(N$, K, 1))
    IF Y >= 48 AND Y <= 57 THEN
        Y = Y - 48
    ELSEIF Y = 42 THEN
        Y = 11
    ELSEIF Y = 35 THEN
        Y = 12
    ELSE
        Y = 15
    END IF
    RETURN

' ---- the clock (OKI MSM6242 on ports 80-8F: one BCD digit a register) ----

' Set it from PNM's logon: minute, hour, weekday (Sunday = 1), day, month,
' year, BCD, in PD(8) to PD(13). The original sets its clock the same way.
SetClock:
    OUT &H8D, 1             ' hold the count while writing
    OUT &H8F, 4             ' 24-hour time
    OUT &H80, 0             ' seconds: 00
    OUT &H81, 0
    OUT &H82, PD(8) AND 15
    OUT &H83, PD(8) / 16
    OUT &H84, PD(9) AND 15
    OUT &H85, PD(9) / 16
    OUT &H8B, PD(13) / 16   ' year, month, then day, so no step is out of range
    OUT &H8A, PD(13) AND 15
    OUT &H89, PD(12) / 16
    OUT &H88, PD(12) AND 15
    OUT &H87, PD(11) / 16
    OUT &H86, PD(11) AND 15
    OUT &H8C, (PD(10) + 6) MOD 7   ' the chip counts weekdays from 0 = Sunday
    OUT &H8D, 0
    RETURN

' Read it into CK(0) to CK(5) as PNM wants it: minute, hour, weekday
' (Sunday = 1), day, month, year, BCD.
ReadClock:
    OUT &H8D, 1
    CK(0) = (IN(&H83) AND 7) * 16 + (IN(&H82) AND 15)
    CK(1) = (IN(&H85) AND 3) * 16 + (IN(&H84) AND 15)
    CK(2) = (IN(&H8C) AND 7) + 1
    CK(3) = (IN(&H87) AND 3) * 16 + (IN(&H86) AND 15)
    CK(4) = (IN(&H89) AND 1) * 16 + (IN(&H88) AND 15)
    CK(5) = (IN(&H8B) AND 15) * 16 + (IN(&H8A) AND 15)
    OUT &H8D, 0
    RETURN

' Add V (0-32767) to the NB-byte number at NA (lowest byte first).
NvAdd:
    CY = V
    FOR IX = 0 TO NB - 1
        X = NVPEEK(NA + IX) + CY MOD 256
        CY = CY / 256 + X / 256
        NVPOKE NA + IX, X MOD 256
    NEXT
    RETURN

' ---- remote programming ---------------------------------------------------
' What PNM Plus says and the phone answers (bytes in hex), as the stock
' firmware does it (checked against the original in the emulator):
'   logon      02 <station id> 03       -> 07
'   password   02 90 03 -> 06, then a frame (ANI, clock, password) -> 06 / 15
'   download   02 A3 03 -> 06, then a frame -> 06 (15: send it again); the
'              first frame is the rate file's 52-byte header, the next ones
'              its packed body (00 nn = nn zeros) until 00 00
'   store      02 29 03 -> 06 0B (0C: no whole rate file to store)
'   reload     02 08 03 -> 06           hang up   02 01 03
'   versions   02 13 03 -> 06 + frame   status    02 20 03 -> 06 + frame
'   clock      02 09 03 -> 06 + frame
'   call records 02 0D 03 -> 06 + a 64-byte header (0F on a new board), then
'              02 0E 03 -> 06 + records (64 bytes each), 0F when all are sent
'   counters   02 21 03 -> 06 + a 304-byte frame (2 bytes per call type, then
'              the money taken, 4 bytes)
'   The clock is set from the time PNM sends with its password.
'   anything else -> 18 (unknown command)
' A frame is: length (2 bytes, low first), the data, the sum of the data.

Remote:
    PRINT "RINGING: THE MODEM ANSWERS (REMOTE PROGRAMMING)"
    MODEMON
    LOGON = 0               ' 1: station id accepted, 2: password too
    HEADNEXT = TRUE         ' the next download frame is a rate file's header
    QUIT = FALSE
    T0 = TICKS
    DO                      ' the calling modem's carrier, within 30 s
        IF CARRIER THEN EXIT DO
        IF OFFHOOK OR TICKS - T0 > 3000 THEN QUIT = TRUE
        IF QUIT THEN EXIT DO
    LOOP
    IF NOT QUIT THEN PRINT "PNM: MODEMS CONNECTED"
    ' no modem called: with option C240 bit 4 (on in the factory options) the
    ' original stays on the line for remote voice telemetry (routine 9D40)
    IF QUIT AND ONHOOK AND (NVPEEK(NVOPT + &H240) AND &H10) THEN GOSUB VoiceTele
    CT = TICKS
    IDLE0 = TICKS
    DO WHILE NOT QUIT
        IF OFFHOOK THEN EXIT DO
        IF CARRIER THEN CT = TICKS
        IF TICKS - CT > 200 THEN EXIT DO        ' the caller has gone
        IF TICKS - IDLE0 > 6000 THEN EXIT DO    ' a minute without a command
        BYTE = MODEMIN
        IF BYTE = 2 THEN
            IF LOGON = 0 THEN N = IDN ELSE N = 1
            GOSUB ReadCommand
            IF CN >= 0 THEN GOSUB Command
        END IF
    LOOP
    PAUSE 100               ' the last reply goes out first
    MODEMOFF
    PRINT "PNM: CALL OVER"
    GOSUB LoadSettings
    RETURN

' Remote voice telemetry: the caller has a touch-tone phone, not a modem. As
' the original does, the modem leaves the line but the call is held (aux
' relays, port A2 = 3), the flag in EC65 bit 4 is set, and the phone waits for
' # and the bypass code from the line's tones; then the technician's codes
' work as at the phone itself, spoken down the line. A report is said three
' times at most, and the phone hangs up when the caller stops keying.
VoiceTele:
    PRINT "NO MODEM: REMOTE VOICE TELEMETRY"
    NVPOKE NVEC65, &H51
    MODEMOFF
    OUT &HA2, 3
    VT = TRUE
    CLEARKEYS
    PRE$ = ""
    GOSUB GetNumber
    IF N$ <> "" AND N$ = BYPASS$ THEN
        TELEQUIET = FALSE
        GOSUB Telemetry
    ELSEIF N$ <> "" THEN
        PRINT "REMOTE VOICE TELEMETRY: WRONG CODE"
    END IF
    VT = FALSE
    OUT &HA2, 0
    NVPOKE NVEC65, 0
    PRINT "REMOTE VOICE TELEMETRY OVER"
    RETURN

' After an STX (02): N bytes into CB(), then the ETX (03). CN = -1 if not.
ReadCommand:
    CN = 0
    FOR J = 1 TO N
        GOSUB GetByte
        IF BYTE < 0 THEN
            CN = -1
            RETURN
        END IF
        IF CN < 16 THEN CB(CN) = BYTE
        CN = CN + 1
    NEXT
    GOSUB GetByte
    IF BYTE <> 3 THEN CN = -1
    RETURN

' The next byte from the modem into BYTE, waiting up to 10 s (-1: none).
GetByte:
    T1 = TICKS
    DO
        BYTE = MODEMIN
        IF BYTE >= 0 THEN RETURN
        IF TICKS - T1 > 1000 THEN RETURN
    LOOP

Command:
    IDLE0 = TICKS
    IF LOGON = 0 THEN
        ' the station id, as digits (9999 until PNM sets one)
        OK = TRUE
        FOR J = 0 TO IDN - 1
            IF IDDEF THEN Y = 9 ELSE Y = NVPEEK(NVID + 1 + J)
            IF CB(J) <> Y THEN OK = FALSE
        NEXT
        IF OK THEN
            MODEMOUT 7
            LOGON = 1
            PRINT "PNM: STATION ID ACCEPTED"
        END IF
        RETURN
    END IF
    C = CB(0)
    IF C = &H90 THEN
        MODEMOUT 6
        GOSUB ReadPassword
        RETURN
    END IF
    IF LOGON < 2 THEN
        MODEMOUT &H15           ' nothing else before the password
        RETURN
    END IF
    IF C = &HA3 THEN
        MODEMOUT 6
        GOSUB ReadDownload
    ELSEIF C = &H29 THEN
        MODEMOUT 6
        GOSUB LoadSettings
        IF NVOK THEN
            PRINT "PNM: SETTINGS STORED"
            MODEMOUT &H0B       ' battery RAM is where they're kept
        ELSE
            MODEMOUT &H0C
        END IF
    ELSEIF C = 8 THEN
        ' reload what was stored: the original takes option C242 from CAB8
        ' again, and raises alarm 5 (settings reloaded); with nothing stored
        ' (no whole rate file) it answers 19
        IF NOT NVOK THEN
            MODEMOUT &H19
            RETURN
        END IF
        MODEMOUT 6
        IF OPTOK THEN
            NVPOKE NVOPT + &H242, NVPEEK(NVOPT + &HAB8)
            GOSUB OptSum
        END IF
        GOSUB LoadSettings
        AN = 5
        GOSUB RaiseAlarm
    ELSEIF C = &H22 THEN
        ' the options C040-C23F, each byte coded as PNM codes them
        MODEMOUT 6
        MODEMOUT 0
        MODEMOUT 2
        S = 0
        FOR J = 0 TO 511
            X = NVPEEK(NVOPT + &H40 + J)
            GOSUB Encode
            MODEMOUT X
            S = (S + X) AND 255
        NEXT
        MODEMOUT S
    ELSEIF C = &HA2 THEN
        ' new options C040-C23F (station id, password, bypass code, payphone
        ' number...): 512 coded bytes
        MODEMOUT 6
        GOSUB ReadOptions
    ELSEIF C = 1 THEN
        MODEMOUT 6
        PRINT "PNM: HANG UP"
        QUIT = TRUE
    ELSEIF C = &H13 THEN
        ' versions, 16 bytes as the original sends them: program 05.04.04,
        ' the serial number (10 BCD digits, 0 here), the program's letter (the
        ' original's is a space; "B" marks this rewrite), the ROM chip's
        ' version 05.04.04 and letter, the model code (0), one more 0
        FOR J = 0 TO 15
            FD(J) = 0
        NEXT
        FD(0) = 5
        FD(1) = 4
        FD(2) = 4
        FD(8) = 66
        FD(9) = 5
        FD(10) = 4
        FD(11) = 4
        FD(12) = 32
        FN = 16
        GOSUB SendFrame
    ELSEIF C = &H20 OR C = &HA0 THEN
        ' status: cash box, last collection, the 32 alarms, the clock,
        ' other amount, totalizer. A0 first takes the alarms as reported, as
        ' the original's table at 6ACA says for alarms 1-30: P stays raised,
        ' marked reported (03); C is forgotten. It also zeroes the last
        ' collection.
        IF C = &HA0 THEN
            GOSUB AlarmsTold
            NVPOKE NVCASH + 2, 0
            NVPOKE NVCASH + 3, 0
        END IF
        GOSUB SendStatus
    ELSEIF C = 9 THEN
        ' the clock
        GOSUB ReadClock
        FOR J = 0 TO 5
            FD(J) = CK(J)
        NEXT
        FN = 6
        GOSUB SendFrame
    ELSEIF C = &H21 THEN
        ' the call counters: 150 counts by call type, then the money taken
        MODEMOUT 6
        MODEMOUT 304 MOD 256
        MODEMOUT 304 / 256
        S = 0
        FOR J = 0 TO 303
            Y = NVPEEK(NVCOUNT + J)
            MODEMOUT Y
            S = (S + Y) AND 255
        NEXT
        MODEMOUT S
    ELSEIF C = &H0D THEN
        ' call records, the header: as the original sends it once it has a
        ' rate file (a new board answers 0F): 05 01 07 (meaning unknown), the
        ' payphone number's last 7 digits, the program 05 04 04, the station
        ' id two digits a byte, FF, "LP"
        IF NOT NVOK THEN
            MODEMOUT &H0F
        ELSE
            FOR J = 0 TO 63
                FD(J) = 0
                IF J >= 22 THEN FD(J) = 255
            NEXT
            FD(0) = 5
            FD(1) = 1
            FD(2) = 7
            FOR J = 0 TO 6
                FD(3 + J) = NVPEEK(NVNUM + 3 + J)
            NEXT
            FD(10) = 5
            FD(11) = 4
            FD(12) = 4
            FOR J = 0 TO IDN - 1
                Y = NVPEEK(NVID + 1 + J) AND 15
                IF J MOD 2 = 0 THEN FD(22 + J / 2) = Y * 16 + 15 ELSE FD(22 + J / 2) = (FD(22 + J / 2) AND 240) + Y
            NEXT
            FD(62) = 76
            FD(63) = 80
            FN = 64
            GOSUB SendFrame
            NVPOKE NVRECN + 1, 0    ' the records go from the first
        END IF
    ELSEIF C = &H0E THEN
        ' call records, up to 8 a frame; 0F once all are sent, and then
        ' they're forgotten (PNM has them)
        RN = NVPEEK(NVRECN)
        RS = NVPEEK(NVRECN + 1)
        IF RS >= RN THEN
            MODEMOUT &H0F
            IF RN > 0 THEN PRINT "PNM: "; RN; " CALL RECORDS COLLECTED"
            NVPOKE NVRECN, 0
            NVPOKE NVRECN + 1, 0
        ELSE
            K = RN - RS
            IF K > 8 THEN K = 8
            FN = K * 64
            MODEMOUT 6
            MODEMOUT FN MOD 256
            MODEMOUT FN / 256
            S = 0
            P0 = NVREC + RS * 64
            FOR J = 0 TO FN - 1
                Y = NVPEEK(P0 + J)
                MODEMOUT Y
                S = (S + Y) AND 255
            NEXT
            MODEMOUT S
            NVPOKE NVRECN + 1, RS + K
        END IF
    ELSEIF C = &H2B OR C = &H91 OR C = &H89 THEN
        ' 2B: set the cash box (2 bytes, 5-cent units); 91: set the totalizer
        ' (4 bytes); 89: a frame the original accepts (what it does with it
        ' isn't known: here it is ignored)
        MODEMOUT 6
        GOSUB ReadSmall
        IF NOT FOK THEN RETURN
        IF C = &H2B AND FL >= 2 THEN
            NVPOKE NVCASH, FD(0)
            NVPOKE NVCASH + 1, FD(1)
            PRINT "PNM: CASH BOX SET TO "; (FD(0) + FD(1) * 256) * 5; " CENTS"
        ELSEIF C = &H91 AND FL >= 4 THEN
            FOR J = 0 TO 3
                NVPOKE NVCASH + 4 + J, FD(J)
                NVPOKE NVCOUNT + 300 + J, FD(J)
            NEXT
            PRINT "PNM: TOTALIZER SET"
        END IF
        MODEMOUT 6
    ELSEIF C = &H27 THEN
        ' clear the cash box, the last collection and the call counters (not
        ' the totalizer); the alarms are taken as reported, as with A0
        FOR J = 0 TO 3
            NVPOKE NVCASH + J, 0
        NEXT
        FOR J = 0 TO 299
            NVPOKE NVCOUNT + J, 0
        NEXT
        GOSUB AlarmsTold
        PRINT "PNM: CASH BOX AND COUNTERS CLEARED"
        MODEMOUT 6
    ELSEIF C = &H28 THEN
        ' clear every alarm, then the status
        FOR J = 0 TO 31
            NVPOKE NVALARM + J, 0
        NEXT
        PRINT "PNM: ALARMS CLEARED"
        GOSUB SendStatus
    ELSEIF C = &H24 THEN
        MODEMOUT &H0F           ' nothing of that kind to send
    ELSEIF C = &H26 THEN
        MODEMOUT 6              ' store: the settings are in battery RAM already
    ELSE
        PRINT "PNM: COMMAND "; C; " NOT KNOWN"
        MODEMOUT &H18
    END IF
    RETURN

' The status: cash box, last collection, the 32 alarms, the clock, other
' amount, totalizer.
SendStatus:
    FOR J = 0 TO 47
        FD(J) = 0
    NEXT
    FOR J = 0 TO 3
        FD(J) = NVPEEK(NVCASH + J)
    NEXT
    FOR J = 0 TO 31
        FD(4 + J) = NVPEEK(NVALARM + J)
    NEXT
    GOSUB ReadClock
    FOR J = 0 TO 5
        FD(36 + J) = CK(J)
    NEXT
    FOR J = 0 TO 3
        FD(44 + J) = NVPEEK(NVCASH + 4 + J)
    NEXT
    FN = 48
    GOSUB SendFrame
    RETURN

' A short frame (up to 64 bytes) into FD(), its length in FL; FOK false (and
' 15 sent) when it doesn't come or its sum is wrong.
ReadSmall:
    FOK = FALSE
    GOSUB FrameHead
    IF FL < 0 THEN RETURN
    S = 0
    FOR J = 0 TO FL - 1
        GOSUB GetByte
        IF BYTE < 0 THEN RETURN
        IF J <= 63 THEN FD(J) = BYTE
        S = (S + BYTE) AND 255
    NEXT
    GOSUB GetByte
    IF BYTE <> S THEN
        MODEMOUT &H15
        RETURN
    END IF
    FOK = TRUE
    RETURN

' The alarms taken as reported to PNM, as the original's table at 6ACA says
' for alarms 1-30: P stays raised, marked reported (03); C is forgotten.
AlarmsTold:
    AM$ = "CPCPCPPPPPCCCPPPPCCPPCCCCCPPCC"
    FOR J = 1 TO 30
        IF NVPEEK(NVALARM + J) THEN
            IF MID$(AM$, J, 1) = "P" THEN NVPOKE NVALARM + J, 3 ELSE NVPOKE NVALARM + J, 0
        END IF
    NEXT
    RETURN

' Frame length into FL (-1 if it doesn't come).
FrameHead:
    GOSUB GetByte
    FL = BYTE
    IF BYTE < 0 THEN RETURN
    GOSUB GetByte
    IF BYTE < 0 THEN
        FL = -1
        RETURN
    END IF
    FL = FL + BYTE * 256
    RETURN

' The password frame: ANI (7 digits), 01, the clock (6, BCD), then the
' password coded as PNM codes it (each byte inverted and rotated right by
' one): its length, 8 characters, their sum.
ReadPassword:
    GOSUB FrameHead
    IF FL < 0 THEN RETURN
    S = 0
    FOR J = 0 TO FL - 1
        GOSUB GetByte
        IF BYTE < 0 THEN RETURN
        IF J <= 31 THEN PD(J) = BYTE
        S = (S + BYTE) AND 255
    NEXT
    GOSUB GetByte
    OK = BYTE = S AND FL = 24
    IF OK THEN
        X = PD(14)
        GOSUB Uncode
        PL = X
        SN = NVPEEK(NVPW)
        IF SN < 1 OR SN > 8 THEN SN = 8   ' 99999999 until PNM sets one
        IF PL <> SN THEN OK = FALSE
        FOR J = 0 TO 7
            X = PD(15 + J)
            GOSUB Uncode
            IF J < SN THEN
                IF NVPEEK(NVPW) < 1 OR NVPEEK(NVPW) > 8 THEN Y = 57 ELSE Y = NVPEEK(NVPW + 1 + J)
                ' kept as characters, or as digits (the factory options)
                IF X <> Y AND X <> Y + 48 THEN OK = FALSE
            END IF
        NEXT
    END IF
    IF NOT OK THEN
        PRINT "PNM: WRONG PASSWORD"
        MODEMOUT &H15
        RETURN
    END IF
    MODEMOUT 6
    LOGON = 2
    PRINT "PNM: LOGGED ON"
    ' the payphone number PNM has on file (last 7 digits), and the time
    OK = TRUE
    FOR J = 0 TO 6
        IF PD(J) > 9 THEN OK = FALSE
    NEXT
    IF OK THEN
        FOR J = 0 TO 6
            NVPOKE NVNUM + 3 + J, PD(J)
        NEXT
        GOSUB OptSum
    END IF
    ' bit 0 of the flags byte after the number: set the clock from PNM's time
    IF PD(7) AND 1 THEN GOSUB SetClock
    RETURN

' PNM's byte coding undone: X = 255 - (X rotated left by one).
Uncode:
    X = 255 - ((X * 2) AND 255 OR X / 128)
    RETURN

' A download frame: the rate file's header first, then pieces of its body,
' unpacked into battery RAM as they come (00 nn = nn zeros, 00 00 = the end).
ReadDownload:
    GOSUB FrameHead
    IF FL < 0 THEN RETURN
    S = 0
    IF HEADNEXT THEN
        FOR J = 0 TO FL - 1
            GOSUB GetByte
            IF BYTE < 0 THEN RETURN
            IF J <= 63 THEN FD(J) = BYTE
            S = (S + BYTE) AND 255
        NEXT
        GOSUB GetByte
        IF BYTE <> S OR FL < 6 THEN
            MODEMOUT &H15
            RETURN
        END IF
        ' what is coming, from the header as the original reads it: 06 a
        ' rate file; type 3 with 20h an options file (an image of C000-CFFF),
        ' with 30h the dialing patterns (B400-BFFF)
        IF FD(0) = 6 THEN
            FKIND = 1
            FOR J = 0 TO 51
                IF J < FL THEN NVPOKE NVHEAD + J, FD(J)
            NEXT
            NVPOKE NVMAGIC, 0   ' the old rates stop counting until the end
            NVPOKE NVMAGIC + 1, 0
            WP = RB
            WLIM = &H6000
            PRINT "PNM: RATE FILE COMING"
        ELSEIF FD(2) = 3 AND FD(1) = &H20 THEN
            FKIND = 2
            WP = NVOPT
            WLIM = NVOPT + &H1000
            PRINT "PNM: OPTIONS COMING"
        ELSEIF FD(2) = 3 AND FD(1) = &H35 THEN
            FKIND = 4
            WP = &HA0E              ' the speed dials, BA0E-BD5F
            WLIM = &HD60
            PRINT "PNM: SPEED DIALS COMING"
        ELSEIF FD(2) = 3 AND FD(1) = &H30 THEN
            FKIND = 3
            WP = &H400
            WLIM = &H1000
            PRINT "PNM: DIALING PATTERNS COMING"
        ELSE
            PRINT "PNM: A FILE OF A KIND NOT KNOWN"
            MODEMOUT &H1B
            RETURN
        END IF
        HEADNEXT = FALSE
        WSTART = WP
        ZS = FALSE
        FIN = FALSE
        MODEMOUT 6
        RETURN
    END IF
    BWP = WP                    ' to start again if the frame is damaged
    BZS = ZS
    BFIN = FIN
    FOR J = 1 TO FL
        GOSUB GetByte
        IF BYTE < 0 THEN EXIT FOR
        S = (S + BYTE) AND 255
        IF NOT FIN THEN
            IF ZS THEN
                ZS = FALSE
                IF BYTE = 0 THEN
                    FIN = TRUE
                ELSE
                    FOR Z = 1 TO BYTE
                        IF WP < WLIM THEN NVPOKE WP, 0
                        WP = WP + 1
                    NEXT
                END IF
            ELSEIF BYTE = 0 THEN
                ZS = TRUE
            ELSE
                IF WP < WLIM THEN NVPOKE WP, BYTE
                WP = WP + 1
            END IF
        END IF
    NEXT
    IF BYTE >= 0 THEN GOSUB GetByte
    IF BYTE <> S OR WP > WLIM THEN
        WP = BWP
        ZS = BZS
        FIN = BFIN
        MODEMOUT &H15
        RETURN
    END IF
    MODEMOUT 6
    IF NOT FIN THEN RETURN
    HEADNEXT = TRUE
    IF FKIND = 1 THEN
        ' the whole file is in: mark it, and price calls with it from now on
        NVPOKE NVMAGIC + 2, (WP - RB) MOD 256
        NVPOKE NVMAGIC + 3, (WP - RB) / 256
        NVPOKE NVMAGIC, 69
        NVPOKE NVMAGIC + 1, 66
        GOSUB LoadSettings
        PRINT "PNM: RATE FILE "; HOMENPA$; HOMENXX$; " STORED ("; WP - RB; " BYTES)"
    ELSEIF FKIND = 2 THEN
        ' the options are in use at once, as on the original
        GOSUB OptSum
        GOSUB LoadSettings
        PRINT "PNM: OPTIONS STORED ("; WP - WSTART; " BYTES)"
        GOSUB ShowOptions
    ELSEIF FKIND = 4 THEN
        PRINT "PNM: SPEED DIALS STORED ("; WP - WSTART; " BYTES)"
    ELSE
        PRINT "PNM: DIALING PATTERNS STORED ("; WP - WSTART; " BYTES)"
    END IF
    RETURN

' Command A2: the options C040-C23F, 512 bytes coded as PNM codes them,
' kept aside until the frame's sum is right.
ReadOptions:
    GOSUB FrameHead
    IF FL < 0 THEN RETURN
    S = 0
    FOR J = 0 TO FL - 1
        GOSUB GetByte
        IF BYTE < 0 THEN RETURN
        S = (S + BYTE) AND 255
        X = BYTE
        GOSUB Uncode
        IF J < 512 THEN NVPOKE NVSCR + J, X
    NEXT
    GOSUB GetByte
    IF BYTE <> S OR FL <> 512 THEN
        MODEMOUT &H15
        RETURN
    END IF
    FOR J = 0 TO 511
        NVPOKE NVOPT + &H40 + J, NVPEEK(NVSCR + J)
    NEXT
    GOSUB OptSum
    GOSUB LoadSettings
    MODEMOUT 6
    PRINT "PNM: OPTIONS C040-C23F STORED"
    GOSUB ShowOptions
    RETURN

' What the options say, in the log.
ShowOptions:
    PRINT "OPTIONS: BYPASS "; BYPASS$; ", OUT OF STATE "; OOS; ", ANSWER SUPERVISION "; ASUP;
    IF OPTOK THEN PRINT ", ROUTING FROM THE OPTIONS" ELSE PRINT ", NOT SIGNED (NEW-PHONE ROUTING)"
    RETURN

' PNM's byte coding: X inverted and rotated right by one.
Encode:
    X = 255 - X
    X = X / 2 + (X AND 1) * 128
    RETURN

' Reply 06 and a frame of FD(0..FN-1).
SendFrame:
    MODEMOUT 6
    MODEMOUT FN MOD 256
    MODEMOUT FN / 256
    S = 0
    FOR J = 0 TO FN - 1
        MODEMOUT FD(J)
        S = (S + FD(J)) AND 255
    NEXT
    MODEMOUT S
    RETURN

' ---- telemetry: the technician's codes -------------------------------------
' Off hook, # and the bypass code (99999999 on a new phone) answer "thank
' you", then each 3-digit code is said back with its value, again every
' 5 seconds until another key. Worked out by trying the codes on the
' original:
'   404  the payphone number          800  the cash box (dollars, cents)
'   801  the money taken (5-cent units, said in two halves)
'   967  54, the payphone number, then each alarm (this version keeps none)
'   986  1 (meaning not known)   any other 3 digits: said back, then 0
'   962  empties the cash box, "thank you"    972  "thank you" (alarms)
'   965  pulses the coin relay to refund      966  ... to collect
'   963  back to dialing a number
'   not 3 digits: "please hang up..." again every 5 s
' TELEXIT is true after 963, false when the handset went down.

Telemetry:
    PRINT "TELEMETRY: TECHNICIAN CODES"
    SAYSTOP = 32767
    TELE = TRUE                     ' a key stops what is being said (Say1)
    TK = 0
    GOSUB TeleCodes
    TELE = FALSE
    RETURN

TeleCodes:
    IF NOT TELEQUIET THEN
        PN = 4
        GOSUB Pauses
        P = 38: GOSUB Say1
    END IF
    TELEXIT = FALSE
    ' no key soon after "thank you": the original takes it as a number that
    ' isn't one, and goes back to taking a number
    T5 = TICKS
    DO WHILE TK = 0 AND TICKS - T5 < TELEWAIT AND (OFFHOOK OR VT)
        TK = KEY
    LOOP
    IF ONHOOK AND NOT VT THEN RETURN
    IF TK = 0 THEN
        PRINT "TELEMETRY: NO CODE"
        P = 30: GOSUB Say1
        P = 41: GOSUB Say1
        P = 42: GOSUB Say1
        PN = 3
        GOSUB Pauses
        P = 38: GOSUB Say1
        TELEXIT = TRUE
        RETURN
    END IF
    DO
        IF TK THEN PRE$ = CHR$(TK)
        TK = 0
        GOSUB GetNumber
        IF N$ = "" THEN RETURN
        TC$ = N$
        PRINT "TELEMETRY CODE "; TC$
        IF TC$ = "963" THEN
            TELEXIT = TRUE
            RETURN
        END IF
        IF TC$ = "962" THEN
            NVPOKE NVCASH, 0
            NVPOKE NVCASH + 1, 0
            P = 30: GOSUB Say1
            P = 38: GOSUB Say1
        ELSEIF TC$ = "972" THEN
            FOR J = 0 TO 31
                NVPOKE NVALARM + J, 0
            NEXT
            PRINT "ALARMS CLEARED"
            P = 30: GOSUB Say1
            P = 38: GOSUB Say1
        ELSEIF TC$ = "965" THEN
            REFUND
        ELSEIF TC$ = "966" THEN
            COLLECT
        ELSE
            ' a report, said again 2.6 s after it ends until another key
            RP = 0
            DO
                GOSUB TeleReport
                RP = RP + 1
                IF VT AND RP >= 3 AND TK = 0 THEN RETURN  ' nobody keying any more
                T5 = TICKS
                DO WHILE TK = 0 AND TICKS - T5 < TELEGAP AND (OFFHOOK OR VT)
                    TK = KEY
                LOOP
                IF ONHOOK AND NOT VT THEN RETURN
                IF TK THEN EXIT DO
            LOOP
        END IF
    LOOP

TeleReport:
    IF TC$ = "986" THEN
        P = 30: GOSUB Say1
        P = 1: GOSUB Say1
        PN = 4
        GOSUB Pauses
        RETURN
    END IF
    OK = (LEN(TC$) = 3)
    FOR J = 1 TO LEN(TC$)
        Y = ASC(MID$(TC$, J, 1))
        IF Y < 48 OR Y > 57 THEN OK = FALSE
    NEXT
    IF NOT OK THEN
        P = 30: GOSUB Say1
        P = 41: GOSUB Say1
        P = 42: GOSUB Say1
        PN = 3
        GOSUB Pauses
        P = 38: GOSUB Say1
        RETURN
    END IF
    IF TC$ = "967" THEN
        PN = 5
        GOSUB Pauses
        P = 54: GOSUB Say1
        PN = 2
        GOSUB Pauses
        ' all ten digits as they're kept, then each alarm raised: 50, a
        ' pause, its number, a pause
        FOR J = 0 TO 9
            P = NVPEEK(NVNUM + J) MOD 10: GOSUB Say1
            P = 30: GOSUB Say1
            P = 30: GOSUB Say1
        NEXT
        PN = 7
        GOSUB Pauses
        AK = 0
        FOR AJ = 0 TO 31
            IF NVPEEK(NVALARM + AJ) AND 1 THEN AK = AK + 1
        NEXT
        IF AK = 0 THEN
            ' none: "0", then 50
            P = 0: GOSUB Say1
            P = 50: GOSUB Say1
            PN = 2
            GOSUB Pauses
            RETURN
        END IF
        P = 30: GOSUB Say1
        FOR AJ = 0 TO 31
            IF NVPEEK(NVALARM + AJ) AND 1 THEN
                P = 50: GOSUB Say1
                P = 30: GOSUB Say1
                X = AJ
                GOSUB SayNumber
                P = 30: GOSUB Say1
            END IF
        NEXT
        RETURN
    END IF
    ' the code said back: its first digit, then the other two as a number
    P = 30: GOSUB Say1
    P = VAL(LEFT$(TC$, 1)): GOSUB Say1
    X = VAL(RIGHT$(TC$, 2))
    IF X < 10 THEN
        P = 0: GOSUB Say1
        P = X: GOSUB Say1
    ELSE
        GOSUB SayNumber
    END IF
    IF TC$ = "404" THEN
        PN = 4
        GOSUB Pauses
        GOSUB SayPhoneNumber
    ELSEIF TC$ = "800" THEN
        PN = 4
        GOSUB Pauses
        A = (NVPEEK(NVCASH) + NVPEEK(NVCASH + 1) * 256) * 5
        X = A / 100
        GOSUB SayBig
        P = 32: GOSUB Say1
        IF A MOD 100 > 0 THEN
            X = A MOD 100
            GOSUB SayNumber
            P = 34: GOSUB Say1
        END IF
        PN = 3
        GOSUB Pauses
    ELSEIF TC$ = "801" THEN
        PN = 5
        GOSUB Pauses
        U = NVPEEK(NVCASH + 4) + (NVPEEK(NVCASH + 5) AND 127) * 256
        X = U / 100
        GOSUB SayBig
        PN = 2
        GOSUB Pauses
        X = U MOD 100
        GOSUB SayNumber
        PN = 5
        GOSUB Pauses
    ELSE
        PN = 5
        GOSUB Pauses
        P = 0: GOSUB Say1
        PN = 3
        GOSUB Pauses
    END IF
    RETURN

' The payphone number's digits, each with a pause ("0" when there's none).
' Leading zeros are an unset area code (no area code or exchange starts 0).
SayPhoneNumber:
    SPOKE = FALSE
    FOR J = 0 TO 9
        Y = NVPEEK(NVNUM + J)
        IF Y <= 9 AND (Y > 0 OR SPOKE) THEN
            P = Y: GOSUB Say1
            P = 30: GOSUB Say1
            P = 30: GOSUB Say1
            SPOKE = TRUE
        END IF
    NEXT
    IF SPOKE THEN
        PN = 3
    ELSE
        P = 0: GOSUB Say1
        PN = 4
    END IF
    GOSUB Pauses
    RETURN

' X spoken, digit by digit from 100 on.
SayBig:
    IF X < 100 THEN
        GOSUB SayNumber
        RETURN
    END IF
    H$ = STR$(X)
    FOR J = 1 TO LEN(H$)
        Y = ASC(MID$(H$, J, 1)) - 48
        P = Y
        IF Y >= 0 AND Y <= 9 THEN GOSUB Say1
    NEXT
    RETURN

' PN short pauses (prompt 30).
Pauses:
    FOR IP = 1 TO PN
        P = 30: GOSUB Say1
    NEXT
    RETURN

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
' Remote programming: like the original, the phone answers a call with its
' modem on the second ring while the handset is down, and PNM Plus (or
' Elcotel Manager, or the emulator's Rate file tab) can log on with the
' station id and password, download a rate file, read the versions, status,
' clock, call counters and call records, store and reload, and hang up (see
' "Remote programming" at the end). Downloaded rates are kept in battery RAM
' and price the calls from then on, exactly as the original reads them; the
' board's clock is set from PNM's logon. What the stock firmware also does
' but this doesn't (telemetry, option downloads...) is listed in
' docs/elcotel.md.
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
HOMENPA$ = "517"    ' the phone's area code and exchange: calls to its own
HOMENXX$ = "299"    ' exchange are local (rate band 1)

' timings measured on the original, in hundredths of a second
DIGITWAIT = 600     ' the number is complete 6 s after the last key
REPEATSAY = 1000    ' "please deposit..." again every 10 s
PAYWAIT = 3000      ' and given up 30 s after the first time
COINSAY = 280       ' a coin short of the price: the rest is asked 2.8 s later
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

DIM CB(16)          ' a PNM command
DIM PD(31)          ' the password frame
DIM FD(64)          ' a reply's data
DIM PW(7)           ' powers of two, for the exchange tables
DIM CK(5)           ' the clock, as PNM reads it
DIM RC(5)           ' the clock when the call was dialed, for its record
PW(0) = 1 : PW(1) = 2 : PW(2) = 4 : PW(3) = 8
PW(4) = 16 : PW(5) = 32 : PW(6) = 64 : PW(7) = 128

' ---- the phone ------------------------------------------------------------

PRINT "ELCOTEL PCM 05.04.04 CALL HANDLING IN BASIC"
REFUND                      ' at power-up the original empties the escrow
GOSUB LoadSettings
IF NVOK THEN PRINT "USING THE DOWNLOADED RATE FILE "; HOMENPA$; HOMENXX$

Idle:
    CLEARKEYS
    RINGS = 0
    WASRING = 0
    LASTRING = TICKS - 100
    DO WHILE ONHOOK
        ' ringing while the handset is down: the modem answers (PNM Plus)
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
    LOOP
    PRINT "OFF HOOK"
    ' dial tone comes from the line; the firmware only listens for digits
    GOSUB GetNumber
    IF N$ = "" THEN GOTO HungUp
    GOSUB Classify
    IF KIND = 0 THEN GOTO Invalid
    IF KIND = 1 THEN GOTO Refused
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
    IF SPECIAL THEN SAY 30  ' refused by the special-number checks: one more pause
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
    SAY 30
    SAY 38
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
    DIAL "0#"
    CTYPE = 36
    GOSUB CountCall
    GOSUB InCall
    PU = 0
    GOSUB SaveRecord
    GOTO WaitHangUp

' A paid call: PRICE cents for MINS minutes (0 = no limit), then ADDP cents
' for each ADDM minutes more.
CoinCall:
    PRINT N$; ": "; PRICE; " CENTS";
    IF MINS > 0 THEN PRINT " FOR "; MINS; " MIN, THEN "; ADDP; " PER "; ADDM; " MIN" ELSE PRINT ", NO TIME LIMIT"
    IF CREDIT >= PRICE THEN GOTO Paid
    T0 = TICKS
    NEXTSAY = 0
    DO
        IF ONHOOK THEN GOTO HungUp
        C = COIN
        IF C THEN
            PRINT "COIN "; C; " CENTS, "; CREDIT; " OF "; PRICE
            IF CREDIT >= PRICE THEN GOTO Paid
            NEXTSAY = TICKS - T0 + COINSAY
        END IF
        E = TICKS - T0
        IF E >= PAYWAIT THEN GOTO NotPaid
        IF E >= NEXTSAY THEN
            A = PRICE - CREDIT
            M = MINS
            SAYSTOP = PRICE
            GOSUB SayDeposit
            NEXTSAY = E + REPEATSAY
        END IF
    LOOP

NotPaid:
    PRINT "NOT PAID IN TIME"
    SAY 30                  ' the original starts asking a fourth time...
    SAY 31
    SAY 30                  ' ...and breaks off
    SAY 41
    SAY 42
    IF CREDIT > 0 THEN REFUND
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
    PAIDFOR = PRICE
    ENDS = MINS * 60
    W = 0
    ANS = 0
    DO
        GOSUB Tick
        IF ONHOOK THEN GOTO CallOver
        IF ANSWERED AND ANS = 0 THEN
            ANS = 1
            PRINT "ANSWERED"
        END IF
        K = KEY
        IF K THEN DIAL CHR$(K)      ' keys pressed in the call go down the line
        IF MINS > 0 THEN
            C = COIN
            IF ADDP > 0 AND CREDIT >= PAIDFOR + ADDP THEN
                PAIDFOR = PAIDFOR + ADDP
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
    PU = 0
    IF CREDIT > 0 THEN
        IF ANSWERSUP = 1 AND ANS = 0 THEN
            PRINT "HUNG UP, NOT ANSWERED - REFUND "; CREDIT
            REFUND
        ELSE
            PRINT "HUNG UP - COLLECTING "; CREDIT
            GOSUB CashIn
            PU = CREDIT / 5
            COLLECT
        END IF
    END IF
    GOSUB SaveRecord
    GOTO Idle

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

' The number dialed, into N$: it's complete DIGITWAIT after the last key.
' N$ = "" if the handset went down first.
GetNumber:
    N$ = ""
    T = TICKS
    DO
        IF ONHOOK THEN
            N$ = ""
            RETURN
        END IF
        K = KEY
        IF K THEN
            IF LEN(N$) < 24 THEN N$ = N$ + CHR$(K)
            T = TICKS
        END IF
        IF LEN(N$) > 0 AND TICKS - T > DIGITWAIT THEN RETURN
    LOOP

' A free call (911, operator, toll free) until the handset goes down; keys
' go down the line.
InCall:
    DO WHILE OFFHOOK
        GOSUB Tick
        K = KEY
        IF K THEN DIAL CHR$(K)
    LOOP
    RETURN

' What kind of call N$ is, in the firmware's order (its classifier at 41CD):
' KIND 0 not a number, 1 not allowed, 2 free, 3 operator, 4 paid (PRICE,
' MINS, ADDP, ADDM).
Classify:
    KIND = 0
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
        IF NOT INSTATE AND OUTOFSTATE = 0 THEN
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
Say1:
    IF CREDIT < SAYSTOP THEN SAY P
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
    END IF
    IDDEF = FALSE
    Y = NVPEEK(NVPW)
    IF Y < 1 OR Y > 8 THEN
        NVPOKE NVPW, 8
        FOR I = 1 TO 8
            NVPOKE NVPW + I, 57
        NEXT
    END IF
    NVOK = NVPEEK(NVMAGIC) = 69 AND NVPEEK(NVMAGIC + 1) = 66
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
' Bytes 24 and 31-34 vary in the original's records and their meaning isn't
' known: they're left at 0.
SaveRecord:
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
    NVPOKE P0 + 25, SECS MOD 256
    NVPOKE P0 + 26, SECS / 256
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
    MODEMOFF
    PRINT "PNM: CALL OVER"
    GOSUB LoadSettings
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
        MODEMOUT 6
        GOSUB LoadSettings
    ELSEIF C = 1 THEN
        PRINT "PNM: HANG UP"
        QUIT = TRUE
    ELSEIF C = &H13 THEN
        ' versions: program 05.04.04 (this rewrite of it, "B"), serial,
        ' chip and model left at 0
        FOR J = 0 TO 14
            FD(J) = 0
        NEXT
        FD(0) = 5
        FD(1) = 4
        FD(2) = 4
        FD(8) = 66
        FN = 15
        GOSUB SendFrame
    ELSEIF C = &H20 THEN
        ' status: cash box, last collection, 32 alarms (none), the clock,
        ' other amount, totalizer
        FOR J = 0 TO 47
            FD(J) = 0
        NEXT
        FOR J = 0 TO 3
            FD(J) = NVPEEK(NVCASH + J)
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
    ELSE
        PRINT "PNM: COMMAND "; C; " NOT KNOWN"
        MODEMOUT &H18
    END IF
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
                IF X <> Y THEN OK = FALSE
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
    END IF
    GOSUB SetClock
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
            IF J < 52 THEN NVPOKE NVHEAD + J, BYTE
            S = (S + BYTE) AND 255
        NEXT
        GOSUB GetByte
        IF BYTE <> S THEN
            MODEMOUT &H15
            RETURN
        END IF
        NVPOKE NVMAGIC, 0       ' the old rates stop counting until the end
        NVPOKE NVMAGIC + 1, 0
        HEADNEXT = FALSE
        WP = RB
        ZS = FALSE
        FIN = FALSE
        PRINT "PNM: RATE FILE COMING"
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
                        IF WP < &H6000 THEN NVPOKE WP, 0
                        WP = WP + 1
                    NEXT
                END IF
            ELSEIF BYTE = 0 THEN
                ZS = TRUE
            ELSE
                IF WP < &H6000 THEN NVPOKE WP, BYTE
                WP = WP + 1
            END IF
        END IF
    NEXT
    IF BYTE >= 0 THEN GOSUB GetByte
    IF BYTE <> S OR WP > &H6000 THEN
        WP = BWP
        ZS = BZS
        FIN = BFIN
        MODEMOUT &H15
        RETURN
    END IF
    MODEMOUT 6
    IF FIN THEN
        ' the whole file is in: mark it, and price calls with it from now on
        NVPOKE NVMAGIC + 2, (WP - RB) MOD 256
        NVPOKE NVMAGIC + 3, (WP - RB) / 256
        NVPOKE NVMAGIC, 69
        NVPOKE NVMAGIC + 1, 66
        HEADNEXT = TRUE
        GOSUB LoadSettings
        PRINT "PNM: RATE FILE "; HOMENPA$; HOMENXX$; " STORED ("; WP - RB; " BYTES)"
    END IF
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

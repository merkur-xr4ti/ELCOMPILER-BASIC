' PAYPHONE: a small coin phone written in BASIC.
'   911 and toll-free numbers (1-800, 888, 877, 866, 855, 844, 833) are free.
'   Every other call costs PRICE cents, paid before it is dialed:
'   "please deposit twenty-five cents", said again every 10 seconds, and
'   given up after 30 (the coins go back).
'   A number that stops short gets "please hang up and try again".
'   The coins are kept once the call is answered, or once it has gone on for
'   KEEPAFTER seconds (for a line that doesn't signal the answer), while
'   the handset is still up; a call hung up before then gets them back.

PRICE = 25
KEEPAFTER = 30          ' seconds after dialing
WAITKEY = 300           ' a 7-digit number is complete 3 s after its last key
GIVEUP = 600            ' a number that stops short: given up 6 s after its last key
PAYWAIT = 3000          ' 30 s to pay
SAYAGAIN = 1000         ' "please deposit..." every 10 s

Idle:
    DO WHILE ONHOOK
        SLEEP               ' off until the handset is lifted; starts again from the top
    LOOP
    CLEARKEYS
    PRINT "OFF HOOK"

    ' collect the number
    N$ = ""
    T = TICKS
    DO
        IF ONHOOK THEN GOTO HungUp
        K = KEY
        IF K >= ASC("0") AND K <= ASC("9") THEN
            N$ = N$ + CHR$(K)
            T = TICKS
        END IF
        IF N$ = "911" THEN EXIT DO
        IF LEN(N$) = 11 AND LEFT$(N$, 1) = "1" THEN EXIT DO
        IF LEN(N$) = 10 AND LEFT$(N$, 1) <> "1" THEN EXIT DO
        IF LEN(N$) = 7 AND LEFT$(N$, 1) <> "1" AND TICKS - T > WAITKEY THEN EXIT DO
        IF LEN(N$) > 0 AND TICKS - T > GIVEUP THEN GOTO Invalid
    LOOP
    PRINT "NUMBER "; N$

    T$ = LEFT$(N$, 4)
    FREE = N$ = "911" OR T$ = "1800" OR T$ = "1888" OR T$ = "1877" OR T$ = "1866" OR T$ = "1855" OR T$ = "1844" OR T$ = "1833"
    IF NOT FREE THEN
        PRINT "PLEASE DEPOSIT "; PRICE; " CENTS"
        T0 = TICKS
        NEXTSAY = 0
        DO WHILE CREDIT < PRICE
            IF ONHOOK THEN GOTO HungUp
            E = TICKS - T0
            IF E >= PAYWAIT THEN GOTO NotPaid
            IF E >= NEXTSAY THEN
                GOSUB SayDeposit
                NEXTSAY = TICKS - T0 + SAYAGAIN
            END IF
        LOOP
        PRINT "PAID "; CREDIT
    END IF

    IF ONHOOK THEN GOTO HungUp
    DIAL N$
    PRINT "DIALED"

    ' wait for the call to end; keep the coins once it is answered or has
    ' gone on long enough
    T0 = TICKS
    S = 0
    DO WHILE OFFHOOK
        IF TICKS - T0 >= 100 THEN       ' whole seconds (TICKS wraps)
            T0 = T0 + 100
            S = S + 1
        END IF
        IF CREDIT > 0 AND (ANSWERED OR S >= KEEPAFTER) THEN
            PRINT "KEEPING "; CREDIT
            COLLECT
        END IF
    LOOP

HungUp:
    PRINT "ON HOOK"
    IF CREDIT > 0 THEN
        PRINT "GIVING BACK "; CREDIT
        REFUND
    END IF
    GOTO Idle

NotPaid:
    PRINT "NOT PAID IN TIME"
    IF CREDIT > 0 THEN REFUND
Invalid:
    SAY 30
    SAY 41                  ' "please hang up and try again"
    SAY 42
    DO WHILE OFFHOOK
    LOOP
    GOTO HungUp

' "Please deposit twenty-five cents" (the price still owed), in the phone's
' own voice: 31 "please deposit", 0-19 are prompts 0-19, the tens 22-29,
' 34 "cents". Stops as soon as the coins are in.
SayDeposit:
    A = PRICE - CREDIT
    IF A <= 0 OR ONHOOK THEN RETURN
    SAY 30
    SAY 31
    IF CREDIT >= PRICE THEN RETURN
    IF A < 20 THEN
        SAY A
    ELSE
        SAY 20 + A / 10
        IF A MOD 10 > 0 AND CREDIT < PRICE THEN SAY A MOD 10
    END IF
    IF CREDIT < PRICE THEN SAY 34
    RETURN

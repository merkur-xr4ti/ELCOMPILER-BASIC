' POLSKI: a simple coin phone, 50 cents a call, with its own prompts in
' Polish (the WAV files in polski-voice\, carried in the program with PROMPT
' and played with SAY n, 2):
'   1  "Proszę wrzucić pięćdziesiąt centów."  (please insert fifty cents)
'   2  "Proszę wrzucić resztę należności."    (please insert the rest)
'   3  "Dziękuję, Pete."                      (thank you, Pete)
'   4  "Proszę odłożyć słuchawkę i spróbować ponownie."
'                                             (please hang up and try again)
'   Dial the number; when it's complete the phone asks for 50 cents, again
'   every 10 seconds (the rest, once part is in), and gives up after 30
'   (the coins go back). Paid: "thank you, Pete", then it dials.
'   911 and toll-free numbers (1-800, 888, 877, 866, 855, 844, 833) are free:
'   "thank you, Pete", then dialed.
'   A number that stops short gets "please hang up and try again".
'   The coins are kept once the call is answered (on a line that reverses
'   polarity), or KEEPAFTER seconds after dialing, while the handset is
'   still up; hanging up sooner (a busy line, a wrong number) gets them back.
'
' polski-voice\make-voices.ps1 made the recordings; run it again after
' adding a Polish voice to Windows for a native speaker's sound, then
' compile again.
'
' Make the update file with
'     elcompiler examples\polski.bas --v94
' and send polski.v94 the same way as dial1234.v94.

PROMPT 1, "polski-voice/wrzuc50.wav"
PROMPT 2, "polski-voice/reszta.wav"
PROMPT 3, "polski-voice/dziekuje.wav"
PROMPT 4, "polski-voice/odloz.wav"

PRICE = 50
KEEPAFTER = 10          ' seconds after dialing
WAITKEY = 300           ' a 7-digit number is complete 3 s after its last key
GIVEUP = 600            ' a number that stops short: given up 6 s after its last key
PAYWAIT = 3000          ' 30 s to pay
SAYAGAIN = 1000         ' asked again every 10 s

PRINT "POLSKI"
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
                SAY 30
                IF CREDIT = 0 THEN SAY 1, 2 ELSE SAY 2, 2
                NEXTSAY = E + SAYAGAIN      ' 10 s from when it started
            END IF
        LOOP
        PRINT "PAID "; CREDIT
    END IF

    IF ONHOOK THEN GOTO HungUp
    SAY 30
    SAY 3, 2                ' "Dziękuję, Pete."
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
    SAY 4, 2                ' "Proszę odłożyć słuchawkę i spróbować ponownie."
    DO WHILE OFFHOOK
    LOOP
    GOTO HungUp

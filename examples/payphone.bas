' PAYPHONE: a small coin phone written in BASIC.
'   911 and 1-800 numbers are free.
'   Every other call costs PRICE cents, paid before it is dialed.
'   The coins are kept when the call is answered, given back when not.

PRICE = 25

Idle:
    CLEARKEYS
    DO WHILE ONHOOK
    LOOP
    PRINT "OFF HOOK"

    ' collect the number
    N$ = ""
    T = TICKS
    DO
        K = KEY
        IF K THEN
            N$ = N$ + CHR$(K)
            T = TICKS
        END IF
        IF ONHOOK THEN GOTO HungUp
        IF N$ = "911" THEN EXIT DO
        IF LEN(N$) = 11 AND LEFT$(N$, 1) = "1" THEN EXIT DO
        IF LEN(N$) = 10 AND LEFT$(N$, 1) <> "1" THEN EXIT DO
        IF LEN(N$) = 7 AND TICKS - T > 300 THEN EXIT DO
    LOOP
    PRINT "NUMBER "; N$

    FREE = N$ = "911" OR LEFT$(N$, 4) = "1800"
    IF NOT FREE THEN
        PRINT "PLEASE DEPOSIT "; PRICE; " CENTS"
        SAY &H05
        DO WHILE CREDIT < PRICE
            IF ONHOOK THEN GOTO HungUp
        LOOP
        PRINT "PAID "; CREDIT
    END IF

    DIAL N$
    PRINT "DIALED"

    ' wait for the call to end; remember whether anyone answered
    WAS = FALSE
    DO WHILE OFFHOOK
        IF ANSWERED THEN WAS = TRUE
    LOOP

HungUp:
    PRINT "ON HOOK"
    IF CREDIT > 0 THEN
        IF WAS THEN
            PRINT "COLLECTING "; CREDIT
            COLLECT
        ELSE
            PRINT "REFUNDING "; CREDIT
            REFUND
        END IF
    END IF
    WAS = FALSE
    GOTO Idle

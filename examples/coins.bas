' COINS: a test of the keypad, the coin chute and the coin relay.
'   Lift the handset. Every number key you press is read out. Every coin you
'   put in is read out with "cents": a quarter says "twenty-five cents", a
'   dime "ten cents", a nickel "five cents" (two coins that land while it is
'   still talking are read out together).
'   Press # and the coins put in so far are given back through the coin
'   return; press * and they are kept (dropped into the cash box).
'   Hang up and the coins still waiting are kept too.
'
' Make the update file with
'     elcompiler examples\coins.bas --v94
' and send coins.v94 the same way as dial1234.v94.

PRINT "COINS"
Idle:
    DO WHILE ONHOOK
        SLEEP               ' off until the handset is lifted
    LOOP
    CLEARKEYS
    PRINT "OFF HOOK"
    DO WHILE OFFHOOK
        K = KEY
        IF K THEN
            PRINT "KEY "; CHR$(K)
            IF K = ASC("*") THEN
                PRINT "KEEPING "; CREDIT
                IF CREDIT > 0 THEN COLLECT
            ELSEIF K = ASC("#") THEN
                PRINT "GIVING BACK "; CREDIT
                IF CREDIT > 0 THEN REFUND
            ELSEIF K >= ASC("0") AND K <= ASC("9") THEN
                SAY K - ASC("0")
            END IF
        END IF
        C = COIN
        IF C THEN
            PRINT "COIN "; C; " CENTS, "; CREDIT; " IN ALL"
            X = C
            GOSUB SayCents
        END IF
    LOOP
    PRINT "ON HOOK, KEEPING "; CREDIT
    IF CREDIT > 0 THEN COLLECT
    GOTO Idle

' X cents spoken: the dollars (prompt 32), then 0-99 and "cents" (prompt 34).
' 0-19 are prompts 0-19, the tens are prompts 22-29.
SayCents:
    IF X >= 100 THEN
        N = X / 100
        GOSUB SayNumber
        SAY 30
        SAY 32
        X = X MOD 100
        IF X = 0 THEN RETURN
    END IF
    N = X
    GOSUB SayNumber
    SAY 34
    RETURN

SayNumber:
    IF N < 20 THEN
        SAY N
    ELSE
        SAY 20 + N / 10
        IF N MOD 10 > 0 THEN SAY N MOD 10
    END IF
    RETURN

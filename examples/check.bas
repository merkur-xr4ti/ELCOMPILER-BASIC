' CHECK: a test program that tells you, through the handset, what the board
' has been doing. It works like dial1234 (dial *1234 and it says 6, 9, 4,
' 2, 0; any other code gets "please hang up and try again"), and it also
' keeps count of what happened, even while the board is switched off:
'
' Dial *0 and it reads out seven numbers, each followed by a pause:
'   1. how many times the board started (of every kind)
'   2. how many times the handset was taken as lifted
'   3. how many times the phone took the line
'   4. how many times it tried to switch the board off
'   5. how many of those the power stayed on
'   6. how many starts went straight back off (nobody there)
'   7. how many rings it handed to the stock firmware
' then sets them all (and the *1 ones) back to 0. Each count stops at 255.
' Lifting the handset to dial *0 counts too (a start, a lift and a line).
'
' Dial *1 and it reads out eight numbers about incoming calls:
'   1. rings handed over that found the stock firmware had switched itself
'      off cleanly last time (so it carries on with what it had counted)
'   2. the board's inputs at the starts, ORed (8 and up has the ring input)
'   3. the same, ANDed
' and what the stock firmware left after the last ring handed to it:
'   4. its copy of the board latch: 64 its start-up ran this program again
'      (a reset or the power coming back), 96 it restarted this program
'      itself, 2 neither
'   5. its resume mark: 195 it switched itself off cleanly, 255 it started
'      and didn't
'   6. its last look at the inputs: 0 if it never got as far as that
'   7. 10 if it took a ring and was waiting for the next, else 0
'   8. 6 once its own full set-up has run
' Dial *1 before *0: *0 sets the first ones back.
'
' To use it: dial *0 once to start from 0, hang up, then do what makes the
' trouble happen, let it go on for about 10 seconds, lift and dial *0 again.
'
' Make the update file with
'     elcompiler examples\check.bas --v94
' and send check.v94 the same way as dial1234.v94.

CODE$ = "*1234"
WAIT = 400                  ' a number is complete 4 s after its last key
COUNTS = &HE062             ' where the runtime keeps its counts (RT_DSTARTS on)
CALLS = &HE06C              ' and the ones about calls (RT_DCLEAN on)

PRINT "CHECK"
Idle:
    DO WHILE ONHOOK
        SLEEP
    LOOP
    CLEARKEYS
    N$ = ""
    T = TICKS
    DO
        IF ONHOOK THEN GOTO Idle
        K = KEY
        IF K THEN
            IF LEN(N$) < 20 THEN N$ = N$ + CHR$(K)
            T = TICKS
            IF N$ = CODE$ OR N$ = "*0" OR N$ = "*1" THEN EXIT DO
        END IF
        IF LEN(N$) > 0 AND TICKS - T > WAIT THEN EXIT DO
    LOOP
    IF N$ = CODE$ THEN
        SAY 30
        SAY 6
        SAY 9
        SAY 4
        SAY 2
        SAY 0
    ELSEIF N$ = "*0" THEN
        SAY 30
        FOR C = 0 TO 6
            V = PEEK(COUNTS + C)
            PRINT "COUNT "; C + 1; ": "; V
            GOSUB SayNumber
        NEXT
        FOR C = 0 TO 6
            POKE COUNTS + C, 0
        NEXT
        FOR C = 0 TO 9
            POKE CALLS + C, 0
        NEXT
        POKE CALLS + 3, 255
    ELSEIF N$ = "*1" THEN
        SAY 30
        ' RT_DCLEAN, RT_DP60OR, RT_DP60AND, then RT_DSAW's five
        FOR C = 0 TO 9
            IF C <> 1 AND C <> 4 THEN
                V = PEEK(CALLS + C)
                PRINT "CALLS "; C; ": "; V
                GOSUB SayNumber
            END IF
        NEXT
    ELSE
        SAY 30
        SAY 41                  ' "please hang up and try again"
        SAY 42
    END IF
    DO WHILE OFFHOOK
    LOOP
    GOTO Idle

SayNumber:
    ' V digit by digit, then a pause
    D$ = STR$(V)
    FOR I = 1 TO LEN(D$)
        G = ASC(MID$(D$, I, 1)) - 48
        IF G >= 0 AND G <= 9 THEN SAY G
    NEXT
    SAY 30
    SAY 30
    RETURN

' DIAL1234: an example firmware update. Lift the handset and dial *1234:
' the phone says the numbers 6, 9, 4, 2 and 0 with the stock voice ROM's
' number prompts (0-19 say the numbers zero to nineteen). Anything else is
' answered "please hang up and try again".
'
' Make the update file with
'     elcompiler examples\dial1234.bas --v94
' (or Make update (.V94) in the window) and send dial1234.v94 to a phone
' running the stock PCM 05.04.04 EPROM with PNM Plus or the Payphone Network
' Manager (Download Program). The phone runs it after it starts again; hold
' the program button while it starts to go back to the stock firmware.
' To change the program, call the phone and send another update the same way:
' SLEEP below hands a ringing line to the stock firmware, which answers.
' Compiled the usual way (elcompiler examples\dial1234.bas) it's a ROM for
' the emulator.

CODE$ = "*1234"
WAIT = 400                  ' a number is complete 4 s after its last key

PRINT "DIAL *1234"
Idle:
    ' handset down: the board switches itself off, as the stock firmware does,
    ' and the program starts again from its first line when it is lifted
    DO WHILE ONHOOK
        SLEEP
    LOOP
    PRINT "OFF HOOK"
    CLEARKEYS
    N$ = ""
    T = TICKS
    DO
        IF ONHOOK THEN GOTO Idle
        K = KEY
        IF K THEN
            IF LEN(N$) < 20 THEN N$ = N$ + CHR$(K)
            T = TICKS
            ' the code is acted on as soon as its last key is pressed
            IF N$ = CODE$ THEN EXIT DO
        END IF
        IF LEN(N$) > 0 AND TICKS - T > WAIT THEN EXIT DO
    LOOP
    IF N$ = CODE$ THEN
        PRINT CODE$; ": 6 9 4 2 0"
        SAY 30                  ' a short pause first
        SAY 6
        SAY 9
        SAY 4
        SAY 2
        SAY 0
    ELSE
        PRINT N$; ": NOT THE CODE"
        SAY 30
        SAY 41                  ' "please hang up and try again"
        SAY 42
    END IF
    DO WHILE OFFHOOK
    LOOP
    PRINT "HUNG UP"
    GOTO Idle

' CODE LOCK: put in a quarter, key 5465, then put in a dime.
'   Lift the handset: "Please insert a quarter." Then "Enter your code.",
'   then "Now insert a dime."
'   Right: the phone says "3 4 3 2" (with a pause between the numbers), then
'   "Code accepted.", and gives the coins back.
'   Wrong (a wrong code, the wrong coin, a coin or key out of turn, or
'   nothing for 30 seconds): "Invalid entry. Please hang up and try again.",
'   and the coins come back.
'   Hanging up part way also gives the coins back.
'   The coin relay is charged when the first coin goes in (CHARGE), so
'   lifting the handset gets the line at once.
'
' The spoken sentences are the program's own prompts: the WAV files in
' codelock-voice/ (made with Windows' built-in voice) go into the program
' with PROMPT and play with SAY n, 2. They travel in the .v94 with it, so
' the phone's voice ROM isn't changed. The numbers 3 4 3 2 are the phone's
' own prompts.
'
' Make the update file with
'     elcompiler examples\codelock.bas --v94
' and send codelock.v94 the same way as dial1234.v94.

PROMPT 1, "codelock-voice/quarter.wav"     ' "Please insert a quarter."
PROMPT 2, "codelock-voice/code.wav"        ' "Enter your code."
PROMPT 3, "codelock-voice/dime.wav"        ' "Now insert a dime."
PROMPT 4, "codelock-voice/accepted.wav"    ' "Code accepted."
PROMPT 5, "codelock-voice/invalid.wav"     ' "Invalid entry. Please hang up and try again."

INWAIT = 3000           ' give up after 30 s with no coin or key
GAPTIME = 40            ' 0.4 s between the numbers of 3 4 3 2

PRINT "CODE LOCK"
Idle:
    DO WHILE ONHOOK
        SLEEP                   ' off until the handset is lifted
    LOOP
    CLEARKEYS
    PRINT "OFF HOOK"

    ' 1: a quarter
    SAY 30                      ' a short pause
    SAY 1, 2                    ' "Please insert a quarter."
    GOSUB WaitInput
    IF GONE THEN GOTO HungUp
    ' the coin relay is charged now, after the first coin, not at every lift
    ' (so the handset gets the line straight away); keys pressed meanwhile
    ' are kept
    IF C THEN CHARGE
    IF C <> 25 THEN GOTO Wrong

    ' 2: the code, four keys (keys pressed while it speaks count too)
    SAY 2, 2                    ' "Enter your code."
    E$ = ""
    DO WHILE LEN(E$) < 4
        GOSUB WaitInput
        IF GONE THEN GOTO HungUp
        IF K = 0 THEN GOTO Wrong        ' a coin instead, or no key in time
        E$ = E$ + CHR$(K)
    LOOP
    PRINT "CODE "; E$
    IF E$ <> "5465" THEN GOTO Wrong

    ' 3: a dime
    SAY 3, 2                    ' "Now insert a dime."
    GOSUB WaitInput
    IF GONE THEN GOTO HungUp
    IF C <> 10 THEN GOTO Wrong

    PRINT "RIGHT"
    SAY 30
    SAY 3
    GOSUB Gap
    SAY 4
    GOSUB Gap
    SAY 3
    GOSUB Gap
    SAY 2
    GOSUB Gap
    SAY 4, 2                    ' "Code accepted."
    PRINT "GIVING BACK "; CREDIT
    REFUND
    GOTO WaitHangUp

Wrong:
    PRINT "WRONG"
    SAY 30
    SAY 5, 2                    ' "Invalid entry. Please hang up and try again."
    PRINT "GIVING BACK "; CREDIT
    IF CREDIT > 0 THEN REFUND
    GOTO WaitHangUp

HungUp:
    PRINT "ON HOOK, GIVING BACK "; CREDIT
    IF CREDIT > 0 THEN REFUND
    GOTO Idle

WaitHangUp:
    DO WHILE OFFHOOK
        C = COIN                ' coins put in now come straight back
        IF C THEN REFUND
    LOOP
    PRINT "ON HOOK"
    IF CREDIT > 0 THEN REFUND
    GOTO Idle

' A pause of GAPTIME between the numbers read out.
Gap:
    T = TICKS
    DO WHILE TICKS - T < GAPTIME AND OFFHOOK
    LOOP
    RETURN

' The next coin or key: C = its cents or K = the key (the other one 0).
' GONE when the handset went down; both 0 after INWAIT with neither.
WaitInput:
    C = 0
    K = 0
    GONE = FALSE
    T = TICKS
    DO
        IF ONHOOK THEN
            GONE = TRUE
            RETURN
        END IF
        C = COIN
        IF C THEN
            PRINT "COIN "; C; " CENTS"
            RETURN
        END IF
        K = KEY
        IF K THEN
            PRINT "KEY "; CHR$(K)
            RETURN
        END IF
    LOOP WHILE TICKS - T < INWAIT
    PRINT "NOTHING IN TIME"
    RETURN

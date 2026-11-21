' PROMPTS: hear the voice ROM's prompts from the keypad.
' Lift the handset, type a prompt number (0-127) and press # to hear it.
' Start the number with * to use the voice ROM's second page.

DIM HEARD(127)

Start:
    IF ONHOOK THEN GOTO Start
    PRINT "TYPE A PROMPT NUMBER, THEN #"
    N = 0
    PAGE = 0
    DO
        K = GETKEY
        IF K = 0 THEN GOTO Start           ' hung up
        IF K = ASC("*") THEN
            PAGE = 1
        ELSEIF K = ASC("#") THEN
            IF N < 128 THEN
                PRINT "PROMPT "; N; " PAGE "; PAGE
                HEARD(N) = HEARD(N) + 1
                SAY N, PAGE
            ELSE
                PRINT "0 TO 127 ONLY"
            END IF
            N = 0
            PAGE = 0
        ELSE
            N = N * 10 + VAL(CHR$(K))
        END IF
    LOOP

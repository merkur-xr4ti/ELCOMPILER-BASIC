' HELLO: the first program to try.
' Lift the handset, press keys and drop coins: everything shows in the
' emulator's "Program output" box (Call tab).

PRINT "HELLO FROM ELCOMPILER"
PRINT "LIFT THE HANDSET"

DO
    IF OFFHOOK THEN
        PRINT "HANDSET UP - PRESS KEYS, DROP COINS, HANG UP TO END"
        SAY &H26                    ' a voice prompt from the voice ROM
        DO WHILE OFFHOOK
            K = KEY
            IF K THEN PRINT "KEY "; CHR$(K)
            C = COIN
            IF C THEN PRINT "COIN "; C; " CENTS, "; CREDIT; " IN ALL"
        LOOP
        PRINT "HUNG UP"
        IF CREDIT > 0 THEN
            PRINT "GIVING BACK "; CREDIT; " CENTS"
            REFUND
        END IF
    END IF
LOOP

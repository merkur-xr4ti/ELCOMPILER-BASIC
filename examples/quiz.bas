' QUIZ: five multiple choice questions for 25 cents, answered on the keypad.
' Lift the handset, drop a quarter (or 25 cents in any coins), then answer
' each spoken question with 1, 2 or 3. The coins are kept once the quiz starts;
' hanging up before that gives them back.
'
' The recordings are in quiz-voice.bin, a voice ROM made for this quiz (the
' wav files and how they were made are in the quiz-voice folder):
'   page 0 (SAY n):    0 welcome          1 please deposit   2 how to answer
'                      3 that's right     4 sorry, it was    5 you got
'                      6-11 zero..five    12 out of five     13 perfect score
'                      14 nice work       15 better luck     16 goodbye
'                      17 press 1, 2 or 3
'   page 1 (SAY n, 1): 0-4 questions one to five, with their three choices
'
' As an update file (elcompiler examples\quiz.bas --v94) it runs on a phone with
' the stock EPROM. SLEEP in the idle loop hands a ringing line to the stock
' firmware, so you can still call the phone to send it another program.

PRICE = 25
QUESTIONS = 5
DIM ANSWER(5)
ANSWER(1) = 2               ' the largest planet: Jupiter
ANSWER(2) = 2               ' a spider's legs: eight
ANSWER(3) = 1               ' bees make: honey
ANSWER(4) = 3               ' the closest star: the Sun
ANSWER(5) = 1               ' minutes in an hour: sixty

Idle:
    CLEARKEYS
    DO WHILE ONHOOK
        SLEEP               ' off until the handset is lifted; starts again from the top
    LOOP
    PRINT "OFF HOOK - QUIZ, "; PRICE; " CENTS"
    SAY 0                   ' welcome: please deposit 25 cents
    T = TICKS
    DO WHILE CREDIT < PRICE
        IF ONHOOK THEN GOTO HungUp
        C = COIN
        IF C THEN PRINT "COIN "; C; " CENTS, "; CREDIT; " IN ALL"
        IF TICKS - T > 1500 THEN
            SAY 1           ' every 15 seconds: please deposit 25 cents
            T = TICKS
        END IF
    LOOP
    COLLECT                 ' paid: the coins go into the cash box
    PRINT "PAID - STARTING THE QUIZ"
    SAY 2                   ' answer with 1, 2 or 3

    SCORE = 0
    FOR Q = 1 TO QUESTIONS
        CLEARKEYS
        SAY Q - 1, 1        ' the question and its three choices
        GOSUB GetAnswer
        IF A = 0 THEN GOTO HungUp
        PRINT "QUESTION "; Q; ": PRESSED "; A; ", THE ANSWER IS "; ANSWER(Q)
        IF A = ANSWER(Q) THEN
            SAY 3           ' that's right
            SCORE = SCORE + 1
        ELSE
            SAY 4           ' sorry, the answer was...
            SAY 6 + ANSWER(Q)
        END IF
        IF ONHOOK THEN GOTO HungUp
    NEXT

    PRINT "SCORE "; SCORE; " OUT OF "; QUESTIONS
    SAY 5                   ' you got
    SAY 6 + SCORE           ' zero .. five
    SAY 12                  ' out of five
    IF SCORE = QUESTIONS THEN
        SAY 13              ' a perfect score
    ELSEIF SCORE >= 3 THEN
        SAY 14              ' nice work
    ELSE
        SAY 15              ' better luck next time
    END IF
    SAY 16                  ' thanks for playing, goodbye
    DO WHILE OFFHOOK
    LOOP

HungUp:
    PRINT "HUNG UP"
    IF CREDIT > 0 THEN
        PRINT "GIVING BACK "; CREDIT; " CENTS"
        REFUND
    END IF
    GOTO Idle

' Wait for 1, 2 or 3 and give it in A (0 if the handset is hung up). Any
' other key, or 10 seconds without one, asks again.
GetAnswer:
    T = TICKS
    DO
        IF ONHOOK THEN
            A = 0
            RETURN
        END IF
        K = KEY
        IF K >= ASC("1") AND K <= ASC("3") THEN
            A = K - ASC("0")
            RETURN
        END IF
        IF K <> 0 OR TICKS - T > 1000 THEN
            SAY 17          ' please press 1, 2 or 3
            T = TICKS
        END IF
    LOOP

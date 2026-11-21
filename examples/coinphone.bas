' A coin phone in a few lines: 911 is free, any 7-digit number costs 25 cents.
PRICE = 25

Idle:
    CLEARKEYS
    DO WHILE ONHOOK                 ' wait for the handset to be lifted
    LOOP
    N$ = ""
    DO                              ' collect the number
        K = GETKEY                  ' 0 if the handset goes down
        IF K = 0 THEN GOTO HungUp
        N$ = N$ + CHR$(K)
    LOOP UNTIL LEN(N$) = 7 OR N$ = "911"
    PRINT "DIALED "; N$
    IF N$ <> "911" THEN GOSUB Pay
    IF ONHOOK THEN GOTO HungUp
    DIAL N$                         ' touch tones on the line
    DO WHILE OFFHOOK                ' talk until the handset goes down
    LOOP

HungUp:
    IF CREDIT >= PRICE THEN COLLECT ELSE REFUND
    GOTO Idle

' "Please deposit twenty-five cents" until the coins are in
Pay:
    DO WHILE CREDIT < PRICE AND OFFHOOK
        SAY 31                      ' the phone's own voice prompts
        SAY 22
        SAY 5
        SAY 34
        PAUSE 3000
    LOOP
    RETURN

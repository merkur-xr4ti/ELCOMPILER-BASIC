; ELCOMPILER runtime for the Elcotel Series 5 board (Z180 / HD64180).
;
; Memory once RT_INIT has set up the MMU:
;   logical 0000-DFFF  program ROM (27C512), physical 00000-0DFFF
;   logical E000-FFFF  8 KB of the board's low RAM, physical 20000-21FFF
;   logical D000-DFFF  is switched to the voice ROM (physical 10000) only
;                      while SAY reads a prompt's address
;
; Board ports used (worked out from the stock firmware):
;   60 in   b0 on hook, b1/b2 loop current (b2 = line reversed: answered),
;           b3 ring, b4 keypad digit valid, b5/b6/b7 nickel/dime/quarter
;   40 in   b0-3 keypad DTMF code          40 out  CVSD voice data (DMA 1)
;   A1 out  coin relay: b2 collect(1)/refund(0), rising b3 pulses it
;   A3 out  b0 voice ROM half              A6 in   b7 program button (0 = held)
;   A8 out  b0 dialer on the line          C1/C2   TDK 73K212 modem (DTMF)
;
; Calling convention: arguments in HL (and DE / BC), results in HL.
; Routines may change AF, BC, DE and HL.

RT_TICKS     EQU 0E000h     ; 2  centiseconds since start
RT_KEYHEAD   EQU 0E002h     ; 1
RT_KEYTAIL   EQU 0E003h     ; 1
RT_LAST60    EQU 0E004h     ; 1  port 60 at the last scan
RT_A8        EQU 0E005h     ; 1  copy of port A8
RT_A1        EQU 0E006h     ; 1  copy of port A1
RT_SAYHOOK   EQU 0E007h     ; 1
RT_DIVSIGN   EQU 0E008h     ; 1
RT_CREDIT    EQU 0E00Ah     ; 2  cents deposited since COLLECT / REFUND
RT_COINS     EQU 0E00Ch     ; 2  cents deposited since COIN was last read
RT_SEED      EQU 0E00Eh     ; 2
RT_SDEST     EQU 0E010h     ; 2  text being built
RT_RXHEAD    EQU 0E014h     ; 1  modem bytes received: next to read
RT_RXTAIL    EQU 0E015h     ; 1  ... and next free place
RT_KEYBUF    EQU 0E020h     ; 16 keypad presses waiting
RT_NUMBUF    EQU 0E040h     ; 32
RT_RXBUF     EQU 0E080h     ; 128 bytes received from the modem (ASCI0)

        ORG 0
        DI
        JP RT_INIT

        ORG 38h
        EI
        RET

; Z180 internal interrupt vectors (I = 0, IL = 40h)
        ORG 40h
        DW RT_NOINT         ; INT1
        DW RT_NOINT         ; INT2
        DW RT_TIMER         ; PRT0: the 10 ms tick
        DW RT_NOINT         ; PRT1
        DW RT_NOINT         ; DMA0
        DW RT_NOINT         ; DMA1
        DW RT_NOINT         ; CSIO
        DW RT_ASCI0         ; ASCI0: a byte from the modem
        DW RT_NOINT         ; ASCI1

        ORG 66h
        RETN

; the 12 characters the emulator shows as the firmware version
        ORG 98h
        DB "ELCOMPILER  "

        ORG 100h
RT_NOINT:
        EI
        RETI

RT_INIT:
        DI
        LD A,0EEh
        OUT0 (3Ah),A        ; CBAR: common area 1 from E000, no bank area
        LD A,12h
        OUT0 (38h),A        ; CBR: E000 -> physical 20000 (low RAM)
        LD HL,0E000h        ; clear the RAM
        LD DE,0E001h
        LD BC,1FFFh
        LD (HL),0
        LDIR
        LD SP,0             ; stack at the top of RAM
        XOR A
        OUT (0A1h),A
        OUT (0A2h),A
        OUT (0A3h),A
        OUT (0A4h),A        ; EEPROM write protected
        OUT (0A8h),A
        OUT (60h),A
        LD I,A
        LD A,40h
        OUT0 (33h),A        ; IL: internal vectors at 0040h
        LD A,24h
        OUT0 (01h),A        ; ASCI1: transmit on, 8N1 (PRINT output)
        LD A,08h
        OUT0 (03h),A        ; 9600 bit/s at 6.144 MHz
        LD A,0FFh           ; PRT0 every 3072 x 20 clocks = 10 ms
        OUT0 (0Ch),A
        OUT0 (0Eh),A
        LD A,0Bh
        OUT0 (0Dh),A
        OUT0 (0Fh),A
        LD A,11h
        OUT0 (10h),A        ; TCR: timer 0 running, its interrupt on
        IN A,(60h)
        LD (RT_LAST60),A
        LD HL,1234
        LD (RT_SEED),HL
        IM 2
        EI
        JP USER_MAIN

; ---- the 10 ms tick: keypad and coin scan ----
RT_TIMER:
        PUSH AF
        PUSH HL
        IN0 A,(10h)
        IN0 A,(0Ch)         ; reading TCR then TMDR0 clears the flag
        LD HL,(RT_TICKS)
        INC HL
        LD (RT_TICKS),HL
        CALL RT_SCAN
        POP HL
        POP AF
        EI
        RETI

RT_SCAN:
        PUSH BC
        IN A,(60h)
        LD B,A
        LD A,(RT_LAST60)
        CPL
        AND B               ; bits that just went high
        LD C,A
        LD A,B
        LD (RT_LAST60),A
        BIT 4,C
        JR Z,RT_SCAN1
        IN A,(40h)          ; a key went down: its DTMF code
        AND 0Fh
        LD HL,RT_KEYMAP
        ADD A,L
        LD L,A
        LD A,H
        ADC A,0
        LD H,A
        LD A,(HL)
        CALL RT_KEYPUT
RT_SCAN1:
        LD HL,5
        BIT 5,C
        CALL NZ,RT_ADDCOIN
        LD HL,10
        BIT 6,C
        CALL NZ,RT_ADDCOIN
        LD HL,25
        BIT 7,C
        CALL NZ,RT_ADDCOIN
        POP BC
        RET

RT_KEYMAP:
        DB "D1234567890*#ABC"

RT_KEYPUT:              ; A = key character
        PUSH DE
        LD E,A
        LD A,(RT_KEYTAIL)
        LD L,A
        INC A
        AND 0Fh
        LD D,A
        LD A,(RT_KEYHEAD)
        CP D
        JR Z,RT_KEYPUT9     ; buffer full: forget the key
        LD A,L
        LD HL,RT_KEYBUF
        ADD A,L
        LD L,A
        LD (HL),E
        LD A,D
        LD (RT_KEYTAIL),A
RT_KEYPUT9:
        POP DE
        RET

RT_ADDCOIN:             ; HL = cents
        PUSH DE
        EX DE,HL
        LD HL,(RT_CREDIT)
        ADD HL,DE
        LD (RT_CREDIT),HL
        LD HL,(RT_COINS)
        ADD HL,DE
        LD (RT_COINS),HL
        POP DE
        RET

; ---- keypad, hook, coins ----
RT_KEY:                 ; HL = next key pressed (its character) or 0
        DI
        LD A,(RT_KEYHEAD)
        LD B,A
        LD A,(RT_KEYTAIL)
        CP B
        JR Z,RT_KEY0
        LD A,B
        LD HL,RT_KEYBUF
        ADD A,L
        LD L,A
        LD L,(HL)
        LD H,0
        LD A,B
        INC A
        AND 0Fh
        LD (RT_KEYHEAD),A
        EI
        RET
RT_KEY0:
        LD HL,0
        EI
        RET

RT_GETKEY:              ; wait for a key; 0 if the handset is on hook
        CALL RT_KEY
        LD A,H
        OR L
        RET NZ
        IN A,(60h)
        AND 1
        RET NZ
        HALT
        JR RT_GETKEY

RT_CLEARKEYS:
        DI
        LD A,(RT_KEYTAIL)
        LD (RT_KEYHEAD),A
        LD HL,0
        LD (RT_COINS),HL
        EI
        RET

RT_COIN:                ; cents deposited since the last COIN
        DI
        LD HL,(RT_COINS)
        LD DE,0
        LD (RT_COINS),DE
        EI
        RET

RT_OFFHOOK:
        IN A,(60h)
        AND 1
        LD HL,0
        RET NZ
        DEC HL
        RET

RT_ONHOOK:
        IN A,(60h)
        AND 1
        LD HL,0
        RET Z
        DEC HL
        RET

RT_RINGING:
        IN A,(60h)
        AND 8
        LD HL,0
        RET Z
        DEC HL
        RET

RT_ANSWERED:
        IN A,(60h)
        AND 4
        LD HL,0
        RET Z
        DEC HL
        RET

RT_PROGBTN:
        IN A,(0A6h)
        AND 80h
        LD HL,0
        RET NZ
        DEC HL
        RET

; ---- the modem: answering data calls (remote programming) ----
; As the stock firmware does when PNM Plus calls: the line relay (A8 bit 0)
; takes the line while the handset is down, the 73K212 gets CR0 = 32h
; (transmitter on) and CR1 = 04h, and ASCI0 runs 8N1 with a receive
; interrupt (CNTLA0 = 74h, CNTLB0 = 06h, the stock firmware's values).
RT_ANSWER:
        DI
        XOR A
        LD (RT_RXHEAD),A
        LD (RT_RXTAIL),A
        LD A,74h
        OUT0 (00h),A        ; CNTLA0: receive and transmit on, 8 data bits
        LD A,06h
        OUT0 (02h),A        ; CNTLB0: bit rate
        LD A,08h
        OUT0 (04h),A        ; STAT0: receive interrupt on
        EI
        LD A,1
        OUT (0C1h),A
        LD A,04h
        OUT (0C2h),A        ; CR1
        XOR A
        OUT (0C1h),A
        LD A,32h
        OUT (0C2h),A        ; CR0: transmitter on
        LD A,(RT_A8)
        OR 1
        LD (RT_A8),A
        OUT (0A8h),A        ; take the line
        RET

RT_HANGUP:
        LD A,(RT_A8)
        AND 0FEh
        LD (RT_A8),A
        OUT (0A8h),A        ; let go of the line
        XOR A
        OUT (0C1h),A
        LD A,30h
        OUT (0C2h),A        ; CR0: transmitter off
        DI
        XOR A
        OUT0 (04h),A        ; no receive interrupt
        OUT0 (00h),A        ; ASCI0 off
        LD (RT_RXHEAD),A
        LD (RT_RXTAIL),A
        EI
        RET

RT_ASCI0:               ; interrupt: keep the received byte in RT_RXBUF
        PUSH AF
        PUSH BC
        PUSH HL
        IN0 A,(04h)
        AND 70h             ; overrun, parity or framing error?
        JR Z,RT_ASCI01
        IN0 A,(00h)
        AND 0F7h            ; EFR = 0 clears them
        OUT0 (00h),A
RT_ASCI01:
        IN0 A,(04h)
        AND 80h
        JR Z,RT_ASCI09      ; nothing received
        IN0 A,(08h)
        LD B,A
        LD A,(RT_RXTAIL)
        LD C,A
        INC A
        AND 7Fh
        LD HL,RT_RXHEAD
        CP (HL)
        JR Z,RT_ASCI09      ; the buffer is full: the byte is lost
        LD (RT_RXTAIL),A
        LD HL,RT_RXBUF
        LD A,L
        ADD A,C
        LD L,A
        LD (HL),B
RT_ASCI09:
        POP HL
        POP BC
        POP AF
        EI
        RETI

RT_MODEMIN:             ; HL = next byte from the modem, or -1 when none is waiting
        DI
        LD A,(RT_RXHEAD)
        LD B,A
        LD A,(RT_RXTAIL)
        CP B
        JR Z,RT_MODEMIN0
        LD HL,RT_RXBUF
        LD A,L
        ADD A,B
        LD L,A
        LD L,(HL)
        LD H,0
        LD A,B
        INC A
        AND 7Fh
        LD (RT_RXHEAD),A
        EI
        RET
RT_MODEMIN0:
        LD HL,0FFFFh
        EI
        RET

RT_MODEMOUT:            ; send byte L through the modem
        IN0 A,(00h)
        AND 20h
        RET Z               ; the modem isn't on (no ANSWER)
RT_MODEMOUT1:
        IN0 A,(04h)
        AND 02h
        JR Z,RT_MODEMOUT1   ; wait for the transmitter
        LD A,L
        OUT0 (06h),A
        RET

RT_CARRIER:             ; true while the calling modem's carrier is heard
        LD A,2
        OUT (0C1h),A
        IN A,(0C2h)         ; 73K212 detect register
        AND 08h
        LD HL,0
        RET Z
        DEC HL
        RET

; ---- battery-backed RAM (physical 30000-3FFFF), through the bank area ----
; NVPEEK / NVPOKE address 0-FFFF = physical 30000 + address, mapped at
; logical D000-DFFF for the moment of the access.
RT_NVPEEK:              ; HL = address -> HL = byte
        CALL RT_NVMAP
        LD L,(HL)
        LD H,0
        JR RT_NVDONE
RT_NVPOKE:              ; HL = address, E = byte
        CALL RT_NVMAP
        LD (HL),E
RT_NVDONE:
        LD A,0EEh
        OUT0 (3Ah),A        ; back to the usual map
        EI
        RET
RT_NVMAP:               ; BBR = 23h + address / 1000h, HL = D000 + address MOD 1000h
        DI
        LD A,H
        RRCA
        RRCA
        RRCA
        RRCA
        AND 0Fh
        ADD A,23h
        OUT0 (39h),A
        LD A,0EDh
        OUT0 (3Ah),A        ; CBAR: bank area from D000
        LD A,H
        AND 0Fh
        OR 0D0h
        LD H,A
        RET

; ---- coin relay ----
RT_COLLECT:
        LD A,04h
        JR RT_RELAY
RT_REFUND:
        XOR A
RT_RELAY:
        LD (RT_A1),A
        OUT (0A1h),A
        OR 08h
        OUT (0A1h),A        ; rising bit 3 pulses the relay
        LD HL,100
        CALL RT_PAUSE
        LD A,(RT_A1)
        OUT (0A1h),A
        LD HL,0
        LD (RT_CREDIT),HL
        RET

; ---- time ----
RT_PAUSE:               ; HL = milliseconds
        LD DE,9
        ADD HL,DE
        LD DE,10
        CALL RT_UDIV
        EX DE,HL            ; DE = ticks to wait
        LD HL,(RT_TICKS)
        LD B,H
        LD C,L
RT_PAUSE1:
        LD HL,(RT_TICKS)
        OR A
        SBC HL,BC
        OR A
        SBC HL,DE
        RET NC
        HALT
        JR RT_PAUSE1

RT_END:
        EI
        HALT
        JR RT_END

; ---- dialing (DTMF from the 73K212) ----
RT_DIAL:                ; HL = text of digits; ',' waits a second
        LD A,(RT_A8)
        OR 1
        LD (RT_A8),A
        OUT (0A8h),A
        LD B,(HL)
RT_DIAL1:
        LD A,B
        OR A
        JR Z,RT_DIAL9
        INC HL
        LD A,(HL)
        PUSH HL
        PUSH BC
        CALL RT_DIALCH
        POP BC
        POP HL
        DEC B
        JR RT_DIAL1
RT_DIAL9:
        LD A,(RT_A8)
        AND 0FEh
        LD (RT_A8),A
        OUT (0A8h),A
        RET

RT_DIALCH:
        CP ','
        JR NZ,RT_DIALCH1
        LD HL,1000
        JP RT_PAUSE
RT_DIALCH1:
        CP '0'
        JR NZ,RT_DIALCH2
        LD A,0Ah
        JP RT_DTMF
RT_DIALCH2:
        CP '1'
        JR C,RT_DIALCH3
        CP 58               ; '9' + 1
        JR NC,RT_DIALCH3
        SUB '0'
        JP RT_DTMF
RT_DIALCH3:
        CP '*'
        JR NZ,RT_DIALCH4
        LD A,0Bh
        JP RT_DTMF
RT_DIALCH4:
        CP '#'
        JR NZ,RT_DIALCH5
        LD A,0Ch
        JP RT_DTMF
RT_DIALCH5:
        CP 'A'
        RET C
        CP 69               ; 'D' + 1
        RET NC
        SUB 52              ; A-D -> 0Dh, 0Eh, 0Fh, (1)0h
        AND 0Fh
RT_DTMF:                ; A = DTMF code: tone on 90 ms, off 90 ms
        OR 10h
        LD E,A
        LD A,3
        OUT (0C1h),A
        LD A,E
        OUT (0C2h),A        ; tone register
        XOR A
        OUT (0C1h),A
        LD A,32h
        OUT (0C2h),A        ; CR0: transmitter on
        LD HL,90
        CALL RT_PAUSE
        XOR A
        OUT (0C1h),A
        LD A,30h
        OUT (0C2h),A        ; transmitter off
        LD HL,90
        JP RT_PAUSE

; ---- arithmetic ----
RT_NEGHL:
        XOR A
        SUB L
        LD L,A
        SBC A,A
        SUB H
        LD H,A
        RET

RT_ABS:
        BIT 7,H
        RET Z
        JP RT_NEGHL

RT_MUL:                 ; HL = HL * DE
        LD B,H
        LD C,L
        LD HL,0
        LD A,16
RT_MUL1:
        ADD HL,HL
        EX DE,HL
        ADD HL,HL
        EX DE,HL
        JR NC,RT_MUL2
        ADD HL,BC
RT_MUL2:
        DEC A
        JR NZ,RT_MUL1
        RET

RT_UDIV:                ; HL = HL / DE, DE = remainder (unsigned, DE <= 8000h)
        LD A,D
        OR E
        JR NZ,RT_UDIV0
        LD HL,0             ; dividing by zero gives 0
        LD DE,0
        RET
RT_UDIV0:
        LD B,H
        LD C,L
        LD HL,0
        LD A,16
RT_UDIV1:
        SLA C
        RL B
        ADC HL,HL
        SBC HL,DE
        JR NC,RT_UDIV2
        ADD HL,DE
        JR RT_UDIV3
RT_UDIV2:
        INC C
RT_UDIV3:
        DEC A
        JR NZ,RT_UDIV1
        EX DE,HL
        LD H,B
        LD L,C
        RET

RT_SIGNS:               ; make HL and DE positive, remember the signs
        LD A,H
        XOR D
        AND 80h
        RLCA
        LD B,A              ; bit 0: the quotient is negative
        BIT 7,H
        JR Z,RT_SIGNS1
        SET 1,B             ; bit 1: the dividend was negative
        CALL RT_NEGHL
RT_SIGNS1:
        BIT 7,D
        JR Z,RT_SIGNS2
        EX DE,HL
        CALL RT_NEGHL
        EX DE,HL
RT_SIGNS2:
        LD A,B
        LD (RT_DIVSIGN),A
        RET

RT_DIV:
        CALL RT_SIGNS
        CALL RT_UDIV
        LD A,(RT_DIVSIGN)
        AND 1
        RET Z
        JP RT_NEGHL

RT_MOD:
        CALL RT_SIGNS
        CALL RT_UDIV
        EX DE,HL
        LD A,(RT_DIVSIGN)
        AND 2
        RET Z
        JP RT_NEGHL

RT_EQ:
        OR A
        SBC HL,DE
        LD HL,0
        RET NZ
        DEC HL
        RET

RT_NE:
        OR A
        SBC HL,DE
        LD HL,0
        RET Z
        DEC HL
        RET

RT_SCMP:                ; carry set when HL < DE (signed)
        LD A,H
        XOR 80h
        LD H,A
        LD A,D
        XOR 80h
        LD D,A
        OR A
        SBC HL,DE
        RET

RT_LT:
        CALL RT_SCMP
        LD HL,0
        RET NC
        DEC HL
        RET

RT_GE:
        CALL RT_SCMP
        LD HL,0
        RET C
        DEC HL
        RET

RT_GT:
        EX DE,HL
        JR RT_LT

RT_LE:
        EX DE,HL
        JR RT_GE

RT_FORCHK:              ; HL = counter, DE = limit, B bit 7 = step sign
        BIT 7,B             ; -> HL true when the loop is over
        JR NZ,RT_LT
        EX DE,HL
        JR RT_LT

RT_RND:                 ; HL = n -> 0 .. n-1
        BIT 7,H
        JR NZ,RT_RND0
        LD A,H
        OR L
        JR Z,RT_RND0
        PUSH HL
        LD HL,(RT_SEED)
        LD DE,25173
        CALL RT_MUL
        LD DE,13849
        ADD HL,DE
        LD A,(RT_TICKS)
        XOR L
        LD L,A
        LD (RT_SEED),HL
        LD A,H
        AND 7Fh
        LD H,A
        POP DE
        CALL RT_UDIV
        EX DE,HL
        RET
RT_RND0:
        LD HL,0
        RET

RT_IDX:                 ; HL = index, DE = array, BC = size -> HL = element
        PUSH HL
        OR A
        SBC HL,BC
        POP HL
        JR NC,RT_BADIDX
        ADD HL,HL
        ADD HL,DE
        RET
RT_BADIDX:
        LD HL,RT_MSGIDX
        CALL RT_PUTS
        JP RT_END
RT_MSGIDX:
        DB 26,"ARRAY INDEX OUT OF RANGE",13,10

; ---- text: a length byte, then up to 31 characters ----
RT_SADDCH:              ; add character A to the text at (RT_SDEST)
        PUSH HL
        PUSH DE
        LD E,A
        LD HL,(RT_SDEST)
        LD A,(HL)
        CP 31
        JR NC,RT_SADDCH9
        INC A
        LD (HL),A
        ADD A,L
        LD L,A
        LD A,H
        ADC A,0
        LD H,A
        LD (HL),E
RT_SADDCH9:
        POP DE
        POP HL
        RET

RT_SAPP:                ; add the text at HL
        LD B,(HL)
        INC B
RT_SAPP1:
        DEC B
        RET Z
        INC HL
        LD A,(HL)
        CALL RT_SADDCH
        JR RT_SAPP1

RT_NUMSTR:              ; add HL in decimal
        BIT 7,H
        JR Z,RT_NUMSTR1
        LD A,'-'
        CALL RT_SADDCH
        CALL RT_NEGHL
RT_NUMSTR1:
        LD DE,10
        CALL RT_UDIV
        PUSH DE
        LD A,H
        OR L
        CALL NZ,RT_NUMSTR1
        POP DE
        LD A,E
        ADD A,'0'
        JP RT_SADDCH

RT_SMID:                ; add BC characters of the text at DE from position HL (1 = first)
        BIT 7,H
        JR NZ,RT_SMID0
        LD A,H
        OR L
        JR NZ,RT_SMID1
RT_SMID0:
        LD HL,1
RT_SMID1:
        LD A,H
        OR A
        RET NZ
        BIT 7,B
        RET NZ
        LD A,B
        OR A
        JR Z,RT_SMID2
        LD C,255
RT_SMID2:
        LD A,(DE)
        LD B,A              ; B = length
        LD A,L
        DEC A
        CP B
        RET NC              ; starts after the end
        LD H,A              ; H = position - 1
        LD A,B
        SUB H               ; characters from there to the end
        CP C
        JR NC,RT_SMID3
        LD C,A
RT_SMID3:
        EX DE,HL            ; HL = text, D = position - 1
        LD A,D
        INC A
        ADD A,L
        LD L,A
        LD A,H
        ADC A,0
        LD H,A
        LD A,C
        OR A
        RET Z
        LD B,A
RT_SMID4:
        LD A,(HL)
        CALL RT_SADDCH
        INC HL
        DJNZ RT_SMID4
        RET

RT_SRIGHT:              ; add the last HL characters of the text at DE
        BIT 7,H
        RET NZ
        LD A,H
        OR A
        JR Z,RT_SRIGHT1
        LD HL,255
RT_SRIGHT1:
        LD A,(DE)
        SUB L
        JR NC,RT_SRIGHT2
        XOR A
RT_SRIGHT2:
        INC A
        LD B,H
        LD C,L
        LD L,A
        LD H,0
        JP RT_SMID

RT_SEQ:                 ; HL = true when the texts at HL and DE are equal
        LD A,(DE)
        CP (HL)
        JR NZ,RT_SEQ0
        LD B,A
        INC B
RT_SEQ1:
        DEC B
        JR Z,RT_SEQT
        INC HL
        INC DE
        LD A,(DE)
        CP (HL)
        JR Z,RT_SEQ1
RT_SEQ0:
        LD HL,0
        RET
RT_SEQT:
        LD HL,0FFFFh
        RET

RT_VAL:                 ; HL = text -> its number
        LD B,(HL)
        LD DE,0
        LD C,0
        INC B
        DEC B
        JR Z,RT_VAL9
        INC HL
        LD A,(HL)
        CP '-'
        JR NZ,RT_VAL2
        LD C,1
RT_VAL1:
        DEC B
        JR Z,RT_VAL9
        INC HL
        LD A,(HL)
RT_VAL2:
        SUB '0'
        JR C,RT_VAL9
        CP 10
        JR NC,RT_VAL9
        PUSH HL
        PUSH BC
        LD H,D
        LD L,E
        ADD HL,HL
        ADD HL,HL
        ADD HL,DE
        ADD HL,HL
        LD E,A
        LD D,0
        ADD HL,DE
        EX DE,HL
        POP BC
        POP HL
        JR RT_VAL1
RT_VAL9:
        EX DE,HL
        LD A,C
        OR A
        RET Z
        JP RT_NEGHL

RT_ASC:                 ; HL = text -> code of its first character
        LD A,(HL)
        OR A
        JR Z,RT_ASC0
        INC HL
        LD L,(HL)
        LD H,0
        RET
RT_ASC0:
        LD HL,0
        RET

; ---- PRINT: serial port ASCI1, 9600 8N1 ----
RT_PUTC:
        PUSH AF
RT_PUTC1:
        IN0 A,(05h)
        AND 02h
        JR Z,RT_PUTC1
        POP AF
        OUT0 (07h),A
        RET

RT_PUTS:                ; HL = text
        LD B,(HL)
        INC B
RT_PUTS1:
        DEC B
        RET Z
        INC HL
        LD A,(HL)
        CALL RT_PUTC
        JR RT_PUTS1

RT_NL:
        LD A,13
        CALL RT_PUTC
        LD A,10
        JP RT_PUTC

RT_PRINTNUM:            ; HL = number
        PUSH HL
        LD HL,RT_NUMBUF
        LD (RT_SDEST),HL
        LD (HL),0
        POP HL
        CALL RT_NUMSTR
        LD HL,RT_NUMBUF
        JP RT_PUTS

; ---- voice prompts ----
; The stock firmware's prompt routine starts at 63A3h with the prompt number
; in A; the emulator watches that address to show which prompt is playing,
; so SAY lives there too.
        ORG 63A3h
RT_SAY:                 ; A = prompt number (H = 0), E = voice ROM page 0 / 1
        LD B,A
        LD A,H
        OR A
        RET NZ
        LD A,B
        CP 128
        RET NC
        LD A,E
        AND 1
        OUT (0A3h),A        ; which half of the voice ROM
        LD A,0EDh
        OUT0 (3Ah),A        ; bank area D000-DFFF ...
        LD A,03h
        OUT0 (39h),A        ; ... showing the voice ROM (physical 10000)
        LD L,B
        LD H,0
        ADD HL,HL
        ADD HL,HL
        LD DE,0D000h
        ADD HL,DE           ; index entry: start, length
        LD E,(HL)
        INC HL
        LD D,(HL)
        INC HL
        LD C,(HL)
        INC HL
        LD B,(HL)
        LD A,0EEh
        OUT0 (3Ah),A        ; back to the usual map
        LD A,B
        OR A
        JR NZ,RT_SAY1
        LD A,C
        CP 2
        RET C               ; empty entry
RT_SAY1:
        OUT0 (28h),E        ; DMA 1 source: physical 1xxxx
        OUT0 (29h),D
        LD A,1
        OUT0 (2Ah),A
        LD A,40h
        OUT0 (2Bh),A        ; DMA 1 destination: port 40 (the CVSD codec)
        XOR A
        OUT0 (2Ch),A
        OUT0 (2Eh),C        ; byte count
        OUT0 (2Fh),B
        LD A,3
        OUT0 (14h),A        ; timer 1 toggles TOUT at 76.8 kHz:
        OUT0 (16h),A        ; one codec bit every 4 edges (19.2 kbit/s)
        XOR A
        OUT0 (15h),A
        OUT0 (17h),A
        LD A,24h
        OUT (60h),A
        IN A,(60h)
        AND 1
        LD (RT_SAYHOOK),A
        LD A,80h
        OUT0 (30h),A        ; start DMA channel 1
        IN0 A,(10h)
        OR 06h
        OUT0 (10h),A
RT_SAY2:
        HALT
        IN0 A,(30h)
        AND 80h
        JR Z,RT_SAY3        ; finished
        LD A,(RT_SAYHOOK)
        OR A
        JR NZ,RT_SAY2       ; began on hook: play it all
        IN A,(60h)
        AND 1
        JR Z,RT_SAY2
        LD A,10h
        OUT0 (30h),A        ; the handset was hung up: stop
RT_SAY3:
        IN0 A,(10h)
        AND 15h
        OUT0 (10h),A        ; timer 1 off
        XOR A
        OUT (60h),A
        RET

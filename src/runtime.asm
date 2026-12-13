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
;   B0 in   connects the phone to the line; A8 in  lets go of it (strobes:
;           the value read is ignored; the stock firmware's pulse dialing at
;           CE12 makes and breaks the line with them)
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
RT_P60       EQU 0E009h     ; 1  copy of port 60's output
RT_CREDIT    EQU 0E00Ah     ; 2  cents deposited since COLLECT / REFUND
RT_COINS     EQU 0E00Ch     ; 2  cents deposited since COIN was last read
RT_SEED      EQU 0E00Eh     ; 2
RT_SDEST     EQU 0E010h     ; 2  text being built
RT_A0        EQU 0E012h     ; 1  copy of port A0
RT_HOOK      EQU 0E013h     ; 1  the handset, once its switch has settled: 1 down, 0 lifted
RT_RXHEAD    EQU 0E014h     ; 1  modem bytes received: next to read
RT_RXTAIL    EQU 0E015h     ; 1  ... and next free place
RT_RTC64     EQU 0E016h     ; 2  the clock chip's 64 Hz ticks (INT1)
RT_MUTE      EQU 0E018h     ; 1  ticks until the codec's mute (A2 bit 0) is let go
RT_LATCH     EQU 0E019h     ; 1  copy of the board latch (the stock firmware keeps it at E019 too)
RT_SLEPT     EQU 0E032h     ; 2  5AA5h while SLEEP has the board off
RT_DUDS      EQU 0E034h     ; 1  sleeps in a row with no handset lifted before them (FFh: one was)
RT_HOUR      EQU 0E035h     ; 1  the clock's hour digit when it went to sleep
RT_LINE      EQU 0E01Ah     ; 1  1 while the phone holds the line (the stock firmware's E011)
RT_LINEWAIT  EQU 0E01Bh     ; 1  ticks until the next step of taking the line (0: none)
RT_STEP      EQU 0E01Ch     ; 1  that step (RT_LINESTEP)
RT_KEEP      EQU 0E01Dh     ; 1  COLLECT or REFUND is at work: the hook leaves the line to it
RT_CHARGED   EQU 0E01Eh     ; 1  the coin relay is charged (the stock firmware's E012)
RT_COINUSE   EQU 0E01Fh     ; 1  the program uses COLLECT or REFUND (the compiler sets it)
RT_TRIES     EQU 0E030h     ; 1  looks left for the coin relay's charge
RT_RUNG      EQU 0E031h     ; 1  not 0 for some seconds after a ring
RT_HOOKCNT   EQU 0E036h     ; 1  ticks in a row the hook switch has read other than RT_HOOK
RT_HOOKHOLD  EQU 0E037h     ; 1  ticks left, after letting go of the line, in which it isn't believed
RT_SAYP60    EQU 0E038h     ; 1  port 60's output before a prompt, put back after it
RT_STEADY    EQU 0E039h     ; 1  seconds SLEEP still waits before it takes a steady ring input as its rest level
RT_SCHG      EQU 0E03Ah     ; 1  not 0 when the ring input changed in this second of SLEEP
RT_SAWAY     EQU 0E03Bh     ; 1  not 0 once SLEEP has seen the ring input away from its rest level
RT_SGAP      EQU 0E03Ch     ; 1  seconds SLEEP still waits at rest for a ring's next burst
RT_WOKE      EQU 0E03Dh     ; 1  1 when this start came from SLEEP, until the first SLEEP or a lift
RT_RIDLE     EQU 0E03Eh     ; 2  A5h, then port 60 bit 3 as it reads with no ring (learned, kept over starts)
RT_KEYBUF    EQU 0E020h     ; 16 keypad presses waiting
RT_NUMBUF    EQU 0E040h     ; 32
; what the board did, kept over starts (the RAM clear leaves E060-E06F) and
; a program can read with PEEK: each count stops at 255
RT_DIAG      EQU 0E060h     ; 2  5AA5h once the counts below are set up
RT_DSTARTS   EQU 0E062h     ; 1  starts, of every kind
RT_DLIFTS    EQU 0E063h     ; 1  the handset believed lifted
RT_DLINE     EQU 0E064h     ; 1  the line taken
RT_DOFFS     EQU 0E065h     ; 1  switching the board off tried
RT_DFAIL     EQU 0E066h     ; 1  ... and the power stayed on
RT_DQUIET    EQU 0E067h     ; 1  starts that went straight back off (nobody there)
RT_DRINGS    EQU 0E068h     ; 1  rings SLEEP handed to the stock firmware (update files)
RT_WAKEM     EQU 0E069h     ; 1  A5h when RT_WAKET holds the last wake with the handset down
RT_WAKET     EQU 0E06Ah     ; 2  ... its seconds into the hour (the clock chip)
RT_DCLEAN    EQU 0E06Ch     ; 1  rings handed over that found the stock firmware's resume mark (3E000 = C3)
RT_DSCOUNT   EQU 0E06Dh     ; 1  the most rings the stock firmware had counted (3F038) at a hand-over
RT_DP60OR    EQU 0E06Eh     ; 1  port 60's inputs at the starts, ORed
RT_DP60AND   EQU 0E06Fh     ; 1  ... and ANDed
RT_DHAND     EQU 0E070h     ; 1  A5h: the last start handed the phone over (a ring)
RT_DSAW      EQU 0E071h     ; 5  what the stock firmware left after that hand-over, read at the
                            ;    next start: its latch copy E019 (40 its start-up ran the program,
                            ;    60 it restarted it at 3169, 02 neither), its resume mark E000 (C3
                            ;    it switched itself off cleanly, FF it started and didn't), F217
                            ;    (its 64 Hz tick's last look at port 60: not 0 once a tick ran),
                            ;    F196 (0A: it took a ring and waits for the next) and F0A3
RT_OFFAT     EQU 0E076h     ; 2  RT_TICKS when the phone last let go of the line
RT_SAYMAX    EQU 0E078h     ; 2  the next prompt plays at most this many ticks (0: all of it)
RT_SAYEND    EQU 0E07Ah     ; 2  ... RT_TICKS when the prompt playing stops (0: when it ends)
RT_COINT     EQU 0E07Ch     ; 2  RT_TICKS when the last coin arrived (COINTICKS)
RT_RXBUF     EQU 0E080h     ; 128 bytes received from the modem (ASCI0)

        ORG 0
        DI
        JP RT_INIT

        ORG 38h
        EI
        RET

; Z180 interrupt vectors (I = 0, IL = 20h), where the stock firmware has them
        ORG 20h
        DW RT_RTC           ; INT1: the clock chip's 64 Hz tick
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

; the clock chip's 64 Hz interrupt (INT1), the stock firmware's own tick:
; counted, and acknowledged by clearing CD's interrupt flag (a HOLD in
; progress is kept)
RT_RTC:
        PUSH AF
        PUSH HL
        IN A,(0A0h)         ; the strobe the stock firmware makes at every tick (3F8F),
        IN A,(8Dh)          ; most likely the board's watchdog
        AND 01h
        OUT (8Dh),A
        LD HL,(RT_RTC64)
        INC HL
        LD (RT_RTC64),HL
        POP HL
        POP AF
        EI
        RETI

; ---- start-up, in the stock firmware's order (its 0000 -> 2F3A, 3156 and
; routine 3369): wait states, interrupt mode, memory map, stack, board
; latch, then the on-chip peripherals and the clock chip, then this
; program's own tick and the compiled program. Where it differs it says why.
RT_INIT:
        DI
        LD A,7Ch
        OUT0 (32h),A        ; DCNTL: 1 memory and 4 I/O wait states, DREQ edge-sensed (as stock)
        SUB A
        OUT0 (36h),A        ; RCR: no DRAM refresh cycles, at once (the reset state steals bus time)
        LD I,A              ; interrupt vectors in page 00
        IM 1                ; INT0 (off) would go to 0038h
        ; the memory map. The stock firmware ends with CBAR EB, BBR 25 and
        ; CBR 30: battery RAM at B000-DFFF and E000-FFFF. This program's code
        ; runs up to DFFF, and its variables can't share the battery RAM
        ; where the stock firmware's own values are kept (this firmware keeps
        ; the alarms and the options there too), so common area 1 holds a
        ; RAM of its own and there is no bank area
        LD A,0EEh
        OUT0 (3Ah),A        ; CBAR: common area 1 from E000, no bank area
        LD A,25h
        OUT0 (39h),A        ; BBR: as stock (unused until NVPEEK / SAY set it)
        LD A,12h
        OUT0 (38h),A        ; CBR: E000 -> physical 20000 (low RAM)
        LD SP,0             ; stack at the top of RAM
        LD HL,(RT_DIAG)     ; this start counted (RAM only: nothing on the board yet)
        LD DE,5AA5h
        OR A
        SBC HL,DE
        JR Z,RT_INITC
        LD HL,RT_DIAG       ; not set up yet: counts from 0
        LD B,32
RT_INITZ:
        LD (HL),0
        INC HL
        DJNZ RT_INITZ
        LD HL,5AA5h
        LD (RT_DIAG),HL
        LD A,0FFh
        LD (RT_DP60AND),A
RT_INITC:
        LD HL,RT_DSTARTS
        INC (HL)
        JR NZ,RT_INITQ
        DEC (HL)
RT_INITQ:
        IN A,(60h)          ; the inputs this start found (the ring input is bit 3)
        LD HL,RT_DP60OR
        OR (HL)
        LD (HL),A
        IN A,(60h)
        INC HL
        AND (HL)
        LD (HL),A
        LD HL,RT_DHAND      ; after a hand-over: what the stock firmware left
        LD A,(HL)
        LD (HL),0
        CP 0A5h
        CALL Z,RT_DLOOK
        DI                  ; (NVPEEK lets interrupts in again)
        CALL RT_QUIET       ; woken for nothing again? then straight back to sleep
        LD HL,0E000h        ; clear the RAM, all but RT_DIAG's E060-E07F
        LD DE,0E001h
        LD BC,005Fh
        LD (HL),0
        LDIR
        LD HL,0E080h
        LD DE,0E081h
        LD BC,1F7Fh
        LD (HL),0
        LDIR
        LD HL,-200          ; off the line long enough already (RT_RELAY)
        LD (RT_OFFAT),HL
        EXX                 ; what RT_QUIET keeps
        LD (RT_DUDS),HL
        LD A,E
        EXX
        LD (RT_LINE),A      ; not from SLEEP: the line may still be held
        XOR 1
        LD (RT_WOKE),A      ; from SLEEP: woken by a lift, a ring or the clock
        EXX
        LD A,D
        EXX
        CP 0FFh
        JR Z,RT_INIT1       ; the ring input's rest level isn't known yet
        LD (RT_RIDLE+1),A
        LD A,0A5h
        LD (RT_RIDLE),A
RT_INIT1:
        LD A,01h
        OUT (0A4h),A        ; the board latch can be written
        LD A,02h            ; the latch value
        LD (0005h),A        ; latch: the ordinary board lines (02, as stock at start)
        LD (RT_LATCH),A
        ; routine 3369: refresh, serial interrupts, the latches, the
        ; interrupt controller and the clock chip
        SUB A
        OUT0 (36h),A        ; RCR: no DRAM refresh cycles
        OUT0 (04h),A        ; STAT0: ASCI0 interrupts off
        OUT (0A4h),A        ; the EEPROM and the latch write-protected
        OUT (63h),A         ; aux latch cleared
        OUT0 (05h),A        ; STAT1: ASCI1 interrupts off
        LD A,20h
        OUT0 (33h),A        ; IL: internal vectors at 0020h
        LD A,02h
        OUT0 (34h),A        ; ITC: INT1 (the clock chip) on, INT0 and INT2 off
        LD A,02h
        OUT (8Eh),A         ; MSM6242 CE: interrupt mode, every 1/64 s, not masked
        LD A,04h
        OUT (8Fh),A         ; MSM6242 CF: 24-hour time, running
        XOR A
        OUT (8Dh),A         ; CD: not holding, interrupt flag cleared
        LD A,64h
        OUT0 (01h),A        ; CNTLA1: ASCI1 receive and transmit, 8N1 (PRINT output)
        LD A,02h
        OUT0 (03h),A        ; CNTLB1: 9600 bit/s at 6.144 MHz (as stock)
        ; then this program's own: the board's outputs at rest, the 10 ms tick
RT_INIT_OWN:
        XOR A
        OUT0 (3Fh),A        ; ICR: the timers and serial ports run (SLEEP stops them)
        OUT0 (10h),A        ; TCR: both timers stopped until they are set below
        OUT0 (30h),A        ; DSTAT: no DMA
        LD A,10h
        OUT0 (00h),A        ; CNTLA0: ASCI0 off, RTS0 high
        CALL RT_MODEMOFF    ; after a download the modem is still sending
        CALL RT_BOARD       ; the board's outputs, as the stock firmware sets them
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
        ; (IM 1 above: INT1 and the internal interrupts are vectored in any mode)
        EI
RT_START:                   ; started by a lifted handset: let the tick see it first
        IN A,(60h)
        RRA
        JP C,USER_MAIN
        LD A,(RT_HOOK)
        OR A
        JP Z,USER_MAIN
        HALT
        JR RT_START

; ---- the board's outputs (the stock firmware's 3328 and 33DB) ----
; Port 60 rests at A1 and A8 at 92 while the board is awake. Left at 0 the
; line, the keypad's tone receiver and the handset's audio aren't switched on.
RT_BOARD:
        LD A,08h
        OUT (0A2h),A        ; a short pulse on bit 3
        LD B,10
RT_BOARD1:
        DJNZ RT_BOARD1
        XOR A
        OUT (0A2h),A
        LD A,82h            ; bit 4 goes on last, as it goes off last in RT_REST
        OUT (0A8h),A
        XOR A
        LD (RT_A0),A
        OUT (0A0h),A
        OUT (0A3h),A
        LD A,0A1h
        LD (RT_P60),A
        OUT (60h),A
        CALL RT_LINESET     ; A1: the line setting
        IN A,(0A0h)         ; a strobe the stock firmware makes here
        LD A,92h
        LD (RT_A8),A
        OUT (0A8h),A
        LD A,(RT_LINE)
        OR A
        CALL NZ,RT_LINEOFF  ; off the line until the handset is lifted
        LD A,1
        LD (RT_HOOK),A      ; the first tick sees a lifted handset as just lifted
        OUT (0A2h),A        ; muted
        LD A,92h
        OUT (61h),A         ; the codec at rest
        LD A,3
        LD (RT_MUTE),A      ; the third tick lets the mute go
        IN A,(40h)          ; the board strap on bit 6 (stock 2264)
        AND 40h
        RET Z
        LD A,(RT_A8)
        OR 04h
        LD (RT_A8),A
        OUT (0A8h),A
        LD A,01h
        OUT (0A4h),A
        LD A,(RT_LATCH)
        OR 02h
        LD (RT_LATCH),A
        LD (0005h),A
        XOR A
        OUT (0A4h),A
        RET

; the line-interface setting (A1 bits 0-1) from the phone's options (C0F1,
; battery RAM 10F1), worked out as the stock firmware does at 2C1D
RT_LINESET:
        LD HL,10F1h
        CALL RT_NVPEEK
        LD A,L
        AND 03h
        XOR 03h
        LD B,0
        RRA
        RL B
        RRA
        RL B
        LD A,B
        LD (RT_A1),A
        OUT (0A1h),A
        RET

; the handset moved (from the tick): A = 1 down, 0 lifted
RT_HOOKED:
        LD (RT_HOOK),A
        OR A
        JR NZ,RT_HOOKED1
        LD HL,RT_DLIFTS
        CALL RT_DCOUNT
        XOR A
        LD (RT_WOKE),A      ; a use of the phone: its next SLEEP takes no ring as under way
        LD A,0FFh           ; lifted: the phone is in use
        LD (RT_DUDS),A
        LD A,09h            ; the line's dial tone to the handset, keypad on
        LD (RT_A0),A
        OUT (0A0h),A
        LD A,(RT_KEEP)
        OR A
        RET NZ              ; the coin relay is at work: it sees to the line
        IN0 A,(00h)
        AND 20h
        RET NZ              ; the modem has the line (ANSWER)
RT_GETLINE:                 ; the handset on the line, starting in 50 ms (stock 2BD6-2BFC waits too)
        XOR A
        LD (RT_STEP),A
        LD A,5
        LD (RT_LINEWAIT),A
        RET
RT_HOOKED1:
        LD A,0A1h           ; down: the outputs at rest
        LD (RT_P60),A
        OUT (60h),A
        XOR A
        LD (RT_A0),A
        OUT (0A0h),A
        LD A,(RT_KEEP)
        OR A
        RET NZ
        LD (RT_CHARGED),A   ; a REFUND after this charges the relay afresh, as stock
RT_DROP:                    ; handset down and the modem not using it: let go of the line
        LD A,(RT_HOOK)
        OR A
        RET Z
        IN0 A,(00h)
        AND 20h
        RET NZ
        CALL RT_SEQSTOP
        JR RT_LINEOFF
; ---- the line ----
; Reading port B0 closes the line (the telephone company then sends dial
; tone), reading A8 opens it: the stock firmware's 2BF7 and 2C00. Either can make
; the hook switch's signal flicker. Believing that takes the line again, lets go
; of it again and so on, with a click each time, so RT_HOLD keeps the handset as
; it is for 0.3 s.
RT_HOLD:
        LD A,30
        LD (RT_HOOKHOLD),A
        RET
RT_DCOUNT:                  ; (HL) + 1, stopping at 255. Changes the flags only
        INC (HL)
        RET NZ
        DEC (HL)
        RET
RT_DLOOK:                   ; RT_DSAW = the stock firmware's E019, E000, F217, F196, F0A3
        LD DE,RT_DSAW
        LD HL,0E019h
        CALL RT_DLOOK1
        LD HL,0E000h
        CALL RT_DLOOK1
        LD HL,0F217h
        CALL RT_DLOOK1
        LD HL,0F196h
        CALL RT_DLOOK1
        LD HL,0F0A3h
RT_DLOOK1:
        PUSH DE
        CALL RT_NVPEEK
        POP DE
        LD A,L
        LD (DE),A
        INC DE
        RET
RT_LINEON:
        PUSH HL
        LD HL,RT_DLINE
        CALL RT_DCOUNT
        POP HL
        CALL RT_HOLD
        LD A,1
        LD (RT_LINE),A
        IN A,(0B0h)
        RET
RT_LINEOFF:
        CALL RT_HOLD
        XOR A
        LD (RT_LINE),A
        IN A,(0A8h)
        PUSH HL
        LD HL,(RT_TICKS)
        LD (RT_OFFAT),HL
        POP HL
        RET

; The steps of taking the line for a lifted handset (from the tick, when
; RT_LINEWAIT runs out). A program with no COLLECT or REFUND is put straight
; on it. One that has them first charges the coin relay from the line, as the
; stock firmware does at every lift (D31D, steps 14h-1Ah): take the line,
; pulse port 60 bit 3 and A2 bit 2, wait for port 61 bit 0 (at most 5 s), let
; go of the line for a second, take it again for a fresh dial tone. COLLECT in
; a call can then work the relay without letting go of the line.
; Changes A and HL only.
RT_LINESTEP:
        LD A,(RT_STEP)
        OR A
        JR Z,RT_LSTEP0
        DEC A
        JR Z,RT_LSTEP1
        DEC A
        JR Z,RT_LSTEP2
        DEC A
        JR Z,RT_LSTEP3
        DEC A
        JR Z,RT_LSTEP4
        XOR A               ; 5: the second is over
        LD (RT_STEP),A
        JR RT_LINEON
RT_LSTEP0:
        LD A,(RT_COINUSE)
        OR A
        JR Z,RT_LINEON      ; no coins
        LD A,(RT_RUNG)
        OR A
        JR NZ,RT_LINEON     ; answering a call: don't let go of it
RT_CHARGE:                  ; start charging the coin relay
        CALL RT_HOLD
        LD A,(RT_A1)
        OUT (0A1h),A
        IN A,(0B0h)
        LD HL,0201h         ; L = the next step, H = ticks until it
        JR RT_LSTEPN
RT_LSTEP1:
        LD HL,0101h
        LD A,(RT_MUTE)
        OR A
        JR NZ,RT_LSTEPN     ; a prompt is using A2: look again next tick
        LD A,(RT_P60)
        OR 08h
        OUT (60h),A
        LD A,04h
        OUT (0A2h),A
        LD HL,0202h
        JR RT_LSTEPN
RT_LSTEP2:
        CALL RT_PULSEOFF
        LD A,170
        LD (RT_TRIES),A
        LD HL,0D03h
        JR RT_LSTEPN
RT_LSTEP3:
        IN A,(61h)
        AND 01h
        JR NZ,RT_LSTEP3A    ; charged
        LD HL,RT_TRIES
        DEC (HL)
        LD HL,0303h
        JR NZ,RT_LSTEPN
RT_LSTEP3A:                 ; (or no sign of it in 5 s: go on, as stock)
        IN A,(0B0h)
        LD A,1
        LD (RT_CHARGED),A
        LD HL,0204h
        LD A,(RT_KEEP)
        OR A
        JR Z,RT_LSTEPN
        LD HL,0             ; for RT_RELAY: done, still on the line
        JR RT_LSTEPN
RT_LSTEP4:
        CALL RT_LINEOFF
        LD HL,6405h
RT_LSTEPN:
        LD A,L
        LD (RT_STEP),A
        LD A,H
        LD (RT_LINEWAIT),A
        RET

RT_SEQSTOP:                 ; stop the steps where they are
        XOR A
        LD (RT_LINEWAIT),A
        LD (RT_STEP),A
RT_PULSEOFF:                ; port 60 bit 3 and A2 bit 2 back off
        LD A,(RT_P60)
        OUT (60h),A
        LD A,(RT_MUTE)
        OR A
        JR Z,RT_PULSEOFF1
        LD A,1              ; the codec is muted
RT_PULSEOFF1:
        OUT (0A2h),A
        RET

; ---- SLEEP: switch the board off while the handset is down ----
; The stock firmware's 2D33-2DC3: once the phone has been quiet for a
; second, the outputs go to rest, the clock chip to one pulse an hour, the
; on-chip I/O stops and reading port B8 cuts the power. Lifting the handset,
; a ring or the clock brings the board up with a reset, so the program
; starts again from its first line. Returns if the handset is lifted or the
; line rings before that (in an update file a ring hands the phone to the
; stock firmware instead: RT_RINGS, put in by lib.rs).
RT_SLEEP:
        LD A,4
        LD (RT_STEADY),A
        LD A,6              ; a ring's bursts are 4 s apart
        LD (RT_SGAP),A
        XOR A
        LD (RT_SAWAY),A
        LD BC,0             ; C = looks that found the ring input away from its rest level
        LD D,C              ; D = looks that found it at rest (to 255)
        LD HL,RT_WOKE       ; the first SLEEP after the board was woken with the handset
        LD A,(HL)           ; down: a ring may be what woke it, and be ringing now. Its
        LD (HL),C           ; burst counts at once, so the stock firmware gets the call
        OR A                ; in the first ring (a level that moved and stayed comes
        JR Z,RT_SLEEPW      ; after a use of the phone, never here: SLEEP learns it then)
        LD D,3
RT_SLEEPW:
        IN A,(60h)
        AND 08h
        LD E,A              ; E = the ring input at the last look
RT_SLEEP0:
        XOR A
        LD (RT_SCHG),A
        LD B,100            ; one second
RT_SLEEP1:
        IN A,(60h)
        AND 08h
        CP E
        JR Z,RT_SLEEP6
        LD E,A
        LD A,1
        LD (RT_SCHG),A
RT_SLEEP6:
        ; a ring moves the input away from its rest level: 0.2 s away, once it
        ; has been seen at rest in this SLEEP. The stock firmware counts the
        ; ring input's changes (38BE and 3A8F), not its level: on a real phone
        ; the input had moved and stayed after a code was dialled, and taking
        ; that for a ring handed the phone to the stock firmware, which started
        ; the program again, over and over, with a click each time. A level that
        ; is away from the start and stays there is learned as the rest level
        ; instead (below).
        CALL RT_RINGNOW
        JR NZ,RT_SLEEP7
        INC D               ; at rest
        JR NZ,RT_SLEEP8
        DEC D
        JR RT_SLEEP8
RT_SLEEP7:
        LD A,1
        LD (RT_SAWAY),A
        LD A,D              ; away from rest: counted once it was seen at rest
        CP 3
        JR C,RT_SLEEP8
        INC C
        JR NZ,RT_SLEEP13
        DEC C
RT_SLEEP13:
        LD A,C
        CP 20
        JP NC,RT_RINGS
RT_SLEEP8:
        LD A,(RT_HOOK)
        OR A
        RET Z               ; lifted
        PUSH BC
        PUSH DE
        LD HL,1
        CALL RT_PAUSE
        POP DE
        POP BC
        DJNZ RT_SLEEP1
        LD A,(RT_RIDLE)
        CP 0A5h
        JR NZ,RT_SLEEP14
        LD A,(RT_RIDLE+1)
        CP E
        JR NZ,RT_SLEEP12    ; away from it: a ring's burst, or it rests there now
        LD A,(RT_SAWAY)     ; at its known rest level: off, unless it was away in
        OR A                ; this SLEEP (a ring woke the board in its burst: wait
        JR Z,RT_SLEEP9      ; for the next one, and give the stock firmware the phone
        LD HL,RT_SGAP       ; while that one rings)
        DEC (HL)
        JR NZ,RT_SLEEP0
        JR RT_SLEEP9
RT_SLEEP14:
        LD A,(RT_SCHG)
        OR A
        JR NZ,RT_SLEEP9     ; not known, and it changed: off with what is known
RT_SLEEP12:
        LD HL,RT_STEADY     ; steady at another level: a ring lasts 2 s, so after 4
        DEC (HL)            ; that's how it rests
        JR NZ,RT_SLEEP0
        LD A,E
        LD (RT_RIDLE+1),A
        LD A,0A5h
        LD (RT_RIDLE),A
RT_SLEEP9:
        CALL RT_REST
        LD B,7              ; only the hook, as stock (2DB1): the outputs going off
RT_SLEEP3:                  ; can look like a ring or a lift for a moment, and starting
        IN A,(60h)          ; again for that, over and over, clicks in the handset
        RRA
        JR C,RT_SLEEP5
        CALL RT_WAIT10
        DJNZ RT_SLEEP3
        JP 0000h            ; really lifted
RT_SLEEP5:
        LD HL,RT_DUDS
        INC (HL)            ; 0 after a use of the phone, then 1, then 2 and no more
        LD A,2
        CP (HL)
        JR NC,RT_SLEEP2
        LD (HL),A
RT_SLEEP2:
        IN A,(84h)
        AND 0Fh
        LD (RT_HOUR),A
        LD HL,5AA5h
        LD (RT_SLEPT),HL
RT_POWEROFF:                ; the last steps run in RAM: the latch change below swaps
        DI                  ; the EPROM's lower half in for an update image
        LD HL,RT_DOFFS
        CALL RT_DCOUNT
        LD HL,RT_OFF
        LD DE,RT_RXBUF
        LD BC,RT_OFFEND-RT_OFF
        LDIR
        JP RT_RXBUF
RT_OFF:                     ; runs in RAM, so only relative jumps
        LD A,01h
        OUT (0A4h),A        ; the board latch can be written
        LD A,02h
        LD (0005h),A        ; latch 02, as the stock firmware has it when it switches
        XOR A               ; off (an update image runs with 60h)
        OUT (0A4h),A
        LD A,20h
        OUT0 (3Fh),A        ; ICR: the on-chip I/O stopped
        LD HL,0             ; about half a second
RT_OFF1:
        IN A,(0B8h)         ; power off (stock 2DC1). A lift, a ring or the clock
        IN A,(0A0h)         ; brings the board up with a reset
        DEC HL
        LD A,H
        OR L
        JR NZ,RT_OFF1
        ; still running: the power didn't go off. A phone that resets itself
        ; here clicks over and over, so wait with the outputs at rest for the
        ; handset or a ring, then start through the EPROM, which also looks
        ; at the program button
        LD HL,RT_DFAIL
        INC (HL)
        JR NZ,RT_OFF2
        DEC (HL)
RT_OFF2:
        LD BC,0             ; B = looks in a row that found the handset lifted, C = ringing
        LD E,100            ; looks left in this second
RT_OFF3:
        LD HL,2800          ; 10 ms
RT_OFF4:
        DEC HL
        LD A,H
        OR L
        JR NZ,RT_OFF4
        IN A,(0A0h)
        IN A,(60h)
        LD D,A
        RRA
        JR C,RT_OFF5
        INC B               ; lifted
        LD A,B
        CP 7
        JR Z,RT_OFF7
        JR RT_OFF6
RT_OFF5:
        LD B,0
RT_OFF6:
        LD A,(RT_RIDLE)
        CP 0A5h
        JR NZ,RT_OFF8       ; the ring input's rest level isn't known: the handset only
        LD A,(RT_RIDLE+1)
        XOR D
        AND 08h
        JR Z,RT_OFF8
        INC C
        LD A,C
        CP 20
        JR Z,RT_OFF7        ; 0.2 s of ringing in this second
RT_OFF8:
        DEC E
        JR NZ,RT_OFF3
        JR RT_OFF2
RT_OFF7:
        XOR A
        OUT0 (3Fh),A        ; ICR as after a reset
        JP 0000h            ; the EPROM's start (an update image: the latch is 02)
RT_OFFEND:

; Called at the start, before anything on the board is switched on: when SLEEP
; had it off, the handset is down and the last two starts ended in SLEEP again
; with nobody lifting it, look for a lifted handset or a ring with the outputs
; left at rest, and if there's nothing switch off again. Switching them on and
; off clicks the relays, so a phone that keeps being woken would click for as
; long as it hangs there. The clock's hourly wake runs the program. Gives
; D' = the ring input's learned rest level (FFh: not known), HL' = RT_DUDS and
; RT_HOUR to keep, E' = 0 when the board comes from SLEEP, else 1.
RT_QUIET:
        LD HL,(RT_RIDLE)    ; the ring input's rest level, if this RAM holds one
        LD A,L
        CP 0A5h
        LD A,0FFh
        JR NZ,RT_QUIET0
        LD A,H
        AND 0F7h
        LD A,0FFh
        JR NZ,RT_QUIET0     ; not 00 or 08: not one this program learned
        LD A,H
RT_QUIET0:
        EXX
        LD D,A
        LD HL,00FFh
        LD E,1
        EXX
        ; Woken twice within 10 seconds with the handset down, and not by the
        ; clock: a ring (each ring wakes the board). On a real phone the ring
        ; input (port 60 bit 3) didn't move while the line rang, so SLEEP never
        ; saw the call: its counts showed 15 starts per call, all switched
        ; straight back off, none handed over. The time comes from the clock
        ; chip, which runs while the board is off. An update file hands the
        ; phone to the stock firmware (RT_RINGS), which answers; a ROM starts
        ; the program.
        IN A,(60h)
        RRA
        JR NC,RT_QUIETF     ; lifted
        IN A,(8Dh)
        AND 04h
        JR Z,RT_QUIETT      ; it wasn't the clock
        IN A,(84h)
        AND 0Fh
        LD HL,RT_HOUR
        CP (HL)
        JR NZ,RT_QUIETF     ; the clock's hourly wake
RT_QUIETT:
        CALL RT_SECS
        LD A,(RT_WAKEM)
        CP 0A5h
        JR NZ,RT_QUIETS     ; no wake to compare with
        PUSH HL
        LD DE,(RT_WAKET)
        OR A
        SBC HL,DE           ; seconds since the last wake ...
        JR NC,RT_QUIETP
        LD DE,3600          ; ... over the hour
        ADD HL,DE
RT_QUIETP:
        LD A,H
        OR A
        JR NZ,RT_QUIETN
        LD A,L
        CP 10
        JR NC,RT_QUIETN
        POP HL              ; a ring
        LD (RT_WAKET),HL    ; and the next ring's wake is compared with this one,
                            ; so every ring of the call is handed over: the stock
                            ; firmware switches off between rings and only counts
                            ; one 4 to 7 seconds after the last it counted (C54A,
                            ; 3ACB), so handing it every other ring (12 seconds
                            ; apart) started its count again each time
        CALL RT_RINGS       ; an update file doesn't come back
        LD B,1              ; a ROM runs the program for it
        JR RT_QUIETH
RT_QUIETN:
        POP HL
RT_QUIETS:
        LD (RT_WAKET),HL
        LD A,0A5h
        LD (RT_WAKEM),A
        JR RT_QUIETG
RT_QUIETF:
        XOR A
        LD (RT_WAKEM),A
RT_QUIETG:
        LD B,0
RT_QUIETH:
        ; (checked before this: a ring that SLEEP itself handed over comes
        ; after the start-up cleared RT_SLEPT, and the next ring must still go)
        LD HL,(RT_SLEPT)
        LD DE,5AA5h
        OR A
        SBC HL,DE
        RET NZ              ; power-up, a reset, or the stock firmware was here
        EXX
        LD HL,(RT_DUDS)
        LD E,0
        EXX
        LD A,B
        OR A
        RET NZ
        LD A,(RT_DUDS)
        CP 2
        RET C
        IN A,(8Dh)
        AND 04h
        JR Z,RT_QUIET1      ; it wasn't the clock
        IN A,(84h)
        AND 0Fh
        LD HL,RT_HOUR
        CP (HL)
        RET NZ              ; a new hour
RT_QUIET1:
        LD BC,6400h         ; B = 100 looks, C = how many found it ringing
        LD D,C              ; D = how many in a row found the handset lifted
RT_QUIET2:
        IN A,(0A0h)
        IN A,(60h)
        RRA
        JR C,RT_QUIET4
        INC D
        LD A,D
        CP 7
        RET Z               ; lifted
        JR RT_QUIET3
RT_QUIET4:
        LD D,0
        CALL RT_RINGNOW
        JR Z,RT_QUIET3
        INC C
        LD A,C
        CP 20
        RET Z               ; a real ring, not a flicker
RT_QUIET3:
        CALL RT_WAIT10
        LD A,B
        CP 71
        JR NZ,RT_QUIET5
        LD A,C
        OR D
        JR Z,RT_QUIET6      ; 0.3 s, no ring at all and the handset down
RT_QUIET5:
        DJNZ RT_QUIET2
RT_QUIET6:
        LD HL,RT_DQUIET
        CALL RT_DCOUNT
        CALL RT_CLOCKOFF
        JP RT_POWEROFF

RT_RINGS:                   ; a ring while SLEEP looks: back to the program
        RET

RT_SECS:                    ; HL = seconds into the hour, from the clock chip. Changes A, DE
        IN A,(83h)          ; tens of minutes
        AND 0Fh
        LD L,A
        ADD A,A
        ADD A,A
        ADD A,L
        ADD A,A
        LD L,A
        IN A,(82h)          ; minutes
        AND 0Fh
        ADD A,L
        LD L,A
        LD H,0
        ADD HL,HL
        ADD HL,HL
        LD D,H
        LD E,L              ; 4 x minutes
        ADD HL,HL
        ADD HL,HL
        ADD HL,HL
        ADD HL,HL           ; 64 x minutes
        OR A
        SBC HL,DE           ; 60 x minutes
        IN A,(81h)          ; tens of seconds
        AND 0Fh
        LD E,A
        ADD A,A
        ADD A,A
        ADD A,E
        ADD A,A
        LD E,A
        IN A,(80h)          ; seconds
        AND 0Fh
        ADD A,E
        LD E,A
        LD D,0
        ADD HL,DE
        RET

; HOUR and MINUTE: HL = the clock chip's hour (0-23) or minute (0-59), from
; its two digits at ports C (units) and C+1 (tens), read until two reads
; agree (a digit turning over between the reads is read again). Changes A, B, DE
RT_HOURS:
        LD C,84h
        JR RT_CLOCK2
RT_MINS:
        LD C,82h
RT_CLOCK2:
        LD B,0
RT_CLOCK3:
        CALL RT_CLOCK4
        LD E,A
        CALL RT_CLOCK4
        CP E
        JR NZ,RT_CLOCK3
        LD L,A
        LD H,B
        RET
RT_CLOCK4:                  ; A = the two digits as a number
        INC C
        IN A,(C)            ; tens (in 24-hour time the hour's bit 2 is 0)
        DEC C
        AND 07h
        LD D,A
        ADD A,A
        ADD A,A
        ADD A,D
        ADD A,A
        LD D,A
        IN A,(C)            ; units
        AND 0Fh
        ADD A,D
        RET

RT_RINGNOW:                 ; NZ while the ring input is away from its rest level. Changes A
        PUSH HL
        LD HL,RT_RIDLE+1
        IN A,(60h)
        XOR (HL)
        AND 08h
        POP HL
        RET

RT_WAIT10:                  ; about 10 ms without the timer. Changes A and HL
        LD HL,2800
RT_WAIT11:
        DEC HL
        LD A,H
        OR L
        JR NZ,RT_WAIT11
        RET
RT_REST:                ; interrupts, timers, DMA and modem off, the outputs at rest
        DI
        XOR A
        OUT0 (10h),A        ; the timers off
        OUT0 (30h),A        ; DMA off
        OUT0 (04h),A
        LD A,(RT_LINE)
        OR A
        CALL NZ,RT_LINEOFF
        CALL RT_MODEMOFF
        XOR A
        OUT (0A0h),A        ; the outputs at rest (stock B0D1-B11D)
        OUT (0A1h),A
        OUT (0A3h),A
        OUT (0A4h),A
        OUT (61h),A
        OUT (0A2h),A
        LD A,0A1h
        OUT (60h),A
        LD C,0              ; A8 bits that stay on, by the board's straps
        IN A,(0A3h)
        AND 80h
        JR Z,RT_REST2
        IN A,(40h)
        AND 20h
        JR NZ,RT_REST2
        SET 7,C
RT_REST2:
        IN A,(40h)
        AND 40h
        JR Z,RT_REST3
        SET 2,C
RT_REST3:
        LD A,C
        OR 10h
        OUT (0A8h),A        ; bit 4 goes last, on its own (stock B118-B11D)
        LD A,C
        OUT (0A8h),A
RT_CLOCKOFF:
        LD A,0Eh
        OUT (8Eh),A         ; MSM6242 CE: one pulse an hour
        XOR A
        OUT (8Dh),A
        RET

; ---- the modem's registers ----
RT_MODEMSEL:            ; choose register B (RTS0 low, then high, first: stock 9EBF)
        IN0 A,(00h)
        AND 0EFh
        OUT0 (00h),A
        OR 10h
        OUT0 (00h),A
        LD A,B
        OUT (0C1h),A
        RET
RT_MODEMSET:            ; register B = C
        CALL RT_MODEMSEL
        LD A,C
        OUT (0C2h),A
        RET
RT_MODEMOFF:            ; reset it: no carrier, no tones
        LD BC,0104h
        CALL RT_MODEMSET    ; CR1: reset
        LD BC,0000h
        JR RT_MODEMSET      ; CR0: off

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
        LD A,(RT_MUTE)
        OR A
        JR Z,RT_TIMER1
        DEC A
        LD (RT_MUTE),A
        JR NZ,RT_TIMER1
        OUT (0A2h),A        ; the codec has settled: unmute
RT_TIMER1:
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
        AND 01h
        ; a moved handset is believed after 7 ticks in a row (the stock firmware
        ; looks again after 4 of its 1/64 s ticks, 38CF and 38DA): the switch
        ; bounces, and flickers when the line goes on or off
        LD HL,RT_HOOK
        CP (HL)
        LD HL,RT_HOOKCNT
        JR Z,RT_SCANH       ; not moved
        LD A,(RT_HOOKHOLD)
        OR A
        JR NZ,RT_SCANH
        INC (HL)
        LD A,(HL)
        CP 7
        JR NZ,RT_SCANL
        LD (HL),0
        LD A,B
        AND 01h
        CALL RT_HOOKED
        JR RT_SCANL
RT_SCANH:
        LD (HL),0
RT_SCANL:
        LD HL,RT_HOOKHOLD
        LD A,(HL)
        OR A
        JR Z,RT_SCANW
        DEC (HL)
RT_SCANW:
        LD HL,RT_LINEWAIT
        LD A,(HL)
        OR A
        JR Z,RT_SCAN0
        DEC (HL)
        CALL Z,RT_LINESTEP
RT_SCAN0:
        LD A,(RT_RIDLE+1)
        XOR B
        AND 08h
        LD HL,RT_RUNG
        JR Z,RT_SCANR
        LD (HL),3           ; ringing: remembered for 5 to 8 s
RT_SCANR:
        LD A,(RT_TICKS)
        OR A
        JR NZ,RT_SCANR1
        OR (HL)
        JR Z,RT_SCANR1
        DEC (HL)
RT_SCANR1:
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
        LD A,(RT_A0)
        BIT 3,A
        JR Z,RT_SCAN1
        BIT 1,A
        JR NZ,RT_SCAN1      ; in a call: the earpiece stays on the line
        AND 0F7h            ; the first key stops the dial tone
        LD (RT_A0),A
        OUT (0A0h),A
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
        LD HL,(RT_TICKS)    ; when it arrived (COINTICKS)
        LD (RT_COINT),HL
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
        LD A,(RT_HOOK)
        OR A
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
        LD A,(RT_HOOK)
        OR A
        LD HL,0
        RET NZ
        DEC HL
        RET

RT_ONHOOK:
        LD A,(RT_HOOK)
        OR A
        LD HL,0
        RET Z
        DEC HL
        RET

RT_RINGING:
        CALL RT_RINGNOW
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
; As the stock firmware does when PNM Plus calls: port B0 takes the line and
; A8 bit 0 puts the modem on it while the handset is down, the 73K212 gets CR0 = 32h
; (transmitter on) and CR1 = 04h, and ASCI0 runs 8N1 with a receive
; interrupt (CNTLA0 = 74h, CNTLB0 = 06h, the stock firmware's values).
RT_ANSWER:
        DI
        CALL RT_SEQSTOP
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
        LD BC,0104h
        CALL RT_MODEMSET    ; CR1
        LD BC,0032h
        CALL RT_MODEMSET    ; CR0: transmitter on
        CALL RT_LINEON      ; take the line
        LD A,(RT_A8)
        OR 1
        LD (RT_A8),A
        OUT (0A8h),A        ; the modem on it
        RET

RT_HANGUP:
        LD A,(RT_A8)
        AND 0FEh
        LD (RT_A8),A
        OUT (0A8h),A        ; the modem off the line
        LD A,(RT_HOOK)
        OR A
        JR NZ,RT_HANGUP1    ; handset down: let go of the line
        IN0 A,(00h)
        AND 20h
        JR Z,RT_HANGUP2     ; lifted, and the modem wasn't on: the line is the handset's
        LD A,100
        LD (RT_LINEWAIT),A  ; lifted during the modem's call: a second off the line,
RT_HANGUP1:                 ; then back on it for dial tone
        CALL RT_LINEOFF
RT_HANGUP2:
        LD BC,0030h
        CALL RT_MODEMSET    ; CR0: transmitter off
        DI
        LD A,10h
        OUT0 (00h),A        ; ASCI0 off (RTS0 stays high)
        XOR A
        OUT0 (04h),A        ; no receive interrupt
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
        LD B,2
        CALL RT_MODEMSEL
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
; The stock firmware's steps (D31D, its table at D331). The relay works on a
; charge taken from the telephone line, so the line is taken and the charge
; made first (RT_LINESTEP), unless that was done when the handset was lifted.
; Then A2 bit 2 is pulsed, and A1 bit 3 held for 190 ms with bit 2 saying
; where the coins go. With the handset down the line is let go of at that
; moment; with it up the phone stays on it, as the stock firmware does when it
; collects in a call.
RT_COLLECT:
        LD A,0Ch
        JR RT_RELAY
RT_REFUND:
        LD A,08h
RT_RELAY:
        PUSH AF
RT_RELAY1:
        DI
        LD A,(RT_LINEWAIT)
        OR A
        JR Z,RT_RELAY2
        EI
        HALT                ; the handset was just lifted: let that finish
        JR RT_RELAY1
RT_RELAY2:
        INC A
        LD (RT_KEEP),A
        LD A,(RT_CHARGED)
        OR A
        JR NZ,RT_RELAY4
        LD A,(RT_HOOK)
        OR A
        JR Z,RT_RELAY2A
        EI                  ; just hung up: 2 s off the line first, so the call really
RT_RELAYW:                  ; ends. Stock waits 0.5 s, which a line can take for a
        LD HL,(RT_TICKS)    ; hook flash: the call is held, not ended. Counted from
        LD DE,(RT_OFFAT)    ; letting go, so a PAUSE after the hang-up counts too
        OR A
        SBC HL,DE
        LD DE,200
        OR A
        SBC HL,DE
        JR NC,RT_RELAYW1
        HALT
        JR RT_RELAYW
RT_RELAYW1:
        DI
RT_RELAY2A:
        LD A,1
        LD (RT_LINE),A
        CALL RT_CHARGE
RT_RELAY3:
        EI
        HALT
        LD A,(RT_LINEWAIT)
        OR A
        JR NZ,RT_RELAY3
        LD HL,90
        CALL RT_PAUSE
        IN A,(0B0h)
        LD HL,20
        CALL RT_PAUSE
RT_RELAY4:
        EI
        LD A,(RT_MUTE)
        OR A
        JR Z,RT_RELAY5
        HALT                ; a prompt just ended: it still uses A2
        JR RT_RELAY4
RT_RELAY5:
        LD A,(RT_A1)
        OUT (0A1h),A
        LD A,04h
        OUT (0A2h),A
        LD HL,20
        CALL RT_PAUSE
        XOR A
        OUT (0A2h),A
        LD HL,20
        CALL RT_PAUSE
        POP AF
        LD HL,RT_A1
        OR (HL)             ; the line setting (bits 0-1) stays
        DI
        OUT (0A1h),A        ; rising bit 3 works the relay
        CALL RT_DROP
        EI
        LD HL,190
        CALL RT_PAUSE
        LD A,(RT_A1)
        OUT (0A1h),A
        LD HL,0
        LD (RT_CREDIT),HL
        DI
        XOR A
        LD (RT_CHARGED),A
        LD (RT_KEEP),A
        LD A,(RT_LINE)
        OR A
        CALL NZ,RT_DROP     ; hung up meanwhile
        LD A,(RT_LINE)
        LD HL,RT_HOOK
        OR (HL)
        CALL Z,RT_GETLINE   ; lifted meanwhile
        EI
        RET

; CHARGE: charge the coin relay now, with the handset up, staying on the
; line (the same steps as at a lift, less letting go of the line). A program
; with CHARGE isn't charged at every lift; COLLECT and REFUND still charge
; first if it hasn't been. Does nothing with the handset down or once charged.
RT_CHARGENOW:
        DI
        LD A,(RT_LINEWAIT)
        OR A
        JR Z,RT_CHGN1
        EI
        HALT                ; the handset was just lifted: let that finish
        JR RT_CHARGENOW
RT_CHGN1:
        LD A,(RT_CHARGED)
        LD HL,RT_HOOK
        OR (HL)
        JR NZ,RT_CHGN9
        INC A
        LD (RT_KEEP),A
        LD (RT_LINE),A
        CALL RT_CHARGE
RT_CHGN2:
        EI
        HALT
        LD A,(RT_LINEWAIT)
        OR A
        JR NZ,RT_CHGN2
        LD HL,90
        CALL RT_PAUSE
        IN A,(0B0h)
        LD HL,20
        CALL RT_PAUSE
        DI
        XOR A
        LD (RT_KEEP),A
        LD A,(RT_HOOK)
        OR A
        JR Z,RT_CHGN9
        XOR A               ; hung up meanwhile: let go of the line
        LD (RT_CHARGED),A
        CALL RT_DROP
RT_CHGN9:
        EI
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
        LD A,(RT_LINE)
        OR A
        JR NZ,RT_DIAL0
        LD A,(RT_HOOK)      ; not on the line yet (handset down or just lifted)
        LD C,A
RT_DIALW:
        LD A,(RT_LINEWAIT)
        OR A
        JR Z,RT_DIALW1
        HALT                ; on its way
        JR RT_DIALW
RT_DIALW1:
        LD A,(RT_HOOK)
        CP C
        JR NZ,RT_DIAL0      ; hung up meanwhile: leave the line alone
        PUSH HL
        CALL RT_LINEON      ; take it, and leave time for dial tone
        LD HL,2000
        CALL RT_PAUSE
        POP HL
RT_DIAL0:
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
        ; the call's speech path, as the stock firmware sets it once a number
        ; is dialled (its codes 28h and 0Fh, 2C4C and 2C60): A0 bit 3 the line
        ; to the earpiece, bits 0-1 the mouthpiece to the line (A0 = 0Bh), and
        ; port 60 bit 2 on, as its prompts leave it for the rest of a call
        LD A,(RT_HOOK)
        OR A
        RET NZ              ; dialled with the handset down: no one to talk
RT_TALK:
        DI
        LD A,(RT_A0)
        OR 0Bh
        LD (RT_A0),A
        OUT (0A0h),A
        LD A,(RT_P60)
        OR 04h
        LD (RT_P60),A
        OUT (60h),A
        EI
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
        LD C,A
        LD B,3
        CALL RT_MODEMSET    ; tone register
        LD BC,0032h
        CALL RT_MODEMSET    ; CR0: transmitter on
        LD HL,90
        CALL RT_PAUSE
        LD BC,0030h
        CALL RT_MODEMSET    ; transmitter off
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

RT_MUL:                 ; HL = HL * DE (its low 16 bits, so signed values work too)
        ; with the Z180's 8 x 8 multiply: HL * DE = L*E + 256 * (H*E + L*D),
        ; the H*D part falling off the top. DE is kept.
        LD B,H
        LD C,E
        MLT BC              ; H * E
        LD A,C
        LD B,L
        LD C,D
        MLT BC              ; L * D
        ADD A,C             ; the low byte of H*E + L*D
        LD H,L
        LD L,E
        MLT HL              ; L * E
        ADD A,H
        LD H,A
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

RT_AND:                 ; HL = HL AND DE
        LD A,L
        AND E
        LD L,A
        LD A,H
        AND D
        LD H,A
        RET

RT_OR:                  ; HL = HL OR DE
        LD A,L
        OR E
        LD L,A
        LD A,H
        OR D
        LD H,A
        RET

RT_XOR:                 ; HL = HL XOR DE
        LD A,L
        XOR E
        LD L,A
        LD A,H
        XOR D
        LD H,A
        RET

RT_NOT:                 ; HL = NOT HL
        LD A,H
        CPL
        LD H,A
        LD A,L
        CPL
        LD L,A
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

RT_SEQ:                 ; HL = true when the texts at HL and DE are equal, Z set too
                        ; (the compiler jumps on Z: keep it so)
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

; SAY n, 2: prompt B from the program's own table (PROMPT n, "file.wav"),
; 3 words each: start, length, the physical 64 KB bank it is in
RT_SAYOWN:
        LD A,B
        CP RT_VCOUNT
        RET NC              ; not one of them
        LD L,A
        LD H,0
        LD D,H
        LD E,L
        ADD HL,HL
        ADD HL,DE
        ADD HL,HL           ; 6 bytes each
        LD DE,RT_VTAB
        ADD HL,DE
        LD E,(HL)
        INC HL
        LD D,(HL)
        INC HL
        LD C,(HL)
        INC HL
        LD B,(HL)
        INC HL
        LD A,B
        OR A
        JR NZ,RT_SAYOWN1
        LD A,C
        CP 2
        RET C               ; not given
RT_SAYOWN1:
        LD A,(HL)
        JP RT_SAY1

; where an upgrade image's program starts (it flows around the SAY block)
RT_FREE:

; ---- voice prompts ----
; The stock firmware's prompt routine starts at 63A3h with the prompt number
; in A; the emulator watches that address to show which prompt is playing,
; so SAY lives there too.
        ORG 63A3h
RT_SAY:                 ; A = prompt number (H = 0), E = voice ROM page 0 / 1
        LD B,A
        PUSH HL             ; SAY n, page, most: when to break the prompt off
        LD HL,(RT_SAYMAX)
        LD A,H
        OR L
        JR Z,RT_SAY0
        PUSH DE
        LD DE,(RT_TICKS)
        ADD HL,DE
        POP DE
RT_SAY0:
        LD (RT_SAYEND),HL
        LD HL,0
        LD (RT_SAYMAX),HL
        POP HL
        LD A,H
        OR A
        RET NZ
        LD A,B
        CP 128
        RET NC
        BIT 1,E
        JP NZ,RT_SAYOWN     ; page 2: one of the program's own prompts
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
        JR NZ,RT_SAY0V
        LD A,C
        CP 2
        RET C               ; empty entry
RT_SAY0V:
        LD A,1              ; the voice ROM: physical 1xxxx
RT_SAY1:                    ; DE = start, BC = length, A = its physical 64 KB bank
        OUT0 (2Ah),A
        OUT0 (28h),E        ; DMA 1 source
        OUT0 (29h),D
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
        LD A,(RT_HOOK)
        LD (RT_SAYHOOK),A
        ; the stock firmware's switching for a prompt (6370-6479): the codec
        ; muted while it starts, the line muted (A8 bit 3), the handset on it
        DI
        XOR A
        OUT (0A0h),A
        LD A,1
        OUT (0A2h),A
        LD A,2
        LD (RT_MUTE),A
        LD A,(RT_A8)
        OR 08h
        LD (RT_A8),A
        OUT (0A8h),A
        LD A,55h
        OUT (40h),A         ; silence, to a CVSD codec
        XOR A
        OUT (61h),A
        LD A,(RT_P60)
        LD (RT_SAYP60),A
        AND 0FEh
        OR 24h
        LD (RT_P60),A
        OUT (60h),A
        EI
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
        LD HL,(RT_SAYEND)
        LD A,H
        OR L
        JR Z,RT_SAY6
        LD DE,(RT_TICKS)
        SCF
        SBC HL,DE           ; negative once the time is up
        JP M,RT_SAYCUT
RT_SAY6:
        LD A,(RT_SAYHOOK)
        OR A
        JR NZ,RT_SAY2       ; began on hook: play it all
        LD A,(RT_HOOK)
        OR A
        JR Z,RT_SAY2
RT_SAYCUT:
        LD A,10h
        OUT0 (30h),A        ; the handset was hung up (or the time is up): stop
RT_SAY3:
        IN0 A,(10h)
        AND 11h             ; timer 1 off, and its output pin (A18/TOUT) back to an
        OUT0 (10h),A        ; address line, as before the prompt (15h left it TOUT)
        ; ... and back (64B6-64E2)
        DI
        XOR A
        OUT (40h),A
        LD A,1
        OUT (0A2h),A        ; muted while the codec stops
        LD A,3
        LD (RT_MUTE),A
        LD A,(RT_A8)
        AND 0F7h
        LD (RT_A8),A
        OUT (0A8h),A
        LD A,92h
        OUT (61h),A
        LD A,(RT_HOOK)
        OR A
        LD A,0A1h           ; hung up: at rest
        JR NZ,RT_SAY4
        LD A,(RT_A0)
        BIT 1,A
        JR NZ,RT_SAY5       ; in a call: back to talking (stock 659A puts A0 back whole)
        AND 0F7h
RT_SAY5:
        LD (RT_A0),A
        OUT (0A0h),A        ; the keypad listens again
        LD A,(RT_SAYP60)    ; port 60 as before the prompt: OR A1h (stock 64BA) left
RT_SAY4:                    ; bit 2 on (A5h) for as long as the handset stayed up
        LD (RT_P60),A
        OUT (60h),A
        EI
        RET

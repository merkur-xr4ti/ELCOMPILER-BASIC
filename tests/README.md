# Test data

`tz80.asm` is SDCC's own test of its Z80 / HD64180 assembler (sdas/asz80/tz80.asm
in the SDCC sources, part of Alan R. Baldwin's ASxxxx, GPL v3), kept here unchanged.
It lists every instruction with the bytes it must assemble to. The unit test
`asm::tests::sdcc_tz80_encodings` reads it at build time, turns each Z80 and
HD64180 line into ELCOMPILER's Zilog syntax, and checks that every instruction
ELCOMPILER's assembler takes gives exactly those bytes. It's used only by the tests,
never built into ELCOMPILER or the ROMs it makes.

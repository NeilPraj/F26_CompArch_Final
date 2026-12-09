# B2: Multiply a*b by shift-and-add.  (Reconstructed from programs/B2/program.hex)
# Inputs : a = Mem[0], b = Mem[1]   Output: product in r14 and stored to Mem[2]
# Test   : 13 * 11 -> 143 (0x008F)
# main passes a, b in r12, r13 (callee sees r0, r1); mul returns in r2 (caller's r14).
# Relies on r4 = 0 at reset as the data base.
                               # addr  hex
main:   LD   r12, 0(r4)        # 0x00  5C40  a
        CAL  mul               # 0x01  C005
        LD   r13, 1(r4)        # 0x02  5D41  delay slot: b (caller's window)
        ST   r14, 2(r4)        # 0x03  6E42  Mem[2] = a*b  (RET lands here)
        HALT                   # 0x04  F000

mul:    LI   r5, 1             # 0x05  8501  bit mask
        LI   r2, 0             # 0x06  8200  acc = 0
loop:   AND  r6, r1, r5        # 0x07  0615  low bit of b
        SRL  r1, r1            # 0x08  2110  b >>= 1   (also the AND->BEQZ gap)
        BEQZ r6, skip          # 0x09  9603  +3
        NOP                    # 0x0A  0000  delay slot
        ADD  r2, r2, r0        # 0x0B  1220  acc += a
skip:   BNEZ r1, loop          # 0x0C  A1FB  -5
        SLL  r0, r0            # 0x0D  1000  delay slot: a <<= 1 (ADD r0, r0, r0)
        RET                    # 0x0E  D000
        NOP                    # 0x0F  0000  delay slot

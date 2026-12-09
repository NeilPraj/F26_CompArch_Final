# B3: Function call, a*b + c*d
# Calls mul (B2's subroutine, unchanged) from two different call sites.
#
# Inputs : a = Mem[0], b = Mem[1], c = Mem[2], d = Mem[3] (programs/B3/data.hex)
# Output : result in r5 and stored to Mem[4]
# Test   : 6*7 + 5*9 -> 87 (0x0057)
#
# Calling convention: args in r12, r13 (callee sees r0, r1), product back in r14
# (callee's r2). main's r4/r5 are locals in window 0, so mul can't touch them and
# nothing has to be saved. Relies on r4 = 0 at reset as the data base, like B2.
# The CAL delay slot loads the second argument (runs in main's window).
# mul's first instruction doesn't read r1, so the slot -> callee gap is safe.

main:   LD   r12, 0(r4)     # 0x00  a
        CAL  mul            # 0x01  call site 1
        LD   r13, 1(r4)     # 0x02  delay slot: b
        ADDI r5, r14, 0     # 0x03  r5 = a*b  (MOV; r14 is overwritten by the next call)
        LD   r12, 2(r4)     # 0x04  c
        CAL  mul            # 0x05  call site 2
        LD   r13, 3(r4)     # 0x06  delay slot: d
        ADD  r5, r5, r14    # 0x07  r5 = a*b + c*d
        NOP                 # 0x08  hazard gap: ST reads r5
        ST   r5, 4(r4)      # 0x09  Mem[4] = result
        HALT                # 0x0A

# ---- mul: r2 = r0 * r1 by shift-and-add (identical to B2) ----
mul:    LI   r5, 1          # 0x0B  bit mask
        LI   r2, 0          # 0x0C  acc
loop:   AND  r6, r1, r5     # 0x0D  test low bit of b
        SRL  r1, r1         # 0x0E  b >>= 1
        BEQZ r6, skip       # 0x0F  +3
        NOP                 # 0x10  delay slot
        ADD  r2, r2, r0     # 0x11  acc += a
skip:   BNEZ r1, loop       # 0x12  -5
        SLL  r0, r0         # 0x13  delay slot: a <<= 1  (ADD r0, r0, r0)
        RET                 # 0x14
        NOP                 # 0x15  delay slot

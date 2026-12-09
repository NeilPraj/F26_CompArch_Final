# B4: Dot product of two 4-element vectors, sum of x[i]*y[i]
# Calls mul (B2's subroutine, unchanged) once per element, from inside a loop.
#
# What it shows: main's loop counter (r4), running sum (r5) and pointer (r6) are
# locals in window 0, so they survive all four calls with zero save/restore
# instructions and no stack. A flat register file would need either a careful
# register split or spills. Honest cost: the call depth limit is 3, and every
# CAL/RET still costs a delay slot (filled here with the y[i] load and a NOP in mul).
#
# Inputs : x[0..3] = Mem[0..3], y[0..3] = Mem[4..7] (programs/B4/data.hex)
# Output : result in r5 and stored to Mem[8]
# Test   : x = 3, 14, 7, 9   y = 11, 2, 13, 6
#          33 + 28 + 91 + 54 = 206 (0x00CE)

        LI   r4, 4          # 0x00  count = 4
        LI   r6, 0          # 0x01  ptr = 0
        LI   r5, 0          # 0x02  sum = 0
loop:   LD   r12, 0(r6)     # 0x03  arg0 = x[i]
        CAL  mul            # 0x04
        LD   r13, 4(r6)     # 0x05  delay slot: arg1 = y[i]
        ADDI r4, r4, -1     # 0x06  count--       (return lands here)
        ADDI r6, r6, 1      # 0x07  ptr++         (gap between count-- and BNEZ)
        BNEZ r4, loop       # 0x08  -5
        ADD  r5, r5, r14    # 0x09  delay slot: sum += x[i]*y[i]
        NOP                 # 0x0A  hazard gap: ST reads r5
        ST   r5, 8(r4)      # 0x0B  Mem[8] = sum (r4 is 0 here)
        HALT                # 0x0C

# ---- mul: r2 = r0 * r1 by shift-and-add (identical to B2) ----
mul:    LI   r5, 1          # 0x0D  bit mask (mul's own r5, not main's)
        LI   r2, 0          # 0x0E  acc
mloop:  AND  r6, r1, r5     # 0x0F
        SRL  r1, r1         # 0x10
        BEQZ r6, skip       # 0x11  +3
        NOP                 # 0x12  delay slot
        ADD  r2, r2, r0     # 0x13
skip:   BNEZ r1, mloop      # 0x14  -5
        SLL  r0, r0         # 0x15  delay slot
        RET                 # 0x16
        NOP                 # 0x17  delay slot

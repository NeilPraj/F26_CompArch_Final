# B1: Array sum
# Sums the 8 unsigned words at Mem[0..7].
#
# Inputs : Mem[0..7] (programs/B1/data.hex, one word per line)
# Output : sum left in r5 and stored to Mem[8]
# Test   : 3, 14, 7, 0, 15, 9, 2, 11 -> 61 (0x003D)
#
# Pipeline rules followed:
#   - one instruction between a producer and its consumer (loads included)
#   - BNEZ has one delay slot that always executes (used for the ADD)

        LI   r4, 8          # 0x00  count = 8
        LI   r6, 0          # 0x01  ptr = 0 (data base)
        LI   r5, 0          # 0x02  sum = 0
loop:   LD   r7, 0(r6)      # 0x03  r7 = Mem[ptr]
        ADDI r4, r4, -1     # 0x04  count--          (also the gap between LD r7 and its use)
        ADDI r6, r6, 1      # 0x05  ptr++
        BNEZ r4, loop       # 0x06  -3
        ADD  r5, r5, r7     # 0x07  delay slot: sum += Mem[ptr]
        NOP                 # 0x08  hazard gap: ST reads r5 written by the slot
        ST   r5, 8(r4)      # 0x09  Mem[8] = sum (r4 is 0 here, the loop ran it down)
        HALT                # 0x0A

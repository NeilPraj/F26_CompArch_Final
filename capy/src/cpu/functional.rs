use crate::{cpu::Cpu, error::SimError, exec::{Effect::{self}, Transfer, Window, apply, execute, read_operands}, isa::{decode}};

pub struct FunctionalCpu {
    cpu : Cpu,
    halted: bool,
    pending: Option<Transfer>
}

impl FunctionalCpu {
    pub fn new(cpu : Cpu) -> Self {
        Self { cpu: cpu, halted: false, pending: None} }
    #[cfg(test)]
    pub fn load_program(&mut self, program : &[u16]) {
        self.cpu.imem[..program.len()].copy_from_slice(program);
    }

    #[cfg(test)]
    pub fn load_memory(&mut self, mem : &[u16]) {
        self.cpu.dmem[..mem.len()].copy_from_slice(mem);
    }

    #[cfg(test)]
    pub fn cpu(&self) -> &Cpu {
        &self.cpu
    }

    pub fn halted(&self) -> bool {
        self.halted
    }

    pub fn dump(&self){
        self.cpu.dump();
    }
    
    pub fn step(&mut self) -> Result<(), SimError> {
        if self.halted {
            return Err(SimError::StepWhileHalted { pc: self.cpu.pc() });
        } //Don't clock the CPU while halted. 
        
        let slot_of = self.pending.take();

        let pc = self.cpu.pc();
        let instr = decode(self.cpu.fetch(self.cpu.pc()))?;
        if slot_of.is_some() && instr.is_transfer(){
           return Err(SimError::BranchInDelaySlot { pc });
        }
        let (a, b, dest) = read_operands(instr, &self.cpu);
        let effect = execute(instr, self.cpu.pc(), a, b, dest);
        apply(effect, &mut self.cpu);

        if effect == Effect::Halt {
            self.halted = true;
        }
        self.pending = effect.transfer();
        match slot_of {
            Some(t) => {
                match t.window {
                    Window::Stay => {},
                    Window::Push => self.cpu.push_window()?,
                    Window::Pop => self.cpu.pop_window()?,
                }
                self.cpu.set_pc(t.target);
            }
            None => {
                self.cpu.set_pc(pc.wrapping_add(1));
            }
        }
        self.cpu.stats.retired += 1; 
        self.cpu.stats.cycles += 1; 
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;


    fn run(program: &[u16], data: &[u16]) -> FunctionalCpu {
        let base = Cpu::new(); 
        let mut fcpu = FunctionalCpu::new(base);
        fcpu.load_program(program);
        fcpu.load_memory(data);
        for _ in 0..1000 {
            if fcpu.halted {
                return fcpu;
            }
            fcpu.step().unwrap();
        }
        panic!("program did not halt within 1000 steps");
    }

    fn run_until_err(program: &[u16]) -> SimError {
        let base = Cpu::new(); 
        let mut fcpu = FunctionalCpu::new(base);
        fcpu.load_program(program);
        for _ in 0..1000 {
            if let Err(e) = fcpu.step() {
                return e;
            }
        }
        panic!("program never errored within 1000 steps");
    }

    #[test]
    fn fetch_reads_imem() {
        let base = Cpu::new(); 
        let mut fcpu = FunctionalCpu::new(base);
        fcpu.load_program(&[0x2641]);
        assert_eq!(fcpu.cpu.fetch(0), 0x2641);
    }

    #[test]
    fn pc_advances() {
        let base = Cpu::new(); 
        let mut fcpu = FunctionalCpu::new(base);
        fcpu.load_program(&[0x0000, 0x0000, 0x0000]); // three NOPs
        fcpu.step().unwrap();
        fcpu.step().unwrap();
        assert_eq!(fcpu.cpu.pc(), 2);
    }


    #[test]
    fn loads_program_functional() {
        let base = Cpu::new(); 
        let mut fcpu = FunctionalCpu::new(base);
        let program: [u16; 3] = [0x1234, 0x5678, 0xF000];
        fcpu.load_program(&program);
        for i in 0..program.len() {
            assert_eq!(fcpu.cpu.imem[i], program[i], "mismatch at address {i}");
        }
    }

    #[test]
    fn loads_memory_functional(){
        let base = Cpu::new(); 
        let mut fcpu = FunctionalCpu::new(base);
        let data : [u16; 3] = [0x0001, 0x0002, 0x0003]; 
        fcpu.load_memory(&data);
        for i in 0..data.len() {
            assert_eq!(fcpu.cpu.dmem[i], data[i], "mismatch at address {i}");
        }
    }

    #[test]
    fn li_test(){
        let base = Cpu::new(); 
        let mut fcpu = FunctionalCpu::new(base);
        let program: [u16; 9] = [
            0x8480, 0x857F, 0x8680, 0x877F,//alternating -128 + 127
            0x8880, 0x897F, 0x8A80, 0x8B7F,
            0xF000, // HALT
        ];
        fcpu.load_program(&program);
        for _ in 0 .. program.len() {
            fcpu.step().unwrap(); 
        }
        for i in 4..=11 {
            let expected = if i % 2 == 0 { 0xFF80 } else { 0x007F };
            assert_eq!(fcpu.cpu.reg(i), expected, "Mismatch at r{i}");
        }
    }

    #[test]
    fn add_and_test() {
        let base = Cpu::new(); 
        let mut fcpu = FunctionalCpu::new(base);
        let program: [u16; 5] = [
            0x845A, // LI  r4, 90       r4 = 0x005A
            0x853C, // LI  r5, 60       r5 = 0x003C
            0x1645, // ADD r6, r4, r5   r6 = 0x0096
            0x0745, // AND r7, r4, r5   r7 = 0x0018
            0xF000, // HALT
        ];
        fcpu.load_program(&program);
        for _ in 0..program.len() {
            fcpu.step().unwrap();
        }
        assert_eq!(fcpu.cpu.reg(6), 0x0096, "ADD result wrong");
        assert_eq!(fcpu.cpu.reg(7), 0x0018, "AND result wrong");
        assert_eq!(fcpu.cpu.reg(4), 0x005A, "ADD/AND clobbered source r4");
        assert_eq!(fcpu.cpu.reg(5), 0x003C, "ADD/AND clobbered source r5");
    }

    #[test]
    fn arith_wraps_on_overflow() {
        let base = Cpu::new(); 
        let mut fcpu = FunctionalCpu::new(base);
        let program: [u16; 11] = [
            0x84FF, // LI   r4, -1       r4 = 0xFFFF
            0x8501, // LI   r5, 1        r5 = 0x0001
            0x1645, // ADD  r6, r4, r5   0xFFFF + 1 wraps to 0x0000
            0x1844, // ADD  r8, r4, r4   -1 + -1 = 0xFFFE
            0x0745, // AND  r7, r4, r5   0xFFFF & 0x0001 = 0x0001
            0x4941, // ADDI r9, r4, 1    0xFFFF + 1 wraps to 0x0000
            0x4A5F, // ADDI r10, r5, -1  1 + -1 = 0x0000
            0x4B58, // ADDI r11, r5, -8  1 + -8 = -7 = 0xFFF9
            0x4C57, // ADDI r12, r5, 7   1 + 7 = 0x0008
            0x4D40, // ADDI r13, r4, 0   MOV r13, r4 = 0xFFFF
            0xF000, // HALT
        ];
        fcpu.load_program(&program);
        for _ in 0..program.len() {
            fcpu.step().unwrap();
        }
        assert_eq!(fcpu.cpu.reg(6), 0x0000, "ADD should wrap, not overflow");
        assert_eq!(fcpu.cpu.reg(8), 0xFFFE, "-1 + -1 wrong");
        assert_eq!(fcpu.cpu.reg(7), 0x0001, "AND with negative wrong");
        assert_eq!(fcpu.cpu.reg(9), 0x0000, "ADDI should wrap, not overflow");
        assert_eq!(fcpu.cpu.reg(10), 0x0000, "ADDI -1 wrong");
        assert_eq!(fcpu.cpu.reg(11), 0xFFF9, "ADDI -8 wrong");
        assert_eq!(fcpu.cpu.reg(12), 0x0008, "ADDI +7 wrong");
        assert_eq!(fcpu.cpu.reg(13), 0xFFFF, "MOV (ADDI 0) wrong");
    }

    #[test]
    fn shifts() {
        let base = Cpu::new(); 
        let mut fcpu = FunctionalCpu::new(base);
        let program: [u16; 9] = [
            0x8480, // LI  r4, -128      r4 = 0xFF80
            0x8555, // LI  r5, 85        r5 = 0x0055 (0101 0101)
            0x2640, // SRL r6, r4        0xFF80 >> 1 = 0x7FC0 (zero fill)
            0x2750, // SRL r7, r5        0x0055 >> 1 = 0x002A (low bit dropped)
            0x1844, // SLL r8, r4        ADD r8, r4, r4: 0xFF80 << 1 = 0xFF00
            0x1955, // SLL r9, r5        ADD r9, r5, r5: 0x0055 << 1 = 0x00AA
            0x2A90, // SRL r10, r9       0x00AA >> 1 = 0x0055 (round trip)
            0x2550, // SRL r5, r5        in place: r5 = 0x002A
            0xF000, // HALT
        ];
        fcpu.load_program(&program);
        for _ in 0..program.len() {
            fcpu.step().unwrap();
        }
        assert_eq!(fcpu.cpu.reg(6), 0x7FC0, "SRL should zero fill, not sign extend");
        assert_eq!(fcpu.cpu.reg(7), 0x002A, "SRL low bit not dropped");
        assert_eq!(fcpu.cpu.reg(8), 0xFF00, "SLL top bit not dropped");
        assert_eq!(fcpu.cpu.reg(9), 0x00AA, "SLL wrong");
        assert_eq!(fcpu.cpu.reg(10), 0x0055, "SLL then SRL should round trip");
        assert_eq!(fcpu.cpu.reg(5), 0x002A, "SRL with rd == rs wrong");
    }

    #[test]
    fn srl_nonzero_rt_is_illegal() {
        let base = Cpu::new(); 
        let mut fcpu = FunctionalCpu::new(base);
        fcpu.load_program(&[0x2641]); // SRL r6, r4 with rt = 1
        assert!(fcpu.step().is_err(), "nonzero unused field should be illegal");
    }



    // ---------------- LD / ST ----------------

    #[test]
    fn ld_st_round_trip() {
        let fcpu = run(&[
            0x8400, // LI  r4, 0          base address
            0x5540, // LD  r5, 0(r4)      r5 = DMem[0] = 0x1234
            0x5641, // LD  r6, 1(r4)      r6 = DMem[1] = 0x0005
            0x6543, // ST  r5, 3(r4)      DMem[3] = 0x1234
            0x1756, // ADD r7, r5, r6     r7 = 0x1239
            0x6744, // ST  r7, 4(r4)      DMem[4] = 0x1239
            0xF000, // HALT
        ], &[0x1234, 0x0005]);
        assert_eq!(fcpu.cpu.reg(5), 0x1234, "LD from DMem[0] wrong");
        assert_eq!(fcpu.cpu.reg(6), 0x0005, "LD from DMem[1] wrong");
        assert_eq!(fcpu.cpu.load(3), 0x1234, "ST of loaded value wrong");
        assert_eq!(fcpu.cpu.load(4), 0x1239, "ST of computed value wrong");
    }

    #[test]
    fn ld_st_offset_zero_extends() {
        // imm4 = 0xF must mean +15. If it were sign extended it would be -1,
        // and the access would hit address 0xFFFF instead of 15.
        let mut data = [0u16; 16];
        data[15] = 0xBEEF;
        let fcpu = run(&[
            0x8400, // LI r4, 0
            0x554F, // LD r5, 15(r4)      r5 = DMem[15] = 0xBEEF
            0x8622, // LI r6, 0x22
            0x664F, // ST r6, 15(r4)      DMem[15] = 0x0022
            0xF000, // HALT
        ], &data);
        assert_eq!(fcpu.cpu.reg(5), 0xBEEF, "LD offset was sign extended");
        assert_eq!(fcpu.cpu.load(15), 0x0022, "ST offset was sign extended");
        assert_eq!(fcpu.cpu.load(0xFFFF), 0x0000, "ST wrote to 0xFFFF");
    }

    #[test]
    fn ld_st_address_wraps() {
        // 0xFFFF + 2 must wrap to 0x0001, not panic on the index
        let fcpu = run(&[
            0x84FF, // LI r4, -1          r4 = 0xFFFF
            0x8542, // LI r5, 0x42
            0x6542, // ST r5, 2(r4)       DMem[0x0001] = 0x42
            0x5641, // LD r6, 1(r4)       r6 = DMem[0x0000] = 0x7777
            0xF000, // HALT
        ], &[0x7777]);
        assert_eq!(fcpu.cpu.load(1), 0x0042, "ST address didn't wrap");
        assert_eq!(fcpu.cpu.reg(6), 0x7777, "LD address didn't wrap");
    }

    // ---------------- HALT ----------------

    #[test]
    fn halt_stops_execution() {
        let base = Cpu::new(); 
        let mut fcpu = FunctionalCpu::new(base);
        fcpu.load_program(&[
            0x8401, // LI r4, 1
            0xF000, // HALT
            0x8402, // LI r4, 2           must never run
        ]);
        fcpu.step().unwrap();
        fcpu.step().unwrap();
        assert!(fcpu.halted, "HALT didn't set halted");
        assert!(
            matches!(fcpu.step(), Err(SimError::StepWhileHalted { .. })),
            "step after HALT should error"
        );
        assert_eq!(fcpu.cpu.reg(4), 1, "instruction after HALT ran");
    }

    // ---------------- BEQZ / BNEZ ----------------

    #[test]
    fn beqz_taken_runs_delay_slot() {
        let fcpu = run(&[
            0x8400, // 0: LI   r4, 0
            0x9403, // 1: BEQZ r4, +3      -> 4
            0x8501, // 2: LI   r5, 1       delay slot: must run
            0x8601, // 3: LI   r6, 1       skipped
            0x8701, // 4: LI   r7, 1       target
            0xF000, // 5: HALT
        ], &[]);
        assert_eq!(fcpu.cpu.reg(5), 1, "delay slot didn't run");
        assert_eq!(fcpu.cpu.reg(6), 0, "branch wasn't taken");
        assert_eq!(fcpu.cpu.reg(7), 1, "didn't land on target");
    }

    #[test]
    fn beqz_not_taken_falls_through() {
        let fcpu = run(&[
            0x8401, // 0: LI   r4, 1
            0x9403, // 1: BEQZ r4, +3      not taken
            0x8501, // 2: LI   r5, 1
            0x8601, // 3: LI   r6, 1       must run
            0xF000, // 4: HALT
        ], &[]);
        assert_eq!(fcpu.cpu.reg(5), 1);
        assert_eq!(fcpu.cpu.reg(6), 1, "not-taken branch skipped an instruction");
    }

    #[test]
    fn bnez_backward_loop() {
        // Count r4 down from 3. The delay slot increments r5 on every
        // iteration, including the last (not taken) one, so r5 ends at 3.
        let fcpu = run(&[
            0x8403, // 0: LI   r4, 3
            0x8500, // 1: LI   r5, 0
            0x444F, // 2: ADDI r4, r4, -1  loop:
            0xA4FF, // 3: BNEZ r4, -1      -> 2
            0x4551, // 4: ADDI r5, r5, 1   delay slot
            0xF000, // 5: HALT
        ], &[]);
        assert_eq!(fcpu.cpu.reg(4), 0, "loop exited early or late");
        assert_eq!(fcpu.cpu.reg(5), 3, "delay slot ran the wrong number of times");
    }

    // ---------------- Window errors ----------------

    #[test]
    fn cal_past_depth_3_overflows() {
        // Four chained CALs, each to the next. The 4th (at 6) must overflow.
        let err = run_until_err(&[
            0xC002, // 0: CAL 2          depth 1
            0x0000, // 1: NOP            delay slot
            0xC004, // 2: CAL 4          depth 2
            0x0000, // 3: NOP            delay slot
            0xC006, // 4: CAL 6          depth 3
            0x0000, // 5: NOP            delay slot
            0xC008, // 6: CAL 8          overflow
            0x0000, // 7: NOP            delay slot, PC when the push fails
        ]);
        assert_eq!(err, SimError::WindowOverflow { pc: 7 }, "4th nested CAL should overflow");
    }

    #[test]
    fn ret_from_depth_0_underflows() {
        // RET with no CAL before it. r3 is set so the target differs from both PCs.
        let err = run_until_err(&[
            0x8305, // 0: LI  r3, 5
            0xD000, // 1: RET            target 5
            0x0000, // 2: NOP            delay slot, PC when the pop fails
        ]);
        assert_eq!(err, SimError::WindowUnderflow { pc: 2 }, "RET at depth 0 should underflow");
    }


    // ---------------- CAL / RET ----------------

    #[test]
    fn cal_ret_round_trip() {
        let fcpu = run(&[
            0x8C05, // 0: LI   r12, 5      arg 0
            0xC005, // 1: CAL  5           link = 3
            0x8D07, // 2: LI   r13, 7      delay slot, CALLER's window: arg 1
            0x44E0, // 3: MOV  r4, r14     return lands here, r4 = result
            0xF000, // 4: HALT
            // ---- callee at 5 ----
            0x1201, // 5: ADD  r2, r0, r1  5 + 7 = 12
            0xD000, // 6: RET              -> R[r3] = 3
            0x4221, // 7: ADDI r2, r2, 1   delay slot, CALLEE's window: 13
        ], &[]);
        assert_eq!(fcpu.cpu.reg(15), 3, "CAL link should be CAL address + 2");
        assert_eq!(fcpu.cpu.reg(14), 13, "callee r2 should appear as caller r14");
        assert_eq!(fcpu.cpu.reg(4), 13, "didn't return to CAL + 2");
    }



}

use crate::{cpu::Cpu, error::SimError, isa::{Instr, decode}};

pub struct FunctionalCpu {
    cpu : Cpu,
    halted: bool
}

impl FunctionalCpu {
    pub fn new() -> Self {
        Self { cpu: Cpu::new(), halted: false }
    }

    pub fn load_program(&mut self, program : &[u16]) {
        self.cpu.imem[..program.len()].copy_from_slice(program);
    }

    pub fn load_memory(&mut self, mem : &[u16]) {
        self.cpu.dmem[..mem.len()].copy_from_slice(mem);
    }
    
    pub fn step(&mut self) -> Result<(), SimError> {
        if self.halted {
            return Err(SimError::StepWhileHalted { pc: self.cpu.pc });
        }

        let pc = self.cpu.pc;
        let word = self.cpu.imem[pc as usize];
        let instr = decode(word)?;

        match instr {
            Instr::And  { rd, rs, rt }  => {
                let v = self.cpu.reg(rs) & self.cpu.reg(rt);
                self.cpu.set_reg(rd, v);
            }
            Instr::Add  { rd, rs, rt }  => {
                let v = self.cpu.reg(rs).wrapping_add(self.cpu.reg(rt));
                self.cpu.set_reg(rd, v);
            }
            Instr::Srl  { rd, rs }      => {
                let v = self.cpu.reg(rs) >> 1;
                self.cpu.set_reg(rd, v);
            }
            Instr::Addi { rd, rs, imm } => {
                let rhs = imm as u16; 
                let v = self.cpu.reg(rs).wrapping_add(rhs);
                self.cpu.set_reg(rd, v);
            }
            Instr::Ld   { rd, rs, off } => todo!(),
            Instr::St   { rd, rs, off } => todo!(),
            Instr::Li   { r, imm }      => { 
                let v = imm as u16; //sext happens in the decode function
                self.cpu.set_reg(r, v);
            }
            Instr::Beqz { r, off }      => todo!(),
            Instr::Bnez { r, off }      => todo!(),
            Instr::Cal  { target }      => todo!(),
            Instr::Ret                  => todo!(),
            Instr::Halt                 => self.halted = true,
        }
        self.cpu.pc += 1; 
        // advance PC here (pc + 1, or the pending transfer)
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_program_functional() {
        let mut fcpu = FunctionalCpu::new();
        let program: [u16; 3] = [0x1234, 0x5678, 0xF000];
        fcpu.load_program(&program);
        for i in 0..program.len() {
            assert_eq!(fcpu.cpu.imem[i], program[i], "mismatch at address {i}");
        }
    }

    #[test]
    fn loads_memory_functional(){
        let mut fcpu = FunctionalCpu::new(); 
        let data : [u16; 3] = [0x0001, 0x0002, 0x0003]; 
        fcpu.load_memory(&data);
        for i in 0..data.len() {
            assert_eq!(fcpu.cpu.dmem[i], data[i], "mismatch at address {i}");
        }
    }

    #[test]
    fn li_test(){
        let mut fcpu = FunctionalCpu::new(); 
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
        let mut fcpu = FunctionalCpu::new();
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
        let mut fcpu = FunctionalCpu::new();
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
        let mut fcpu = FunctionalCpu::new();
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
        let mut fcpu = FunctionalCpu::new();
        fcpu.load_program(&[0x2641]); // SRL r6, r4 with rt = 1
        assert!(fcpu.step().is_err(), "nonzero unused field should be illegal");
    }
}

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
            Instr::Srl  { rd, rs }      => todo!(),
            Instr::Addi { rd, rs, imm } => todo!(),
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
    fn add_wraps_on_overflow() {
        let mut fcpu = FunctionalCpu::new();
        let program: [u16; 6] = [
            0x84FF, // LI  r4, -1       r4 = 0xFFFF
            0x8501, // LI  r5, 1        r5 = 0x0001
            0x1645, // ADD r6, r4, r5   0xFFFF + 1 wraps to 0x0000
            0x1844, // ADD r8, r4, r4   -1 + -1 = 0xFFFE
            0x0745, // AND r7, r4, r5   0xFFFF & 0x0001 = 0x0001
            0xF000, // HALT
        ];
        fcpu.load_program(&program);
        for _ in 0..program.len() {
            fcpu.step().unwrap();
        }
        assert_eq!(fcpu.cpu.reg(6), 0x0000, "ADD should wrap, not overflow");
        assert_eq!(fcpu.cpu.reg(8), 0xFFFE, "-1 + -1 wrong");
        assert_eq!(fcpu.cpu.reg(7), 0x0001, "AND with negative wrong");
    }

}

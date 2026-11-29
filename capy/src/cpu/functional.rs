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
            Instr::Add  { rd, rs, rt }  => todo!(),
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

}

use crate::error::SimError;

pub struct Cpu {
    regs: [u16; 48],            // physical registers, not visible ones
    cwp: u8,
    pc: u16,
    imem: Vec<u16>,             // full 65,536 words
    dmem: Vec<u16>,             // full 65,536 words
    retired: u64,
    depth: u8
}

impl Cpu {
    pub fn new() -> Self {
        Self {
            regs: [0; 48],
            cwp: 0,
            pc: 0,
            imem: vec![0; 65536],
            dmem: vec![0; 65536],
            retired: 0,
            depth: 0
        }
    }
    fn phys(&self, r: u8) -> usize {
        (12 * self.cwp as usize + r as usize + 44) % 48
    }

    pub fn reg(&self, r: u8) -> u16 {
        self.regs[self.phys(r)]
    }

    pub fn set_reg(&mut self, r: u8, v: u16) {
        let p = self.phys(r);
        self.regs[p] = v;
    }

    pub fn load(&self, addr: u16) -> u16 {
        self.dmem[addr as usize]
    }

    pub fn store(&mut self, addr: u16, val: u16) {
        self.dmem[addr as usize] = val;
    }

    pub fn fetch(&mut self, addr: u16) -> u16 {
        self.imem[addr as usize]
    }

    pub fn pc(&self) -> u16 {
        self.pc
    }

    pub fn set_pc(&mut self, pc: u16) {
        self.pc = pc;
    }

    pub fn get_cwp(&self) -> u8 {
        self.cwp
    }

    pub fn push_window(&mut self) -> Result<(), SimError>{
        if self.depth == 3 {return Err(SimError::WindowOverflow { pc: self.pc }); }
        self.depth += 1; 
        self.cwp = (self.cwp + 1) % 4; 
        Ok(())
    }

    pub fn pop_window(&mut self) -> Result<(), SimError> {
        if self.depth == 0 {return Err(SimError::WindowUnderflow { pc: self.pc }); }
        self.depth -= 1; 
        self.cwp = (self.cwp + 3) % 4;
        Ok(())
    }
}

pub mod functional;


#[cfg(test)]
mod tests {
    use std::fmt::write;

use super::*;
    
    #[test]
    fn reg_round_trip_no_aliasing() {
        let mut cpu = Cpu::new();
        for r in 0u8..16 {
            cpu.set_reg(r, 0x1000 + r as u16);
        }
        for r in 0u8..16 {
            assert_eq!(cpu.reg(r), 0x1000 + r as u16, "r{r} read back wrong");
        }
    }

    #[test]
    fn caller_outs_are_callee_ins() {
        let mut cpu = Cpu::new();
        for w in 0u8..4 {
            cpu.cwp = w;
            cpu.set_reg(12, 0xA000 + w as u16);            // o0 in window w
            cpu.cwp = (w + 1) % 4;
            assert_eq!(cpu.reg(0), 0xA000 + w as u16, "window {w} o0 should alias window {} i0", (w + 1) % 4);
            //Should be i0 in next window 
        }
    }

}

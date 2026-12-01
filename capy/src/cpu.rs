use std::{error::Error, path::PathBuf};

use crate::{error::SimError, loader::{Memory, get_paths, load_program}};

pub struct Stats{
    retired : u64,
    cycles : u64
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Phys(u8);

pub struct Cpu {
    regs: [u16; 48],            // physical registers, not visible ones
    cwp: u8,
    pc: u16,
    imem: Vec<u16>,             // full 65,536 words
    dmem: Vec<u16>,             // full 65,536 words
    depth: u8,
    stats : Stats
}

impl Cpu {
    pub fn new() -> Self {
        Self {
            regs: [0; 48],
            cwp: 0,
            pc: 0,
            imem: vec![0; 65536],
            dmem: vec![0; 65536],
            depth: 0,
            stats : Stats{
                retired : 0,
                cycles : 0
            }
        }
    }
    pub fn phys(&self, r: u8) -> Phys {
        Phys((12 * self.cwp + r  + 44) % 48)
    }

    pub fn reg(&self, r: u8) -> u16 {
        self.regs[self.phys(r).0 as usize]
    }

    pub fn set_reg(&mut self, r: u8, v: u16) {
        let p = self.phys(r);
        self.regs[p.0 as usize] = v;
    }
    pub fn set_phys(&mut self, p : Phys, v : u16){
        self.regs[p.0 as usize] = v;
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

    // pub fn get_cwp(&self) -> u8 {
    //     self.cwp
    // }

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

    fn abi_name(r: usize) -> String {
        match r {
            0..=3 => format!("i{}", r),
            4..=11 => format!("l{}", r - 4),
            _ => format!("o{}", r - 12),
        }
    }

    pub fn dump(&self) {
        println!("====== HALTED ======");
        println!("PC = 0x{:04X}   CWP = {}", self.pc, self.cwp);

        // Visible registers, one row per group: ins, locals, locals, outs
        println!();
        println!("Visible (window {})", self.cwp);
        for row in 0..4 {
            for col in 0..4 {
                let r = row * 4 + col;
                let v = self.reg(r as _);
                print!("  r{:<2} {} = 0x{:04X} ({:>5})", r, Self::abi_name(r), v, v);
            }
            println!();
        }

        // Physical registers, grouped by the window that owns them
        println!();
        println!("Physical registers (hex)");
        for w in 0..4 {
            let base = 12 * w;
            let locals = format!("P{}-P{}", base, base + 7);
            let outs = format!("P{}-P{}", base + 8, base + 11);
            print!("  W{} locals {:<7}:", w, locals);
            for p in base..base + 8 {
                print!(" {:04X}", self.regs[p]);
            }
            print!("   outs {:<7}:", outs);
            for p in base + 8..base + 12 {
                print!(" {:04X}", self.regs[p]);
            }
            println!();
        }

        // Data memory up to the last nonzero word
        println!();
        let used = self.dmem.iter().rposition(|&w| w != 0).map_or(0, |i| i + 1);
        if used == 0 {
            println!("Data memory: all zero");
        } else {
            println!("Data memory 0x0000-0x{:04X} (hex)", used - 1);
            for (row, chunk) in self.dmem[..used].chunks(8).enumerate() {
                print!("  0x{:04X}:", row * 8);
                for w in chunk {
                    print!(" {:04X}", w);
                }
                println!();
            }
        }

        // Stats
        println!();
        let s = &self.stats;
        let cpi = if s.retired == 0 { 0.0 } else { s.cycles as f64 / s.retired as f64 };
        println!("Cycles: {}   Retired: {}   CPI: {:.3}", s.cycles, s.retired, cpi);
    }

    pub fn read_program(&mut self, program_path : PathBuf) -> Result<(), Box<dyn Error>> {
        let mem : Memory = load_program(get_paths(program_path)?)?;
        self.imem[..mem.imem.len()].copy_from_slice(&mem.imem);
        self.dmem[..mem.dmem.len()].copy_from_slice(&mem.dmem);
        Ok(())
    }

}

pub mod functional;
pub mod pipeline;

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

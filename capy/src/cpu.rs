pub struct Cpu {
    regs: [u16; 48],            // physical registers, not visible ones
    cwp: u8,
    pc: u16,
    imem: Vec<u16>,             // full 65,536 words
    dmem: Vec<u16>,             // full 65,536 words
    retired: u64,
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
}

pub mod functional;

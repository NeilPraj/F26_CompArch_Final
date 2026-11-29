// exec.rs
use crate::{cpu::Cpu, exec::{Effect::{Branch, Call, Halt, Load, Nothing, Return, Store, WriteReg}, Window::{Pop, Push, Stay}}, isa::Instr::{self, Ret, St}};

pub enum Window {Stay, Push, Pop}
pub struct Transfer {pub  target: u16, pub window: Window}

/// What an instruction *wants* to happen, worked out in S2 and carried
/// to S3 in the ALU/MEM latch. Nothing in here has touched the machine yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// No state change, e.g. a branch that isn't taken
    Nothing,
    /// AND, ADD, SRL, ADDI, LI
    WriteReg { rd: u8, val: u16 },
    /// LD: read DMem[addr] in S3, then write it to rd
    Load { rd: u8, addr: u16 },
    /// ST: DMem[addr] <- val
    Store { addr: u16, val: u16 },
    /// Taken BEQZ/BNEZ. PC <- target after the delay slot
    Branch { target: u16 },
    /// CAL: r15 <- link in the caller's window, then after the
    /// delay slot PC <- target and CWP += 1
    Call { target: u16, link: u16 },
    /// RET: after the delay slot PC <- target and CWP -= 1
    Return { target: u16 },
    Halt,
}


impl Effect {
    pub fn transfer(self) -> Option<Transfer>{
        match self {
            Effect::Branch { target } => Some(Transfer { target, window: Window::Stay }),
            Effect::Call { target, .. } => Some(Transfer { target, window: Window::Push }),
            Effect::Return { target } => Some(Transfer { target, window: Window::Pop }),
            Effect::Nothing | Effect::WriteReg { .. } | Effect::Load { .. } | Effect::Store { .. } | Effect::Halt => None
        }
    }
}

pub fn read_operands(instr : Instr, cpu : &Cpu) -> (u16, u16) {
    match instr {
        Instr::Add { rs, rt, .. }   => (cpu.reg(rs), cpu.reg(rt)),
        Instr::And { rs, rt, .. }   => (cpu.reg(rs), cpu.reg(rt)),
        Instr::Srl { rs, .. }       => (cpu.reg(rs) , 0),
        Instr::Addi { rs, ..}       => (cpu.reg(rs), 0),
        Instr::Ld { rs, .. }        => (cpu.reg(rs), 0),
        Instr::St { rd, rs, .. }    => (cpu.reg(rs), cpu.reg(rd)),
        Instr::Li { .. }            => (0,0),
        Instr::Beqz { r, .. }       => (cpu.reg(r), 0),
        Instr::Bnez { r, .. }       => (cpu.reg(r), 0),
        Instr::Cal { .. }           => (0, 0),            
        Instr::Ret                  => (cpu.reg(3), 0),  
        Instr::Halt                 => (0, 0),
    }
}

/// S2: pure. Uses only `a`, `b`, `pc` and fields of `instr`. Never touches Cpu.
/// a, b = register values from read_operands
/// pc   = address of this instruction
pub fn execute(instr: Instr, pc: u16, a: u16, b: u16) -> Effect {
    match instr {
        // ---- C format ----
        Instr::And { rd, .. } => Effect::WriteReg { rd, val: a & b },
        Instr::Add { rd, .. } => Effect::WriteReg { rd, val: a.wrapping_add(b) },
        Instr::Srl { rd, .. } => Effect::WriteReg { rd, val: a >> 1 },

        // ---- A format ----
        Instr::Addi { rd, imm, .. } => Effect::WriteReg { rd, val: a.wrapping_add(imm as u16) },
        Instr::Ld   { rd, off, .. } => Effect::Load  { rd, addr: a.wrapping_add(off as u16) },
        Instr::St   { off, .. }     => Effect::Store { addr: a.wrapping_add(off as u16), val: b },

        // ---- P format ----
        Instr::Li { r, imm } => Effect::WriteReg { rd: r, val: imm as u16 },
        Instr::Beqz { off, .. } => {
            if a == 0 {
                Effect::Branch { target: pc.wrapping_add(off as u16) }
            } else {
                Effect::Nothing
            }
        }
        Instr::Bnez { off, .. } => {
            if a != 0 {
                Effect::Branch { target: pc.wrapping_add(off as u16) }
            } else {
                Effect::Nothing
            }
        }

        // ---- Y format ----
        Instr::Cal { target } => Effect::Call { target, link: pc.wrapping_add(2) },
        Instr::Ret => Effect::Return { target: a },
        Instr::Halt => Effect::Halt,
    }
}


/// S3 (MEM/WB): perform the register and memory writes for an Effect.
/// Never changes PC, CWP or halted. The caller handles those
/// because the two models do it differently.
pub fn apply(effect: Effect, cpu: &mut Cpu) {
    match effect {
        Effect::WriteReg { rd, val } => {cpu.set_reg(rd, val)},
        Effect::Load { rd, addr } => {
            let v = cpu.load(addr);
            cpu.set_reg(rd, v);  
        }
        Effect::Store { addr, val } => {cpu.store(addr, val)},
        Effect::Call { link, .. } => {cpu.set_reg(15, link)},

        // Nothing to write. 
        Effect::Branch { .. } | Effect::Return { .. } | Effect::Nothing | Effect::Halt => {}
    }
}

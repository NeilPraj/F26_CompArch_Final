// exec.rs
use crate::{cpu::Cpu, isa::Instr::{self}};
use crate::cpu::Phys;

pub enum Window {Stay, Push, Pop}
pub struct Transfer {pub  target: u16, pub window: Window}

/// What an instruction *wants* to happen, worked out in S2 and carried
/// to S3 in the ALU/MEM latch. Nothing in here has touched the machine yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    Nothing,
    WriteReg { dest: Phys, val: u16 },
    Load     { dest: Phys, addr: u16 },
    Store    { addr: u16, val: u16 },
    Branch   { target: u16 },
    Call     { target: u16, link: u16, dest: Phys },
    Return   { target: u16 },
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

pub fn read_operands(instr : Instr, cpu : &Cpu) -> (u16, u16, Option<Phys>) {
    match instr {
        Instr::Add { rs, rt, rd }   => (cpu.reg(rs), cpu.reg(rt), Some(cpu.phys(rd))),
        Instr::And { rs, rt, rd }   => (cpu.reg(rs), cpu.reg(rt), Some(cpu.phys(rd))),
        Instr::Srl { rs, rd }       => (cpu.reg(rs) , 0, Some(cpu.phys(rd))),
        Instr::Addi { rs, rd, ..}   => (cpu.reg(rs), 0, Some(cpu.phys(rd))),
        Instr::Ld { rs, rd , ..}    => (cpu.reg(rs), 0, Some(cpu.phys(rd))),
        Instr::St { rd, rs, .. }    => (cpu.reg(rs), cpu.reg(rd), None),
        Instr::Li { r, .. }         => (0,0, Some(cpu.phys(r))),
        Instr::Beqz { r, .. }       => (cpu.reg(r), 0, None),
        Instr::Bnez { r, .. }       => (cpu.reg(r), 0, None),
        Instr::Cal { .. }           => (0, 0, Some(cpu.phys(15))),
        Instr::Ret                  => (cpu.reg(3), 0, None),
        Instr::Halt                 => (0, 0, None),
    }
}

/// S2: pure. Uses only `a`, `b`, `pc` and fields of `instr`. Never touches Cpu.
/// a, b = register values from read_operands
/// pc   = address of this instruction
pub fn execute(instr: Instr, pc: u16, a: u16, b: u16, dest: Option<Phys>) -> Effect {
    // Every register-writing ALU instruction builds the same Effect,
    // only the value differs.
    let write_reg = |val| Effect::WriteReg {
        dest: dest.expect("register-writing instruction always has a destination"),
        val,
    };

    match instr {
        // ---- C format ----
        Instr::And { .. } => write_reg(a & b),
        Instr::Add { .. } => write_reg(a.wrapping_add(b)),
        Instr::Srl { .. } => write_reg(a >> 1),

        // ---- A format ----
        Instr::Addi { imm, .. } => write_reg(a.wrapping_add(imm as u16)),
        Instr::Ld { off, .. } => Effect::Load {
            dest: dest.expect("LD always has a destination"),
            addr: a.wrapping_add(off),
        },
        Instr::St { off, .. } => Effect::Store { addr: a.wrapping_add(off), val: b },

        // ---- P format ----
        Instr::Li { imm, .. } => write_reg(imm as u16),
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
        Instr::Cal { target } => Effect::Call {
            target,
            link: pc.wrapping_add(2),
            dest: dest.expect("CAL always writes r15"),
        },
        Instr::Ret => Effect::Return { target: a },
        Instr::Halt => Effect::Halt,
    }
}

/// S3 (MEM/WB): perform the register and memory writes for an Effect.
/// Never changes PC, CWP or halted. The caller handles those
/// because the two models do it differently.
pub fn apply(effect: Effect, cpu: &mut Cpu) {
    match effect {
        Effect::WriteReg { dest, val } => {cpu.set_phys(dest, val)},
        Effect::Load { dest, addr } => {
            let v = cpu.load(addr);
            cpu.set_phys(dest, v);
        }
        Effect::Store { addr, val } => {cpu.store(addr, val)},
        Effect::Call { link, dest, ..} => {cpu.set_phys(dest, link)},

        // Nothing to write.
        Effect::Branch { .. } | Effect::Return { .. } | Effect::Nothing | Effect::Halt => {}
    }
}

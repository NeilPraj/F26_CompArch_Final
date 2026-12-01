use crate::cpu::{Cpu, Phys};
use crate::error::SimError;
use crate::exec::{read_operands, Effect, execute, apply, Window};
use crate::isa::{decode, Instr};

//S1, IF/ID read by S2 EX
#[derive(Clone, Copy, Debug)]
struct IAlu {
    pc : u16,
    instr: Instr,
    a : u16,
    b : u16,
    dest : Option<Phys>
}

//S2, EX read by S3 MEM?WB
#[derive(Clone, Copy, Debug)]
struct AluMem {
    pc: u16,
    instr: Instr,
    effect: Effect
}

pub struct PipelineCpu {
    cpu: Cpu,
    i_alu: Option<IAlu>,
    alu_mem: Option<AluMem>,
    halted: bool,
    fetching: bool,
}

impl PipelineCpu {
    pub fn new(cpu : Cpu) -> Self {
        Self{
            cpu : cpu,
            i_alu : None,
            alu_mem : None,
            halted : false,
            fetching: true,
        }
    }

    #[cfg(test)]
    pub fn load_program(&mut self, program : &[u16]) {
        self.cpu.imem[..program.len()].copy_from_slice(program);
    }

    #[cfg(test)]
    pub fn load_memory(&mut self, mem : &[u16]) {
        self.cpu.dmem[..mem.len()].copy_from_slice(mem);
    }

    pub fn tick(&mut self) -> Result<(), SimError> {

        let cur_i_alu = self.i_alu;
        let cur_alu_mem = self.alu_mem;

        // ---- S3: MEM/WB. Consumes cur_alu_mem, produces no latch ----
        if let Some(l) = cur_alu_mem {
            apply(l.effect, &mut self.cpu);
            self.cpu.stats.retired += 1;
            if l.effect == Effect::Halt {
                self.halted = true;
            }
        }

        // ---- S2: EX. Consumes cur_i_alu, produces next_alu_mem and maybe a transfer ----
        let (next_alu_mem, transfer) = match cur_i_alu {
            Some(l) => {
                let effect = execute(l.instr, l.pc, l.a, l.b, l.dest);
                let next_alu_mem = AluMem{pc : l.pc, instr: l.instr, effect};
                (Some(next_alu_mem), effect.transfer())
            }
            None => (None, None), // a bubble comes in, a bubble goes out
        };

        // ---- S1: IF/ID. Reads registers AFTER S3 wrote them this cycle ----
        let next_i_alu = if self.fetching {
            let pc = self.cpu.pc;
            let raw_instr = self.cpu.fetch(pc);
            let decoded_instr : Instr = decode(raw_instr)?;
            if decoded_instr == Instr::Halt {
                self.fetching = false;
            }
            let (a,b,dest) = read_operands(decoded_instr, &self.cpu);
            Some(IAlu {pc, instr: decoded_instr, a, b, dest})
        } else {
            None // fetch has stopped, so feed bubbles
        };

        // ---- Clock edge: everything updates at once ----
        self.alu_mem = next_alu_mem;
        self.i_alu = next_i_alu;
        match transfer {
            Some(t) => {
                match t.window {
                    Window::Stay => {},
                    Window::Push => self.cpu.push_window()?,
                    Window::Pop  => self.cpu.pop_window()?,
                }
                self.cpu.set_pc(t.target);
            }
            None => {
                if self.i_alu.is_some(){
                    self.cpu.set_pc(self.cpu.pc.wrapping_add(1));}
            }
        }

        self.cpu.stats.cycles += 1;
        Ok(())
    }


}

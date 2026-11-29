use std::path::PathBuf;

use crate::{cpu::{Cpu, functional::FunctionalCpu}, loader::{ProgramPaths, get_paths, load_hex, load_program}};

mod isa;
mod loader; 
mod cpu; 
mod error; 
mod exec;

fn main() {

    let program_path : PathBuf = "/home/cappy/School/FA26/CompArch/final/F26_CompArch_Final/capy/programs/B2".into();

    let mut base_cpu = Cpu::new();
    base_cpu.read_program(program_path); 
    let mut sim_cpu = FunctionalCpu::new(base_cpu); 
    
    loop {
        let mut steps = 0;
        if sim_cpu.halted() { break; }
        if steps == 100_000 { eprintln!("step limit hit, no HALT"); break; }
        if let Err(e) = sim_cpu.step() { eprintln!("error: {e:?}"); break; }
        steps += 1;
    }
    sim_cpu.dump();

}

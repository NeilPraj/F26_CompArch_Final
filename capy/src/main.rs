use std::path::PathBuf;

use crate::{cpu::{Cpu, functional::FunctionalCpu, pipeline::PipelineCpu}};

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
    // ---- TEMP: pipeline mode, same program ----
    println!("\n===== PIPELINE =====");
    let mut base_cpu = Cpu::new();
    base_cpu.read_program("/home/cappy/School/FA26/CompArch/final/F26_CompArch_Final/capy/programs/B2".into())
        .expect("couldn't read program");
    let mut pipe_cpu = PipelineCpu::new(base_cpu);

    let mut ticks = 0;
    loop {
        if pipe_cpu.halted() { break; }
        if ticks == 100_000 { eprintln!("tick limit hit, no HALT"); break; }
        if let Err(e) = pipe_cpu.tick() { eprintln!("error: {e:?}"); break; }
        ticks += 1;
    }
    pipe_cpu.dump();

}

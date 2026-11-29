use crate::{cpu::functional::FunctionalCpu, loader::load_hex};

mod isa;
mod loader; 
mod cpu; 
mod error; 
mod exec;

fn main() {
    let instr_path = "/home/cappy/School/FA26/CompArch/final/F26_CompArch_Final/capy/programs/B3/mul.hex";
    let data_path = "/home/cappy/School/FA26/CompArch/final/F26_CompArch_Final/capy/programs/B3/b3data.hex";
    let program = match load_hex(&instr_path){
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1); 
        }
    }; 
    let data_memory = match load_hex(&data_path){
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1); 
        }
    }; 
    let mut sim_cpu = FunctionalCpu::new(); 
    sim_cpu.load_program(&program);
    sim_cpu.load_memory(&data_memory); 
    
    loop {
        let mut steps = 0;
        if sim_cpu.halted() { break; }
        if steps == 100_000 { eprintln!("step limit hit, no HALT"); break; }
        if let Err(e) = sim_cpu.step() { eprintln!("error: {e:?}"); break; }
        steps += 1;
    }
    sim_cpu.dump();

}

use crate::loader::load_hex;

mod isa;
mod loader; 
mod cpu; 
mod error; 
mod exec;

fn main() {
    let instr_path = "/home/cappy/School/FA26/CompArch/final/F26_CompArch_Final/capy/programs/B3/mul.hex";
    let data_path = "/home/cappy/School/FA26/CompArch/final/F26_CompArch_Final/capy/programs/B3/b3data.hex";
    let _program = match load_hex(&instr_path){
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1); 
        }
    }; 
    let _data_memory = match load_hex(&data_path){
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1); 
        }
    }; 
}

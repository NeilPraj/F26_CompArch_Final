use crate::loader::load_hex;

mod isa;
mod loader; 

fn main() {
    let path = "/home/cappy/School/FA26/CompArch/final/F26_CompArch_Final/capy/programs/mul.hex";
    let _program = match load_hex(&path){
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1); 
        }
    }; 
}

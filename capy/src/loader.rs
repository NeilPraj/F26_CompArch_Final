use std::error::Error;                       
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

pub fn load_hex(path: impl AsRef<Path>) -> Result<Vec<u16>, Box<dyn Error>> {   
    let path = path.as_ref();                                                     
    let file = File::open(path).map_err(|e| format!("failed to open {}: {}", path.display(), e))?;      
    let mut reader = BufReader::new(file);
    let mut line = String::new();
    let mut res : Vec<u16> = Vec::new(); 
    let mut instr_num = 0;

    while reader.read_line(&mut line)? > 0 {
        let raw_instr = line.split('#').next().unwrap().trim(); 
        if raw_instr.is_empty(){
            line.clear();
            instr_num +=1; 
            continue;
        } else if raw_instr.len() != 4 {
            return Err(format!("Invalid instruction length {:?} at line {}", raw_instr, instr_num).into());
        }
        let conv_instr = u16::from_str_radix(raw_instr, 16).map_err(|e| {
            format!("Unconvertible program instruction {:?}: {} at line {}", raw_instr, e, instr_num)
        })?;

        // #[cfg(debug_assertions)]
        // println!("Instruction at line {instr_num:>4}: {conv_instr:#06X}  ({conv_instr:016b})");

        res.push(conv_instr); 

        line.clear();
        instr_num += 1;  
    }

    Ok(res) 
}

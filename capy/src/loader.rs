use std::error::Error;                       
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

const PROGRAM_FILE: &str = "program.hex";
const DATA_FILE: &str = "data.hex";

pub struct Memory {
    pub imem: Vec<u16>,
    pub dmem: Vec<u16>,
}

pub struct ProgramPaths {
    program: PathBuf,
    data: Option<PathBuf>,   
}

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

fn find_file<'a>(files: &'a [PathBuf], name: &str) -> Option<&'a PathBuf> {
    files
        .iter()
        .find(|path| path.file_name().is_some_and(|n| n == name))
}

pub fn get_paths(program_folder: impl AsRef<Path>) -> Result<ProgramPaths, Box<dyn Error>> {
    let program_folder = program_folder.as_ref();
    let mut files = Vec::new();

    for entry in fs::read_dir(program_folder)? {
        let entry = entry?;
        if entry.file_type()?.is_file() {
            files.push(entry.path());
        }
    }

    let program = find_file(&files, PROGRAM_FILE)
        .cloned()                                   
        .ok_or_else(|| format!("no program.hex in {}", program_folder.display()))?;

    let data = find_file(&files, DATA_FILE).cloned();

    if data.is_none() {
        eprintln!("note: no data.hex in {}, data memory starts zeroed", program_folder.display());
    }

    Ok(ProgramPaths { program, data })
}

pub fn load_program(paths: ProgramPaths) -> Result<Memory, Box<dyn Error>> {
    let imem = load_hex(paths.program)?;

    let dmem = if let Some(data_path) = paths.data {
        load_hex(data_path)?
    } else {
        Vec::new()
    };

    Ok(Memory { imem, dmem })
}



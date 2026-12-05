
// CAPY simulator entry point.
//
// Usage:
//   cargo run -- <program_folder> [--mode functional|pipeline] [--trace] [--step]
//
// <program_folder> holds program.hex and (optionally) data.hex, e.g. programs/B2.
// Default mode is functional. --step pauses after every step/tick:
// Enter = next, c = run to the end, q = quit.
// --trace (pipeline mode) prints a pipeline diagram, one row per cycle (S5).

use std::io::{self, BufRead};
use std::path::PathBuf;
use std::process::exit;

use crate::cpu::{Cpu, functional::FunctionalCpu, pipeline::PipelineCpu};

mod cpu;
mod error;
mod exec;
mod isa;
mod loader;

const MAX_CYCLES: u64 = 100_000;

enum Mode {
    Functional,
    Pipeline,
}

//Cmd line args struct
struct Args {
    folder: PathBuf,
    mode: Mode,
    trace: bool,
    step: bool,
}

//Dosn't return
fn usage() -> ! {
    eprintln!("usage: capy <program_folder> [--mode functional|pipeline] [--trace] [--step]");
    exit(2);
}

fn parse_args() -> Args {
    let mut folder: Option<PathBuf> = None;
    let mut mode = Mode::Functional;
    let mut trace = false;
    let mut step = false;

    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--trace" => trace = true,
            "--step" => step = true,
            "--mode" => {
                mode = match it.next().as_deref() {
                    Some("functional") => Mode::Functional,
                    Some("pipeline") => Mode::Pipeline,
                    _ => usage(),
                };
            }
            "-h" | "--help" => usage(),
            //If its not a flag, its the program location
            other if !other.starts_with('-') && folder.is_none() => {
                folder = Some(PathBuf::from(other));
            }
            _ => usage(),
        }
    }

    let Some(folder) = folder else { usage() };
    Args { folder, mode, trace, step }
}

fn pause(n: u64, dump: impl Fn()) -> bool {
    println!("\n----- after step {n} -----");
    dump();
    print!("[Enter] next, [c] continue, [q] quit > ");
    // print! doesn't flush on its own (same as std::cout without std::endl).
    io::Write::flush(&mut io::stdout()).ok();

    let mut line = String::new();
    io::stdin().lock().read_line(&mut line).ok();
    match line.trim() {
        "q" => exit(0),
        "c" => false,
        _ => true,
    }
}

fn main() {
    let args = parse_args();

    // 1. Load: Cpu::read_program wants the folder; the loader finds the hex files.
    let mut base = Cpu::new();
    if let Err(e) = base.read_program(args.folder.clone()) {
        eprintln!("error loading {}: {e}", args.folder.display());
        exit(1);
    }

    // The diagram only makes sense when there is a pipeline to draw.
    if args.trace && matches!(args.mode, Mode::Functional) {
        eprintln!("note: --trace draws the pipeline, use it with --mode pipeline");
    }

    let mut stepping = args.step;

    // 2. Run until HALT. Functional steps one instruction, pipeline ticks one cycle.
    //    Both stop on HALT, an error, or the cycle limit.
    match args.mode {
        Mode::Functional => {
            let mut sim = FunctionalCpu::new(base);
            let mut n = 0;
            while !sim.halted() {
                if n == MAX_CYCLES {
                    eprintln!("stopped: no HALT after {MAX_CYCLES} steps");
                    exit(1);
                }
                if let Err(e) = sim.step() {
                    eprintln!("error: {e}");
                    sim.dump(); // show state at the fault, handy for debugging
                    exit(1);
                }
                n += 1;
                if stepping {
                    stepping = pause(n, || sim.dump());
                }
            }
            // 3. Print registers, memory, cycles, retired, CPI (S4).
            sim.dump();
        }
        Mode::Pipeline => {
            let mut sim = PipelineCpu::new(base);
            let mut n = 0;
            if args.trace {
                println!("{}", PipelineCpu::trace_header());
            }
            while !sim.halted() {
                if n == MAX_CYCLES {
                    eprintln!("stopped: no HALT after {MAX_CYCLES} cycles");
                    exit(1);
                }
                if let Err(e) = sim.tick() {
                    eprintln!("error: {e}");
                    sim.dump();
                    exit(1);
                }
                n += 1;
                if args.trace {
                    println!("{}", sim.trace_row());
                }
                if stepping {
                    stepping = pause(n, || sim.dump());
                }
            }
            if args.trace {
                println!("(-- = bubble. No stalls since hazards are avoided in software with NOPs.)");
                println!();
            }
            sim.dump();
        }
    }
}

# CAPY simulator

A functional and 3-stage pipelined simulator for **CAPY**, a 16-bit ISA with
register windows, written in Rust using only the standard library (no crates,
`[dependencies]` in `Cargo.toml` is empty).

All commands below are run from this folder (the one that holds `Cargo.toml`).

## Requirements

- Rust toolchain with Cargo, **1.85 or newer** (the crate uses edition 2024).
  Check with `cargo --version`. Install from <https://rustup.rs> if needed.
- No network access is needed to build, since there are no dependencies.

## Build

```sh
cargo build --release
```

The binary is `target/release/capy` (`target\release\capy.exe` on Windows).
`cargo run --release -- <args>` builds and runs in one step, and is what the
commands below use.

## Run

```
capy <program_folder> [--mode functional|pipeline] [--trace] [--step]
```

| Argument | Meaning |
|---|---|
| `<program_folder>` | Folder holding `program.hex` (required) and `data.hex` (optional), for example `programs/B1` |
| `--mode functional` | One whole instruction per step, no pipeline (the reference). **Default.** |
| `--mode pipeline` | Cycle-by-cycle 3-stage pipeline: IF/ID, EX, MEM/WB |
| `--trace` | With `--mode pipeline`: print a pipeline diagram, one row per cycle |
| `--step` | Pause after every step or cycle and dump state. Enter = next, `c` = run to the end, `q` = quit |

At HALT the simulator prints the PC, the visible registers of the current
window, every physical register, the data memory the program used (address 0
up to the last nonzero word), the cycle count, the instructions retired and the CPI.

Exit codes: `0` on HALT, `1` on a load or runtime error (or no HALT within
100,000 steps), `2` on bad arguments.

## Reproducing the benchmarks

Each benchmark lives in `programs/Bn/` with its assembly (`Bn.asm`), machine
code (`program.hex`) and inputs (`data.hex`). To test new input values, edit
`data.hex` in that folder and rerun the same command.

| Benchmark | What it computes | Inputs (`data.hex`) | Result |
|---|---|---|---|
| B1 | Sum of 8 values | `Mem[0..7]` | `Mem[8]` (also `r5`) |
| B2 | `a * b` by shift and add | `a = Mem[0]`, `b = Mem[1]` | `Mem[2]` (also `r14`) |
| B3 | `a*b + c*d`, two calls to `mul` | `a, b, c, d = Mem[0..3]` | `Mem[4]` (also `r5`) |
| B4 | Dot product of `x[0..3]` and `y[0..3]`, calls `mul` per element | `x = Mem[0..3]`, `y = Mem[4..7]` | `Mem[8]` (also `r5`) |

### Functional mode

```sh
cargo run --release -- programs/B1 --mode functional
cargo run --release -- programs/B2 --mode functional
cargo run --release -- programs/B3 --mode functional
cargo run --release -- programs/B4 --mode functional
```

### Pipeline mode

```sh
cargo run --release -- programs/B1 --mode pipeline
cargo run --release -- programs/B2 --mode pipeline
cargo run --release -- programs/B3 --mode pipeline
cargo run --release -- programs/B4 --mode pipeline
```

### Pipeline diagram (trace)

```sh
cargo run --release -- programs/B1 --mode pipeline --trace
cargo run --release -- programs/B2 --mode pipeline --trace
cargo run --release -- programs/B3 --mode pipeline --trace
cargo run --release -- programs/B4 --mode pipeline --trace
```

Each row shows the cycle, the instruction (address and disassembly) in each
pipeline register, and a note for taken branches, calls and returns. `--` is a
bubble. There are no stalls, because CAPY (EECE.4821) has no hazard hardware:
programs avoid hazards with NOPs and branch delay slots, as described in the
write-up. Example (B2):

```
cycle | IF/ID                | EX                   | MEM/WB               | note
---------------------------------------------------------------------------------
    1 | 0x00 LD   r12, 0(r4) | --                   | --                   |
    2 | 0x01 CAL  0x05       | 0x00 LD   r12, 0(r4) | --                   |
    3 | 0x02 LD   r13, 1(r4) | 0x01 CAL  0x05       | 0x00 LD   r12, 0(r4) | taken -> 0x05 (slot in IF/ID runs)
```

### Expected results with the included inputs

| Benchmark | Inputs | Result | Functional cycles | Pipeline cycles | Retired | Pipeline CPI |
|---|---|---|---|---|---|---|
| B1 | 3, 14, 7, 0, 15, 9, 2, 11 | `Mem[8] = 0x003D` (61) | 46 | 48 | 46 | 1.043 |
| B2 | 13, 11 | `Mem[2] = 0x008F` (143) | 36 | 38 | 36 | 1.056 |
| B3 | 6, 7, 5, 9 | `Mem[4] = 0x0057` (87) | 66 | 68 | 66 | 1.030 |
| B4 | x = 3, 14, 7, 9; y = 11, 2, 13, 6 | `Mem[8] = 0x00CE` (206) | 137 | 139 | 137 | 1.015 |

Pipeline cycles are always retired + 2 (the cycles to fill the 3-stage pipeline).
Both modes end with identical registers and memory on every benchmark.

### Saved output

`output/` holds the output of every benchmark in both modes, plus the traces.
To regenerate it (bash, macOS/Linux/Git Bash):

```sh
cargo build --release
for b in B1 B2 B3 B4; do
  for m in functional pipeline; do
    ./target/release/capy programs/$b --mode $m > output/${b}_$m.txt
  done
  ./target/release/capy programs/$b --mode pipeline --trace > output/${b}_trace.txt
done
```

## Self-check and tests

```sh
cargo test --release
```

The unit tests cover instruction decoding, each instruction in both modes,
branch delay slots, register windows, and the S6 self-check: run a benchmark in
functional and in pipeline mode and assert that the registers, window pointer,
PC, data memory and retired count are identical, and that pipeline cycles equal
retired + 2.

## Program file format

A program is a folder with two plain text files. Both use the same format:

- One 16-bit word per line, written as **exactly 4 hex digits** (`0`–`9`,
  `A`–`F`, either case, no `0x` prefix).
- `#` starts a comment that runs to the end of the line. Comments can follow a
  word or take a whole line.
- Blank and comment-only lines are skipped and do not take an address.

**`program.hex`** (required): instruction memory. The first word is loaded at
address `0x0000`, the next at `0x0001`, and so on. Execution starts at PC = 0
and stops at `HALT` (`F000`).

**`data.hex`** (optional): initial data memory, loaded the same way from
address `0x0000`. Without it, data memory starts all zero (the simulator prints
a note).

Instruction and data memory are separate, 65,536 words each; everything not
loaded starts at zero, as do all registers.

Example `data.hex` for B2:

```
# B2 inputs: a = Mem[0], b = Mem[1]
000D # Mem[0]  a = 13
000B # Mem[1]  b = 11
```

Example `program.hex` lines:

```
5C40 # 0x00 main: LD r12, 0(r4)
C005 #      CAL  mul
F000 #      HALT
```

## Source layout

| File | Contents |
|---|---|
| `src/main.rs` | Command-line parsing and the run loop |
| `src/loader.rs` | Reads `program.hex` / `data.hex` |
| `src/isa.rs` | Instruction decoding and disassembly (`Display`) |
| `src/exec.rs` | Shared execute logic |
| `src/cpu.rs` | Architectural state: registers, windows, memory, statistics, the final dump |
| `src/cpu/functional.rs` | Functional (one instruction per step) simulator |
| `src/cpu/pipeline.rs` | 3-stage pipeline simulator and the trace diagram |
| `src/error.rs` | Error types |

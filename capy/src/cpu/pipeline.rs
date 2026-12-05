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

type Slot = Option<(u16, Instr)>;

#[derive(Clone, Copy, Debug)]
struct TraceRow {
    if_id: Slot,
    ex: Slot,
    mem_wb: Slot,
    redirect: Option<u16>, 
}

pub struct PipelineCpu {
    cpu: Cpu,
    i_alu: Option<IAlu>,
    alu_mem: Option<AluMem>,
    halted: bool,
    fetching: bool,
    last: TraceRow,
}

impl PipelineCpu {
    pub fn new(cpu : Cpu) -> Self {
        Self{
            cpu : cpu,
            i_alu : None,
            alu_mem : None,
            halted : false,
            fetching: true,
            last: TraceRow { if_id: None, ex: None, mem_wb: None, redirect: None },
        }
    }

    pub fn halted(&self) -> bool {
        self.halted
    }
    pub fn dump(&self) {
        self.cpu.dump();
    }

    //Column widths for the trace. A cell is "0x06 BNEZ r4, -3".
    const CELL: usize = 20;

    //Prints one cell: the instruction and its PC, or "--" for a bubble.
    fn cell(slot: Slot) -> String {
        match slot {
            Some((pc, instr)) => format!("0x{:02X} {}", pc, instr),
            None => "--".into(),
        }
    }

    //Header
    pub fn trace_header() -> String {
        let w = Self::CELL;
        let head = format!("{:>5} | {:<w$} | {:<w$} | {:<w$} | {}", "cycle", "IF/ID", "EX", "MEM/WB", "note");
        let rule = "-".repeat(head.len());
        format!("{head}\n{rule}")
    }

    //One row of the --trace diagram what sat in each stage during the last tick.
    pub fn trace_row(&self) -> String {
        let w = Self::CELL;
        let r = self.last;
        let mut note = String::new();
        if let Some(target) = r.redirect {
            note = format!("taken -> 0x{:02X} (slot in IF/ID runs)", target);
        }
        if self.halted {
            note = "HALT retired".into();
        }
        format!(
            "{:>5} | {:<w$} | {:<w$} | {:<w$} | {}",
            self.cpu.stats.cycles,
            Self::cell(r.if_id),
            Self::cell(r.ex),
            Self::cell(r.mem_wb),
            note
        ).trim_end().to_string()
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
        if self.halted {
            return Err(SimError::StepWhileHalted { pc: self.cpu.pc() });
        } //Don't clock the CPU while halted.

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

        // Remember who was in each stage this cycle, before the latches move (for --trace)
        self.last = TraceRow {
            if_id: next_i_alu.map(|l| (l.pc, l.instr)),
            ex: cur_i_alu.map(|l| (l.pc, l.instr)),
            mem_wb: cur_alu_mem.map(|l| (l.pc, l.instr)),
            redirect: transfer.as_ref().map(|t| t.target),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cpu::functional::FunctionalCpu;

    // ---------------- helpers ----------------

    /// Fresh pipeline with a program and data loaded, not ticked yet.
    fn pipe(program: &[u16], data: &[u16]) -> PipelineCpu {
        let mut p = PipelineCpu::new(Cpu::new());
        p.load_program(program);
        p.load_memory(data);
        p
    }

    /// Tick until HALT retires. Panics on an error or a runaway program.
    fn run_pipe(program: &[u16], data: &[u16]) -> PipelineCpu {
        let mut p = pipe(program, data);
        for _ in 0..1000 {
            if p.halted {
                return p;
            }
            p.tick().unwrap();
        }
        panic!("pipeline did not halt within 1000 cycles");
    }

    /// Tick until tick() returns an error, and hand back that error.
    fn run_pipe_until_err(program: &[u16]) -> SimError {
        let mut p = pipe(program, &[]);
        for _ in 0..1000 {
            if let Err(e) = p.tick() {
                return e;
            }
        }
        panic!("pipeline never errored within 1000 cycles");
    }

    fn run_func(program: &[u16], data: &[u16]) -> FunctionalCpu {
        let mut f = FunctionalCpu::new(Cpu::new());
        f.load_program(program);
        f.load_memory(data);
        for _ in 0..1000 {
            if f.halted() {
                return f;
            }
            f.step().unwrap();
        }
        panic!("functional did not halt within 1000 steps");
    }

    /// The S6 self-check: same architectural state at HALT.
    /// Cycles are allowed to differ, that's the whole point of the pipeline.
    fn assert_same_state(f: &Cpu, p: &Cpu) {
        assert_eq!(f.regs, p.regs, "physical registers differ");
        assert_eq!(f.cwp, p.cwp, "CWP differs");
        assert_eq!(f.depth, p.depth, "window depth differs");
        assert_eq!(f.pc, p.pc, "final PC differs");
        assert!(f.dmem == p.dmem, "data memory differs"); // assert_eq! would print 65536 words
        assert_eq!(f.stats.retired, p.stats.retired, "retired count differs");
    }

    /// Shorthand for "which instruction (by PC) sits in each latch right now".
    /// None means a bubble.
    fn latches(p: &PipelineCpu) -> (Option<u16>, Option<u16>) {
        (p.i_alu.map(|l| l.pc), p.alu_mem.map(|l| l.pc))
    }

    // ---------------- fill / drain ----------------

    #[test]
    fn latches_fill_and_drain_cycle_by_cycle() {
        let mut p = pipe(&[
            0x8401, // 0: LI r4, 1
            0x8502, // 1: LI r5, 2
            0x8603, // 2: LI r6, 3
            0xF000, // 3: HALT
        ], &[]);

        // Reset: both latches are bubbles.
        assert_eq!(latches(&p), (None, None));

        // (I/ALU, ALU/MEM) after each tick, and how many have retired.
        let expected = [
            ((Some(0), None),    0), // 1: LI r4 fetched
            ((Some(1), Some(0)), 0), // 2: LI r4 in EX
            ((Some(2), Some(1)), 1), // 3: LI r4 retires
            ((Some(3), Some(2)), 2), // 4: HALT fetched, fetch turns off
            ((None,    Some(3)), 3), // 5: bubble enters behind HALT
            ((None,    None),    4), // 6: HALT retires
        ];
        for (cycle, (want, retired)) in expected.iter().enumerate() {
            p.tick().unwrap();
            assert_eq!(latches(&p), *want, "latches wrong after cycle {}", cycle + 1);
            assert_eq!(p.cpu.stats.retired, *retired, "retired wrong after cycle {}", cycle + 1);
        }
        assert!(p.halted);
        assert_eq!(p.cpu.reg(6), 3);
    }

    #[test]
    fn halt_is_not_seen_until_it_retires() {
        // HALT sits in the pipe for 2 cycles before it takes effect.
        let mut p = pipe(&[0xF000], &[]);
        p.tick().unwrap(); // HALT in I/ALU
        assert!(!p.halted, "halted while HALT was only fetched");
        p.tick().unwrap(); // HALT in ALU/MEM
        assert!(!p.halted, "halted while HALT was only in EX");
        p.tick().unwrap(); // HALT retires in S3
        assert!(p.halted);
        assert_eq!(p.cpu.stats.cycles, 3);
        assert_eq!(p.cpu.stats.retired, 1);
    }

    #[test]
    fn fill_cost_straight_line() {
        // 6 instructions, no stalls: cycles = retired + 2 (one per extra stage).
        let p = run_pipe(&[
            0x8401, 0x8502, 0x8603, 0x8704, 0x8805, // five LIs
            0xF000,                                 // HALT
        ], &[]);
        assert_eq!(p.cpu.stats.retired, 6);
        assert_eq!(p.cpu.stats.cycles, 6 + 2);
    }

    #[test]
    fn fill_cost_with_loop_and_delay_slots() {
        // Branches cost nothing extra because the delay slot is real work
        // (it retires), so the only overhead is still the 2 cycle fill.
        let p = run_pipe(&[
            0x8403, // 0: LI   r4, 3
            0x8500, // 1: LI   r5, 0
            0x444F, // 2: ADDI r4, r4, -1   loop:
            0x0000, // 3: NOP               hazard gap: r4 written 2 lines up
            0xA4FE, // 4: BNEZ r4, -2       -> 2
            0x4551, // 5: ADDI r5, r5, 1    delay slot
            0xF000, // 6: HALT
        ], &[]);
        // 2 setup + 3 iterations * 4 + HALT
        assert_eq!(p.cpu.stats.retired, 2 + 3 * 4 + 1);
        assert_eq!(p.cpu.stats.cycles, p.cpu.stats.retired + 2);
        assert_eq!(p.cpu.reg(5), 3);
    }

    // ---------------- --trace (S5) ----------------

    #[test]
    fn trace_shows_each_stage_and_bubbles() {
        let mut p = pipe(&[
            0x8401, // 0: LI r4, 1
            0xF000, // 1: HALT
        ], &[]);
        let mut rows = Vec::new();
        while !p.halted {
            p.tick().unwrap();
            rows.push(p.trace_row());
        }
        // Cell order is IF/ID | EX | MEM/WB
        assert!(rows[0].contains("0x00 LI   r4, 1") && rows[0].matches("--").count() == 2, "{}", rows[0]);
        assert!(rows[1].starts_with("    2 | 0x01 HALT"), "{}", rows[1]);
        // Fetch stopped after HALT, so IF/ID is a bubble while it drains
        assert!(rows[2].starts_with("    3 | --"), "{}", rows[2]);
        assert!(rows[3].contains("HALT retired"), "{}", rows[3]);
        assert_eq!(rows.len(), 4);
    }

    #[test]
    fn trace_notes_taken_branch() {
        let mut p = pipe(&[
            0x8400, // 0: LI   r4, 0
            0x0000, // 1: NOP
            0x9404, // 2: BEQZ r4, +4      -> 6
            0x0000, // 3: NOP              slot
            0xF000, 0xF000,
            0xF000, // 6: HALT
        ], &[]);
        for _ in 0..4 {
            p.tick().unwrap();
        }
        // Cycle 4: BEQZ is in EX and its slot is being fetched
        let row = p.trace_row();
        assert!(row.contains("0x03 NOP") && row.contains("0x02 BEQZ r4, +4"), "{row}");
        assert!(row.contains("taken -> 0x06"), "{row}");
    }

    // ---------------- HALT ----------------

    #[test]
    fn nothing_after_halt_executes_and_pc_stops() {
        let program = [
            0x8401, // 0: LI r4, 1
            0xF000, // 1: HALT
            0x8402, // 2: LI r4, 2        must never be fetched
            0x8503, // 3: LI r5, 3        must never be fetched
        ];
        let p = run_pipe(&program, &[]);
        assert_eq!(p.cpu.reg(4), 1, "instruction after HALT ran");
        assert_eq!(p.cpu.reg(5), 0, "instruction after HALT ran");
        assert_eq!(p.cpu.pc(), 2, "PC kept advancing while the pipe drained");

        let f = run_func(&program, &[]);
        assert_eq!(f.cpu().pc(), p.cpu.pc(), "final PC differs from functional");
    }

    #[test]
    fn tick_after_halt_errors() {
        let mut p = run_pipe(&[0xF000], &[]);
        let cycles = p.cpu.stats.cycles;
        assert!(
            matches!(p.tick(), Err(SimError::StepWhileHalted { .. })),
            "tick after HALT should error"
        );
        assert_eq!(p.cpu.stats.cycles, cycles, "a refused tick still counted a cycle");
    }

    // ---------------- data hazards (no forwarding) ----------------

    #[test]
    fn back_to_back_dependency_reads_stale_value() {
        // No forwarding: ADDI reads r4 in S1 while LI is still in EX,
        // so it sees the OLD r4 (0). Functional mode has no pipe, so it sees 5.
        // This is the hazard the "one instruction between" rule exists for.
        let program = [
            0x8405, // LI   r4, 5
            0x4541, // ADDI r5, r4, 1    too close to LI
            0xF000, // HALT
        ];
        let p = run_pipe(&program, &[]);
        let f = run_func(&program, &[]);
        assert_eq!(p.cpu.reg(5), 1, "pipeline should read stale r4 = 0");
        assert_eq!(f.cpu().reg(5), 6, "functional should read r4 = 5");
    }

    #[test]
    fn one_instruction_gap_is_enough() {
        // Producer in S3 writes in the same cycle the consumer reads in S1,
        // and S3 runs first, so one gap is enough. Loads included.
        let program = [
            0x8405, // LI   r4, 5
            0x0000, // NOP
            0x4541, // ADDI r5, r4, 1    r5 = 6
            0x5600, // LD   r6, 0(r0)    r6 = Mem[0] = 0x0040
            0x0000, // NOP
            0x1765, // ADD  r7, r6, r5   r7 = 0x0046
            0xF000, // HALT
        ];
        let p = run_pipe(&program, &[0x0040]);
        assert_eq!(p.cpu.reg(5), 6);
        assert_eq!(p.cpu.reg(7), 0x0046);
    }

    // ---------------- delay slots ----------------

    #[test]
    fn branch_resolves_in_ex_with_delay_slot_behind_it() {
        let mut p = pipe(&[
            0x8400, // 0: LI   r4, 0
            0x0000, // 1: NOP
            0x9404, // 2: BEQZ r4, +4      -> 6
            0x8501, // 3: LI   r5, 1       delay slot: must run
            0x8601, // 4: LI   r6, 1       skipped
            0x8701, // 5: LI   r7, 1       skipped
            0x8801, // 6: LI   r8, 1       target
            0xF000, // 7: HALT
        ], &[]);
        p.tick().unwrap(); // LI in I/ALU
        p.tick().unwrap(); // NOP
        p.tick().unwrap(); // BEQZ fetched
        assert_eq!(latches(&p), (Some(2), Some(1)));
        p.tick().unwrap(); // BEQZ in EX: takes the branch at the clock edge

        // Right after the edge: BEQZ moved on, the slot is behind it,
        // and the next fetch will be the target, not 4.
        assert_eq!(latches(&p), (Some(3), Some(2)));
        assert_eq!(p.cpu.pc(), 6, "branch target not taken at the clock edge");

        p.tick().unwrap();
        assert_eq!(latches(&p), (Some(6), Some(3)), "target should follow the slot");

        while !p.halted {
            p.tick().unwrap();
        }
        assert_eq!(p.cpu.reg(5), 1, "delay slot didn't run");
        assert_eq!(p.cpu.reg(6), 0, "fell through after a taken branch");
        assert_eq!(p.cpu.reg(7), 0, "fell through after a taken branch");
        assert_eq!(p.cpu.reg(8), 1, "didn't land on target");
    }

    #[test]
    fn not_taken_branch_falls_through() {
        let p = run_pipe(&[
            0x8401, // 0: LI   r4, 1
            0x0000, // 1: NOP
            0x9403, // 2: BEQZ r4, +3      not taken
            0x8501, // 3: LI   r5, 1       delay slot
            0x8601, // 4: LI   r6, 1       must run
            0xF000, // 5: HALT
        ], &[]);
        assert_eq!(p.cpu.reg(5), 1);
        assert_eq!(p.cpu.reg(6), 1, "not-taken branch skipped an instruction");
    }

    // ---------------- register windows ----------------

    #[test]
    fn cal_pushes_window_after_delay_slot_reads_operands() {
        let mut p = pipe(&[
            0xC004, // 0: CAL 4
            0x8D07, // 1: LI  r13, 7       delay slot: caller's window
            0xF000, // 2:
            0xF000, // 3:
            0xF000, // 4: callee: HALT
        ], &[]);
        p.tick().unwrap(); // CAL fetched
        assert_eq!(p.cpu.cwp, 0);
        p.tick().unwrap(); // CAL in EX, slot fetched, window pushes at the edge

        assert_eq!(p.cpu.cwp, 1, "CAL should push at the end of EX");
        assert_eq!(p.cpu.depth, 1);
        assert_eq!(p.cpu.pc(), 4);
        // The slot was decoded BEFORE the push, so its destination is the
        // caller's r13 (physical 9), not the callee's r13 (physical 21).
        let slot = p.i_alu.expect("delay slot should be in I/ALU");
        assert_eq!(slot.pc, 1);
        assert_eq!(slot.dest, Some(Phys(9)), "delay slot decoded in the wrong window");

        while !p.halted {
            p.tick().unwrap();
        }
        // Caller's o1 (r13) is the callee's i1 (r1).
        assert_eq!(p.cpu.reg(1), 7, "CAL slot value didn't land in caller's outs");
    }

    #[test]
    fn cal_ret_round_trip_matches_functional() {
        // Like the functional test, but pipeline-safe: the CAL slot writes
        // r13, so the callee can't read it (as r1) in its FIRST instruction.
        let program = [
            0x8C05, // 0: LI   r12, 5      arg 0
            0xC005, // 1: CAL  5           link r15 = 3
            0x8D07, // 2: LI   r13, 7      delay slot, CALLER's window: arg 1
            0x44E0, // 3: MOV  r4, r14     return lands here
            0xF000, // 4: HALT
            // ---- callee at 5 ----
            0x0000, // 5: NOP              hazard gap: r1 written by CAL's slot
            0x1201, // 6: ADD  r2, r0, r1  5 + 7 = 12
            0xD000, // 7: RET              -> r3 = 3
            0x0000, // 8: NOP              delay slot
        ];
        let p = run_pipe(&program, &[]);
        let f = run_func(&program, &[]);
        assert_eq!(p.cpu.reg(15), 3, "CAL link should be CAL address + 2");
        assert_eq!(p.cpu.reg(4), 12, "result didn't come back through r14");
        assert_eq!(p.cpu.cwp, 0, "RET didn't pop");
        assert_same_state(f.cpu(), &p.cpu);
    }

    #[test]
    fn ret_delay_slot_runs_in_callee_window() {
        // RET's slot is decoded before the pop, so writing r2 there
        // lands in the caller's r14 (they're the same physical register).
        let p = run_pipe(&[
            0xC003, // 0: CAL  3
            0x0000, // 1: NOP              slot
            0xF000, // 2: HALT             return lands here
            // ---- callee at 3 ----
            0xD000, // 3: RET              -> r3 = 2
            0x822A, // 4: LI   r2, 42      slot: callee's r2
        ], &[]);
        assert_eq!(p.cpu.cwp, 0);
        assert_eq!(p.cpu.reg(14), 42, "RET slot didn't run in callee window");
    }

    #[test]
    fn window_overflow_reported_at_same_pc_as_functional() {
        let program = [
            0xC002, 0x0000, // 0: CAL 2
            0xC004, 0x0000, // 2: CAL 4
            0xC006, 0x0000, // 4: CAL 6
            0xC008, 0x0000, // 6: CAL 8      4th push: overflow
        ];
        assert_eq!(run_pipe_until_err(&program), SimError::WindowOverflow { pc: 7 });
    }

    // ---------------- S6: pipeline == functional ----------------

    #[test]
    fn matches_functional_loop_and_memory() {
        // Sum Mem[0..4] into Mem[4]. Hazard-safe: every consumer is at
        // least 2 instructions after its producer.
        let program = [
            0x8400, // 0: LI   r4, 0       ptr
            0x8504, // 1: LI   r5, 4       count
            0x8600, // 2: LI   r6, 0       sum
            0x5740, // 3: LD   r7, 0(r4)   loop:
            0x4441, // 4: ADDI r4, r4, 1
            0x1667, // 5: ADD  r6, r6, r7
            0x455F, // 6: ADDI r5, r5, -1
            0x0000, // 7: NOP
            0xA5FB, // 8: BNEZ r5, -5      -> 3
            0x0000, // 9: NOP              slot
            0x6640, // 10: ST  r6, 0(r4)   Mem[4] = sum
            0xF000, // 11: HALT
        ];
        let data = [1, 2, 3, 4];
        let p = run_pipe(&program, &data);
        let f = run_func(&program, &data);
        assert_same_state(f.cpu(), &p.cpu);
        assert_eq!(p.cpu.load(4), 10);
    }

    #[test]
    fn matches_functional_on_b2() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("programs/B2");

        let mut base = Cpu::new();
        base.read_program(dir.clone()).unwrap();
        let mut p = PipelineCpu::new(base);
        while !p.halted {
            p.tick().unwrap();
        }

        let mut base = Cpu::new();
        base.read_program(dir).unwrap();
        let mut f = FunctionalCpu::new(base);
        while !f.halted() {
            f.step().unwrap();
        }

        assert_same_state(f.cpu(), &p.cpu);
        assert_eq!(p.cpu.stats.cycles, p.cpu.stats.retired + 2);
    }
}


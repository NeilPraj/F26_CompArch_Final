use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SimError {
    IllegalInstruction { word: u16 },
    StepWhileHalted {pc : u16},
    // WindowOverflow { pc: u16 },
    // WindowUnderflow { pc: u16 },
    // BranchInDelaySlot { pc: u16 },
}

impl fmt::Display for SimError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            SimError::IllegalInstruction { word } => {
                write!(f, "illegal instruction 0x{word:04X}")
            }
            SimError::StepWhileHalted { pc } => {
                write!(f, "Attempted to step cpu while halted at 0x{pc:04x}")
            }
            // SimError::WindowOverflow { pc } => {
            //     write!(f, "CAL past window 3 at PC 0x{pc:04X}")
            // }
            // SimError::WindowUnderflow { pc } => {
            //     write!(f, "RET from window 0 at PC 0x{pc:04X}")
            // }
            // SimError::BranchInDelaySlot { pc } => {
            //     write!(f, "control transfer in delay slot at PC 0x{pc:04X}")
            // }
        }
    }
}

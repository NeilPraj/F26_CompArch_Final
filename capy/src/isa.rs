
use std::fmt;

use crate::error::SimError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instr {
    And  { rd: u8, rs: u8, rt: u8 },
    Add  { rd: u8, rs: u8, rt: u8 },
    Srl  { rd: u8, rs: u8 },
    Addi { rd: u8, rs: u8, imm: i16 },  // already sign-extended
    Ld   { rd: u8, rs: u8, off: u16 },  // already zero-extended
    St   { rd: u8, rs: u8, off: u16 },
    Li   { r: u8, imm: i16 },
    Beqz { r: u8, off: i16 },
    Bnez { r: u8, off: i16 },
    Cal  { target: u16 },
    Ret,
    Halt,
}

pub fn decode(w: u16) -> Result<Instr, SimError> {
    let op = (w >> 12) as u8;
    let a  = ((w >> 8) & 0xF) as u8;   // rd / r
    let b  = ((w >> 4) & 0xF) as u8;   // rs
    let c  = (w & 0xF) as u8;          // rt / imm4

    // #[cfg(debug_assertions)]
    // {
    //     println!("Read value: 0x{:X} (0b{:016b})", w, w);
    //     println!("Opcode: 0x{:X} (0b{:04b})", op, op);
    //     println!("First nibble: 0x{:X} (0b{:04b})", a, a);
    //     println!("Second nibble: 0x{:X} (0b{:04b})", b, b);
    //     println!("Third nibble: 0x{:X} (0b{:04b})", c, c);
    // }

    // Immediates
    let imm4_s = ((c << 4) as i8 >> 4) as i16;      // ADDI: sign-extend nibble
    let imm4_z = c as u16;                          // LD/ST: zero-extend nibble
    let imm8   = (((b << 4) | c) as i8) as i16;     // LI/BEQZ/BNEZ: sign-extend byte
    let target = w & 0x0FFF;                        // CAL: zero-extended target12

    match op {
        // C-type
        0x0 => Ok(Instr::And { rd: a, rs: b, rt: c }),
        0x1 => Ok(Instr::Add { rd: a, rs: b, rt: c }),
        0x2 if c == 0 => Ok(Instr::Srl { rd: a, rs: b }),

        // A-type
        0x4 => Ok(Instr::Addi { rd: a, rs: b, imm: imm4_s }),
        0x5 => Ok(Instr::Ld   { rd: a, rs: b, off: imm4_z }),
        0x6 => Ok(Instr::St   { rd: a, rs: b, off: imm4_z }),

        // P-type
        0x8 => Ok(Instr::Li   { r: a, imm: imm8 }),
        0x9 => Ok(Instr::Beqz { r: a, off: imm8 }),
        0xA => Ok(Instr::Bnez { r: a, off: imm8 }),

        // Y-type
        0xC => Ok(Instr::Cal { target }),
        0xD if target == 0 => Ok(Instr::Ret),
        0xF if target == 0 => Ok(Instr::Halt),

        //Invalid case
        _ => Err(SimError::IllegalInstruction { word: w }),
    }
}

impl Instr {
    pub fn is_transfer(self) -> bool {
        matches!(self, Instr::Beqz {..} | Instr::Bnez {..} | Instr::Cal {..} | Instr::Ret )
    }
}

impl fmt::Display for Instr {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match *self {
            // 0x0000 is AND r0, r0, r0, which the .asm files call NOP
            Instr::And { rd: 0, rs: 0, rt: 0 } => write!(f, "NOP"),

            Instr::And  { rd, rs, rt }  => write!(f, "AND  r{rd}, r{rs}, r{rt}"),
            Instr::Add  { rd, rs, rt }  => write!(f, "ADD  r{rd}, r{rs}, r{rt}"),
            Instr::Srl  { rd, rs }      => write!(f, "SRL  r{rd}, r{rs}"),
            Instr::Addi { rd, rs, imm } => write!(f, "ADDI r{rd}, r{rs}, {imm}"),
            Instr::Ld   { rd, rs, off } => write!(f, "LD   r{rd}, {off}(r{rs})"),
            Instr::St   { rd, rs, off } => write!(f, "ST   r{rd}, {off}(r{rs})"),
            Instr::Li   { r, imm }      => write!(f, "LI   r{r}, {imm}"),
            // {:+} always prints the sign, so a branch reads "+4" / "-3"
            Instr::Beqz { r, off }      => write!(f, "BEQZ r{r}, {off:+}"),
            Instr::Bnez { r, off }      => write!(f, "BNEZ r{r}, {off:+}"),
            Instr::Cal  { target }      => write!(f, "CAL  0x{target:02X}"),
            Instr::Ret                  => write!(f, "RET"),
            Instr::Halt                 => write!(f, "HALT"),
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_cal() {
        assert_eq!(decode(0xC005), Ok(Instr::Cal { target: 5 }));
    }

    #[test]
    fn bnez_negative_offset() {
        // BNEZ back 5
        assert!(matches!(decode(0xA0FB), Ok(Instr::Bnez { off: -5, .. })));
    }

    #[test]
    fn display_matches_asm_syntax() {
        assert_eq!(decode(0x8408).unwrap().to_string(), "LI   r4, 8");
        assert_eq!(decode(0x444F).unwrap().to_string(), "ADDI r4, r4, -1");
        assert_eq!(decode(0x5760).unwrap().to_string(), "LD   r7, 0(r6)");
        assert_eq!(decode(0x6548).unwrap().to_string(), "ST   r5, 8(r4)");
        assert_eq!(decode(0xA4FD).unwrap().to_string(), "BNEZ r4, -3");
        assert_eq!(decode(0x0000).unwrap().to_string(), "NOP");
        assert_eq!(decode(0xF000).unwrap().to_string(), "HALT");
    }

    #[test]
    fn spare_opcode_is_illegal() {
        assert_eq!(decode(0x3000), Err(SimError::IllegalInstruction { word: 0x3000 }));
    }
}

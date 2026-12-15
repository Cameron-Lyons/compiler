use std::collections::HashMap;
use std::fmt::{self, Display, Formatter};
use std::sync::OnceLock;
use strum::{EnumCount, EnumIter, IntoEnumIterator};

#[derive(Debug, Clone, Eq, PartialEq)]
pub enum OpCodeError {
    UndefinedOpcode(Opcode),
    MissingDefinition(Opcode),
    InvalidOpcodeByte { byte: u8, position: Option<usize> },
    OperandCountMismatch { expected: usize, got: usize },
    OperandOutOfRange { operand: usize, width: usize },
    UnsupportedOperandWidth(usize),
    TruncatedOperands { expected: usize, available: usize },
}

impl Display for OpCodeError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            OpCodeError::UndefinedOpcode(op) => write!(f, "undefined opcode: {:?}", op),
            OpCodeError::MissingDefinition(op) => write!(f, "missing definition for {:?}", op),
            OpCodeError::InvalidOpcodeByte { byte, position } => match position {
                Some(position) => write!(
                    f,
                    "invalid opcode byte: 0x{:02x} at position {}",
                    byte, position
                ),
                None => write!(f, "invalid opcode byte: 0x{:02x}", byte),
            },
            OpCodeError::OperandCountMismatch { expected, got } => {
                write!(
                    f,
                    "operand count mismatch: expected {}, got {}",
                    expected, got
                )
            }
            OpCodeError::OperandOutOfRange { operand, width } => {
                write!(f, "operand {} does not fit in {} byte(s)", operand, width)
            }
            OpCodeError::UnsupportedOperandWidth(width) => {
                write!(f, "unsupported operand width: {}", width)
            }
            OpCodeError::TruncatedOperands {
                expected,
                available,
            } => {
                write!(
                    f,
                    "truncated operands: expected {} byte(s), only {} available",
                    expected, available
                )
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instructions {
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct OpcodeDefinition {
    pub name: &'static str,
    pub operand_widths: &'static [usize],
}

#[repr(u8)]
#[derive(Debug, Hash, Eq, Clone, Copy, PartialEq, EnumCount, EnumIter)]
pub enum Opcode {
    OpConst,
    OpAdd,
    OpPop,
    OpSub,
    OpMul,
    OpDiv,
    OpTrue,
    OpFalse,
    OpEqual,
    OpNotEqual,
    OpGreaterThan,
    OpMinus,
    OpBang,
    OpJumpNotTruthy,
    OpJump,
    OpNull,
    OpGetGlobal,
    OpSetGlobal,
    OpArray,
    OpHash,
    OpIndex,
    OpCall,
    OpReturnValue,
    OpReturn,
    OpGetLocal,
    OpSetLocal,
    OpGetBuiltin,
    OpClosure,
    OpGetFree,
    OpCurrentClosure,
    OpModulo,
    OpTailCall,
}

static DEFINITIONS: OnceLock<HashMap<Opcode, OpcodeDefinition>> = OnceLock::new();

pub fn definitions() -> &'static HashMap<Opcode, OpcodeDefinition> {
    DEFINITIONS.get_or_init(|| {
        const DEFS: &[(Opcode, &str, &[usize])] = &[
            (Opcode::OpConst, "OpConst", &[2]),
            (Opcode::OpAdd, "OpAdd", &[]),
            (Opcode::OpPop, "OpPop", &[]),
            (Opcode::OpSub, "OpSub", &[]),
            (Opcode::OpMul, "OpMul", &[]),
            (Opcode::OpDiv, "OpDiv", &[]),
            (Opcode::OpTrue, "OpTrue", &[]),
            (Opcode::OpFalse, "OpFalse", &[]),
            (Opcode::OpEqual, "OpEqual", &[]),
            (Opcode::OpNotEqual, "OpNotEqual", &[]),
            (Opcode::OpGreaterThan, "OpGreaterThan", &[]),
            (Opcode::OpMinus, "OpMinus", &[]),
            (Opcode::OpBang, "OpBang", &[]),
            (Opcode::OpJumpNotTruthy, "OpJumpNotTruthy", &[2]),
            (Opcode::OpJump, "OpJump", &[2]),
            (Opcode::OpNull, "OpNull", &[]),
            (Opcode::OpGetGlobal, "OpGetGlobal", &[2]),
            (Opcode::OpSetGlobal, "OpSetGlobal", &[2]),
            (Opcode::OpArray, "OpArray", &[2]),
            (Opcode::OpHash, "OpHash", &[2]),
            (Opcode::OpIndex, "OpIndex", &[]),
            (Opcode::OpCall, "OpCall", &[1]),
            (Opcode::OpReturn, "OpReturn", &[]),
            (Opcode::OpReturnValue, "OpReturnValue", &[]),
            (Opcode::OpGetLocal, "OpGetLocal", &[1]),
            (Opcode::OpSetLocal, "OpSetLocal", &[1]),
            (Opcode::OpGetBuiltin, "OpGetBuiltin", &[1]),
            (Opcode::OpClosure, "OpClosure", &[2, 1]),
            (Opcode::OpGetFree, "OpGetFree", &[1]),
            (Opcode::OpCurrentClosure, "OpCurrentClosure", &[]),
            (Opcode::OpModulo, "OpModulo", &[]),
            (Opcode::OpTailCall, "OpTailCall", &[1]),
        ];
        DEFS.iter()
            .map(|&(op, name, operand_widths)| {
                (
                    op,
                    OpcodeDefinition {
                        name,
                        operand_widths,
                    },
                )
            })
            .collect()
    })
}

pub fn make(op: Opcode, operands: &[usize]) -> Result<Instructions, OpCodeError> {
    let def = definitions()
        .get(&op)
        .ok_or(OpCodeError::UndefinedOpcode(op))?;

    if def.operand_widths.len() != operands.len() {
        return Err(OpCodeError::OperandCountMismatch {
            expected: def.operand_widths.len(),
            got: operands.len(),
        });
    }

    let mut bytes = Vec::with_capacity(1 + def.operand_widths.iter().sum::<usize>());
    bytes.push(op as u8);

    for (&operand, &width) in operands.iter().zip(def.operand_widths) {
        match width {
            2 => {
                let operand = u16::try_from(operand)
                    .map_err(|_| OpCodeError::OperandOutOfRange { operand, width })?;
                bytes.extend_from_slice(&operand.to_be_bytes());
            }
            1 => {
                let operand = u8::try_from(operand)
                    .map_err(|_| OpCodeError::OperandOutOfRange { operand, width })?;
                bytes.push(operand);
            }
            w => return Err(OpCodeError::UnsupportedOperandWidth(w)),
        }
    }

    Ok(Instructions { bytes })
}

pub fn read_operands(
    def: &OpcodeDefinition,
    bytes: &[u8],
) -> Result<(Vec<usize>, usize), OpCodeError> {
    let mut operands = Vec::with_capacity(def.operand_widths.len());
    let mut bytes_read = 0;

    for &width in def.operand_widths {
        if bytes.len() < bytes_read + width {
            return Err(OpCodeError::TruncatedOperands {
                expected: width,
                available: bytes.len().saturating_sub(bytes_read),
            });
        }

        match width {
            2 => {
                let buf = [bytes[bytes_read], bytes[bytes_read + 1]];
                operands.push(u16::from_be_bytes(buf) as usize);
                bytes_read += 2;
            }
            1 => {
                operands.push(bytes[bytes_read] as usize);
                bytes_read += 1;
            }
            0 => operands.push(0),
            w => return Err(OpCodeError::UnsupportedOperandWidth(w)),
        }
    }

    Ok((operands, bytes_read))
}

impl Instructions {
    pub fn merge<I: IntoIterator<Item = Self>>(instructions: I) -> Self {
        Self {
            bytes: instructions.into_iter().flat_map(|i| i.bytes).collect(),
        }
    }

    pub fn disassemble(&self) -> Result<String, OpCodeError> {
        let mut output = String::new();
        let mut pos = 0;

        while pos < self.bytes.len() {
            let op = self.bytes[pos];
            let opcode = cast_u8_to_opcode_at(op, pos)?;

            let def = definitions()
                .get(&opcode)
                .ok_or(OpCodeError::MissingDefinition(opcode))?;

            let (operands, read) = read_operands(def, &self.bytes[pos + 1..])?;

            output.push_str(&format!("{:04} {}\n", pos, def.display(&operands)));

            pos += 1 + read;
        }

        Ok(output)
    }

    pub fn string(&self) -> Result<String, OpCodeError> {
        self.disassemble()
    }

    pub fn data(&self) -> &[u8] {
        &self.bytes
    }

    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }
}

impl Display for OpcodeDefinition {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.name)?;
        for width in self.operand_widths {
            write!(f, " {}", width)?;
        }
        Ok(())
    }
}

impl OpcodeDefinition {
    fn display(&self, operands: &[usize]) -> String {
        match self.operand_widths.len() {
            0 => self.name.to_string(),
            _ => format!(
                "{} {}",
                self.name,
                operands
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(" ")
            ),
        }
    }
}

impl TryFrom<u8> for Opcode {
    type Error = OpCodeError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Opcode::iter()
            .nth(value as usize)
            .ok_or(OpCodeError::InvalidOpcodeByte {
                byte: value,
                position: None,
            })
    }
}

pub fn cast_u8_to_opcode(byte: u8) -> Result<Opcode, OpCodeError> {
    Opcode::try_from(byte)
}

pub fn make_instructions(op: Opcode, operands: &[usize]) -> Instructions {
    make(op, operands).expect("opcode definition and operands should be valid")
}

pub fn concat_instructions(instructions: Vec<Instructions>) -> Instructions {
    Instructions::merge(instructions)
}

fn cast_u8_to_opcode_at(byte: u8, position: usize) -> Result<Opcode, OpCodeError> {
    Opcode::try_from(byte).map_err(|_| OpCodeError::InvalidOpcodeByte {
        byte,
        position: Some(position),
    })
}

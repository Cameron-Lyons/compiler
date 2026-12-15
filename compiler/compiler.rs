use object::builtins::BUILT_INS;
use std::fmt;
use std::rc::Rc;

use object::Object;
use parser::ast::{BlockStatement, Expression, Integer, Literal, Node, Statement};
use parser::lexer::token::TokenKind;

use crate::op_code::Opcode::*;
use crate::op_code::{Instructions, OpCodeError, Opcode, cast_u8_to_opcode, make_instructions};
use crate::symbol_table::{Symbol, SymbolScope, SymbolTable};

struct CompilationScope {
    instructions: Instructions,
    last_instruction: EmittedInstruction,
    previous_instruction: EmittedInstruction,
}

impl Default for CompilationScope {
    fn default() -> Self {
        Self {
            instructions: Instructions { bytes: vec![] },
            last_instruction: EmittedInstruction {
                opcode: OpNull,
                position: 0,
            },
            previous_instruction: EmittedInstruction {
                opcode: OpNull,
                position: 0,
            },
        }
    }
}

pub struct Compiler {
    pub constants: Vec<Rc<Object>>,
    pub symbol_table: SymbolTable,
    scopes: Vec<CompilationScope>,
    scope_index: usize,
}

pub struct Bytecode {
    pub instructions: Instructions,
    pub constants: Vec<Rc<Object>>,
}

#[derive(Clone)]
pub struct EmittedInstruction {
    pub opcode: Opcode,
    pub position: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CompileError {
    ExpectedIdentifier,
    UndefinedVariable(String),
    UnexpectedPrefixOperator(TokenKind),
    UnexpectedInfixOperator(TokenKind),
    ScopeUnderflow,
    Opcode(OpCodeError),
}

impl fmt::Display for CompileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CompileError::ExpectedIdentifier => write!(f, "expected identifier"),
            CompileError::UndefinedVariable(name) => write!(f, "undefined variable '{}'", name),
            CompileError::UnexpectedPrefixOperator(op) => {
                write!(f, "unexpected prefix op: {}", op)
            }
            CompileError::UnexpectedInfixOperator(op) => {
                write!(f, "unexpected infix op: {}", op)
            }
            CompileError::ScopeUnderflow => write!(f, "cannot leave the root compilation scope"),
            CompileError::Opcode(err) => write!(f, "opcode error: {}", err),
        }
    }
}

impl Default for Compiler {
    fn default() -> Self {
        Self::new()
    }
}

impl Compiler {
    const PLACEHOLDER_ADDRESS: usize = 0;

    pub fn new() -> Self {
        Self::new_with_state(SymbolTable::new(), vec![])
    }

    pub fn new_with_state(symbol_table: SymbolTable, constants: Vec<Rc<Object>>) -> Self {
        for (key, value) in BUILT_INS.iter().enumerate() {
            symbol_table.define_builtin(key, value.0);
        }

        Compiler {
            constants,
            symbol_table,
            scopes: vec![CompilationScope::default()],
            scope_index: 0,
        }
    }

    pub fn compile(&mut self, node: &Node) -> Result<Bytecode, CompileError> {
        match node {
            Node::Program(p) => {
                for stmt in &p.body {
                    self.compile_stmt(stmt)?;
                }
            }
            Node::Statement(s) => {
                self.compile_stmt(s)?;
            }
            Node::Expression(e) => {
                self.compile_expr(e)?;
            }
        }

        Ok(self.bytecode())
    }

    fn compile_stmt(&mut self, s: &Statement) -> Result<(), CompileError> {
        match s {
            Statement::Let(let_statement) => {
                let name = match &let_statement.identifier.kind {
                    TokenKind::IDENTIFIER { name } => name,
                    _ => return Err(CompileError::ExpectedIdentifier),
                };
                self.compile_expr(&let_statement.expr)?;
                let symbol = self.symbol_table.define(name);
                if symbol.scope == SymbolScope::Global {
                    self.emit(Opcode::OpSetGlobal, &[symbol.index]);
                } else {
                    self.emit(Opcode::OpSetLocal, &[symbol.index]);
                }
                Ok(())
            }
            Statement::Return(r) => {
                self.compile_expr(&r.argument)?;
                self.emit(Opcode::OpReturnValue, &[]);
                Ok(())
            }
            Statement::Expr(e) => {
                self.compile_expr(e)?;
                self.emit(OpPop, &[]);
                Ok(())
            }
        }
    }

    fn compile_expr(&mut self, e: &Expression) -> Result<(), CompileError> {
        match e {
            Expression::IDENTIFIER(identifier) => {
                let symbol = self.symbol_table.resolve(&identifier.name);
                match symbol {
                    Some(symbol) => {
                        self.load_symbol(&symbol);
                    }
                    None => {
                        return Err(CompileError::UndefinedVariable(identifier.name.clone()));
                    }
                }
            }
            Expression::LITERAL(l) => match l {
                Literal::Integer(i) => {
                    let idx = self.add_constant(Object::Integer(i.raw));
                    self.emit(OpConst, &[idx]);
                }
                Literal::Boolean(i) => self.emit_bool(i.raw),
                Literal::String(s) => {
                    let idx = self.add_constant(Object::String(s.raw.clone()));
                    self.emit(OpConst, &[idx]);
                }
                Literal::Array(array) => {
                    for element in &array.elements {
                        self.compile_expr(element)?;
                    }
                    self.emit(OpArray, &[array.elements.len()]);
                }
                Literal::Hash(hash) => {
                    for (key, value) in &hash.elements {
                        self.compile_expr(key)?;
                        self.compile_expr(value)?;
                    }
                    self.emit(OpHash, &[hash.elements.len() * 2]);
                }
            },
            Expression::PREFIX(prefix) => {
                if self.try_constant_fold_prefix(prefix) {
                    return Ok(());
                }
                self.compile_expr(&prefix.operand)?;
                match prefix.op.kind {
                    TokenKind::MINUS => {
                        self.emit(OpMinus, &[]);
                    }
                    TokenKind::BANG => {
                        self.emit(OpBang, &[]);
                    }
                    _ => {
                        return Err(CompileError::UnexpectedPrefixOperator(
                            prefix.op.kind.clone(),
                        ));
                    }
                }
            }
            Expression::INFIX(infix) => {
                if self.try_constant_fold_infix(infix) {
                    return Ok(());
                }

                match infix.op.kind {
                    TokenKind::LT => {
                        self.compile_expr(&infix.right)?;
                        self.compile_expr(&infix.left)?;
                        self.emit(Opcode::OpGreaterThan, &[]);
                    }
                    TokenKind::LTE => {
                        self.compile_expr(&infix.left)?;
                        self.compile_expr(&infix.right)?;
                        self.emit(Opcode::OpGreaterThan, &[]);
                        self.emit(OpBang, &[]);
                    }
                    TokenKind::GTE => {
                        self.compile_expr(&infix.right)?;
                        self.compile_expr(&infix.left)?;
                        self.emit(Opcode::OpGreaterThan, &[]);
                        self.emit(OpBang, &[]);
                    }
                    _ => {
                        self.compile_expr(&infix.left)?;
                        self.compile_expr(&infix.right)?;
                        let op = match infix.op.kind {
                            TokenKind::PLUS => OpAdd,
                            TokenKind::MINUS => OpSub,
                            TokenKind::ASTERISK => OpMul,
                            TokenKind::SLASH => OpDiv,
                            TokenKind::PERCENT => Opcode::OpModulo,
                            TokenKind::GT => Opcode::OpGreaterThan,
                            TokenKind::EQ => Opcode::OpEqual,
                            TokenKind::NotEq => Opcode::OpNotEqual,
                            _ => {
                                return Err(CompileError::UnexpectedInfixOperator(
                                    infix.op.kind.clone(),
                                ));
                            }
                        };
                        self.emit(op, &[]);
                    }
                }
            }
            Expression::IF(if_node) => {
                self.compile_expr(&if_node.condition)?;
                let jump_not_truthy = self.emit(OpJumpNotTruthy, &[Self::PLACEHOLDER_ADDRESS]);
                self.compile_block_statement(&if_node.consequent)?;
                if self.last_instruction_is(OpPop) {
                    self.remove_last_pop();
                }

                let jump_pos = self.emit(OpJump, &[Self::PLACEHOLDER_ADDRESS]);
                let after_consequence_location = self.current_instruction().bytes.len();
                self.change_operand(jump_not_truthy, after_consequence_location)?;

                if let Some(alternate) = &if_node.alternate {
                    self.compile_block_statement(alternate)?;
                    if self.last_instruction_is(OpPop) {
                        self.remove_last_pop();
                    }
                } else {
                    self.emit(OpNull, &[]);
                }

                let after_alternative_location = self.current_instruction().bytes.len();
                self.change_operand(jump_pos, after_alternative_location)?;
            }
            Expression::While(while_node) => {
                let loop_start = self.current_instruction().bytes.len();
                self.compile_expr(&while_node.condition)?;
                let jump_not_truthy = self.emit(OpJumpNotTruthy, &[Self::PLACEHOLDER_ADDRESS]);
                self.compile_block_statement(&while_node.body)?;
                self.emit(OpJump, &[loop_start]);
                let after_loop = self.current_instruction().bytes.len();
                self.change_operand(jump_not_truthy, after_loop)?;
                self.emit(OpNull, &[]);
            }
            Expression::Index(index) => {
                self.compile_expr(&index.object)?;
                self.compile_expr(&index.index)?;
                self.emit(OpIndex, &[]);
            }
            Expression::FUNCTION(f) => {
                self.enter_scope();
                if !f.name.is_empty() {
                    self.symbol_table.define_function_name(&f.name);
                }
                for param in &f.params {
                    self.symbol_table.define(&param.name);
                }
                self.compile_block_statement(&f.body)?;
                if self.last_instruction_is(OpPop) {
                    if self.is_tail_recursive_call(&f.body, &f.name) {
                        let prev = self.scopes[self.scope_index].previous_instruction.clone();
                        if prev.opcode == OpCall {
                            self.scopes[self.scope_index].instructions.bytes[prev.position] =
                                Opcode::OpTailCall as u8;
                        }
                    }
                    self.replace_last_pop_with_return();
                }
                if !self.last_instruction_is(OpReturnValue) {
                    self.emit(OpReturn, &[]);
                }
                let num_locals = self.symbol_table.num_definitions();
                let free_symbols = self.symbol_table.free_symbols();
                let instructions = self.leave_scope()?;
                for symbol in &free_symbols {
                    self.load_symbol(symbol);
                }

                let compiled_function = Rc::new(object::CompiledFunction {
                    instructions: instructions.bytes,
                    num_locals,
                    num_parameters: f.params.len(),
                });

                let fn_index = self.add_constant(Object::CompiledFunction(compiled_function));
                self.emit(OpClosure, &[fn_index, free_symbols.len()]);
            }
            Expression::FunctionCall(fc) => {
                self.compile_expr(&fc.callee)?;
                for arg in &fc.arguments {
                    self.compile_expr(arg)?;
                }
                self.emit(OpCall, &[fc.arguments.len()]);
            }
        }

        Ok(())
    }

    fn load_symbol(&mut self, symbol: &Rc<Symbol>) {
        match symbol.scope {
            SymbolScope::Global => self.emit(OpGetGlobal, &[symbol.index]),
            SymbolScope::Local => self.emit(OpGetLocal, &[symbol.index]),
            SymbolScope::Builtin => self.emit(OpGetBuiltin, &[symbol.index]),
            SymbolScope::Free => self.emit(OpGetFree, &[symbol.index]),
            SymbolScope::Function => self.emit(OpCurrentClosure, &[]),
        };
    }

    pub fn bytecode(&self) -> Bytecode {
        Bytecode {
            instructions: self.current_instruction().clone(),
            constants: self.constants.clone(),
        }
    }

    pub fn add_constant(&mut self, obj: Object) -> usize {
        self.constants.push(Rc::new(obj));
        self.constants.len() - 1
    }

    pub fn emit(&mut self, op: Opcode, operands: &[usize]) -> usize {
        let ins = make_instructions(op, operands);
        let pos = self.add_instructions(&ins);
        self.set_last_instruction(op, pos);
        pos
    }

    fn compile_block_statement(
        &mut self,
        block_statement: &BlockStatement,
    ) -> Result<(), CompileError> {
        for stmt in &block_statement.body {
            self.compile_stmt(stmt)?;
        }
        Ok(())
    }

    pub fn add_instructions(&mut self, ins: &Instructions) -> usize {
        let pos = self.current_instruction().bytes.len();
        self.scopes[self.scope_index]
            .instructions
            .bytes
            .extend_from_slice(&ins.bytes);
        pos
    }

    fn set_last_instruction(&mut self, op: Opcode, pos: usize) {
        let previous_instruction = self.scopes[self.scope_index].last_instruction.clone();
        let last_instruction = EmittedInstruction {
            opcode: op,
            position: pos,
        };
        self.scopes[self.scope_index].last_instruction = last_instruction;
        self.scopes[self.scope_index].previous_instruction = previous_instruction;
    }

    fn last_instruction_is(&self, op: Opcode) -> bool {
        if self.current_instruction().bytes.is_empty() {
            return false;
        }
        self.scopes[self.scope_index].last_instruction.opcode == op
    }

    fn remove_last_pop(&mut self) {
        let last = self.scopes[self.scope_index].last_instruction.clone();
        let previous = self.scopes[self.scope_index].previous_instruction.clone();

        self.scopes[self.scope_index]
            .instructions
            .bytes
            .truncate(last.position);
        self.scopes[self.scope_index].last_instruction = previous;
    }

    fn replace_instruction(&mut self, pos: usize, new_instruction: &Instructions) {
        let ins = &mut self.scopes[self.scope_index].instructions.bytes;
        ins.splice(
            pos..pos + new_instruction.bytes.len(),
            new_instruction.bytes.iter().cloned(),
        );
    }

    fn replace_last_pop_with_return(&mut self) {
        let last_pos = self.scopes[self.scope_index].last_instruction.position;
        let ins = make_instructions(OpReturnValue, &[]);
        self.replace_instruction(last_pos, &ins);
        self.scopes[self.scope_index].last_instruction.opcode = OpReturnValue;
    }

    fn change_operand(&mut self, pos: usize, operand: usize) -> Result<(), CompileError> {
        let op = cast_u8_to_opcode(self.current_instruction().bytes[pos])
            .map_err(CompileError::Opcode)?;
        let ins = make_instructions(op, &[operand]);
        self.replace_instruction(pos, &ins);
        Ok(())
    }

    fn current_instruction(&self) -> &Instructions {
        &self.scopes[self.scope_index].instructions
    }

    fn enter_scope(&mut self) {
        self.scopes.push(CompilationScope::default());
        self.scope_index += 1;
        self.symbol_table = SymbolTable::new_enclosed(Rc::new(self.symbol_table.clone()));
    }

    fn leave_scope(&mut self) -> Result<Instructions, CompileError> {
        if self.scope_index == 0 {
            return Err(CompileError::ScopeUnderflow);
        }

        let instructions = self.current_instruction().clone();
        self.scopes.pop();
        self.scope_index -= 1;
        let Some(outer) = self.symbol_table.outer() else {
            return Err(CompileError::ScopeUnderflow);
        };
        self.symbol_table = outer.as_ref().clone();
        Ok(instructions)
    }

    fn is_tail_recursive_call(&self, body: &BlockStatement, name: &str) -> bool {
        if name.is_empty() {
            return false;
        }
        if let Some(Statement::Expr(Expression::FunctionCall(fc))) = body.body.last()
            && let Expression::IDENTIFIER(id) = &*fc.callee
        {
            return id.name == name;
        }
        false
    }

    fn emit_bool(&mut self, value: bool) {
        self.emit(if value { OpTrue } else { OpFalse }, &[]);
    }

    fn try_constant_fold_prefix(&mut self, prefix: &parser::ast::UnaryExpression) -> bool {
        if prefix.op.kind == TokenKind::MINUS
            && let Expression::LITERAL(Literal::Integer(Integer { raw, .. })) = &*prefix.operand
        {
            let idx = self.add_constant(Object::Integer(-*raw));
            self.emit(OpConst, &[idx]);
            return true;
        }
        if prefix.op.kind == TokenKind::BANG
            && let Expression::LITERAL(Literal::Boolean(b)) = &*prefix.operand
        {
            self.emit_bool(!b.raw);
            return true;
        }
        false
    }

    fn try_constant_fold_infix(&mut self, infix: &parser::ast::BinaryExpression) -> bool {
        let (
            Expression::LITERAL(Literal::Integer(Integer { raw: left, .. })),
            Expression::LITERAL(Literal::Integer(Integer { raw: right, .. })),
        ) = (&*infix.left, &*infix.right)
        else {
            return false;
        };

        let int_result = match infix.op.kind {
            TokenKind::PLUS => Some(left + right),
            TokenKind::MINUS => Some(left - right),
            TokenKind::ASTERISK => Some(left * right),
            TokenKind::SLASH if *right != 0 => Some(left / right),
            TokenKind::PERCENT if *right != 0 => Some(left % right),
            _ => None,
        };
        if let Some(value) = int_result {
            let idx = self.add_constant(Object::Integer(value));
            self.emit(OpConst, &[idx]);
            return true;
        }

        let bool_result = match infix.op.kind {
            TokenKind::GT => Some(left > right),
            TokenKind::LT => Some(left < right),
            TokenKind::GTE => Some(left >= right),
            TokenKind::LTE => Some(left <= right),
            TokenKind::EQ => Some(left == right),
            TokenKind::NotEq => Some(left != right),
            _ => None,
        };
        if let Some(value) = bool_result {
            self.emit_bool(value);
            return true;
        }

        false
    }
}

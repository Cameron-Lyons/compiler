use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use object::builtins::*;
use object::environment::*;
use object::{EvalError, HashKey, Object};
use parser::ast::*;
use parser::lexer::token::{Token, TokenKind};

#[cfg(test)]
mod interpreter_test;

pub fn eval(node: Node, env: &Env) -> Result<Rc<Object>, EvalError> {
    match node {
        Node::Program(p) => eval_block_statements(&p.body, env),
        Node::Statement(statements) => eval_statement(&statements, env),
        Node::Expression(expression) => eval_expression(&expression, env),
    }
}

fn eval_block_statements(statements: &[Statement], env: &Env) -> Result<Rc<Object>, EvalError> {
    let mut result = Rc::new(Object::Null);
    for statement in statements {
        let val = eval_statement(statement, env)?;
        if matches!(*val, Object::ReturnValue(_)) {
            return Ok(val);
        }
        result = val;
    }

    Ok(result)
}

fn eval_statement(statement: &Statement, env: &Env) -> Result<Rc<Object>, EvalError> {
    match statement {
        Statement::Expr(expr) => eval_expression(expr, env),
        Statement::Return(ReturnStatement { argument, .. }) => {
            let val = eval_expression(argument, env)?;
            Ok(Rc::new(Object::ReturnValue(val)))
        }
        Statement::Let(Let {
            identifier: id,
            expr,
            ..
        }) => {
            let val = eval_expression(expr, env)?;
            if let TokenKind::IDENTIFIER { name } = &id.kind {
                env.borrow_mut().set(name.clone(), val);
            }
            Ok(Rc::new(Object::Null))
        }
    }
}

fn is_truthy(obj: &Object) -> bool {
    !matches!(obj, Object::Null | Object::Boolean(false))
}

fn eval_expression(expression: &Expression, env: &Env) -> Result<Rc<Object>, EvalError> {
    match expression {
        Expression::LITERAL(literal) => eval_literal(literal, env),
        Expression::PREFIX(UnaryExpression {
            op, operand: expr, ..
        }) => {
            let right = eval_expression(expr, env)?;
            eval_prefix(op, &right)
        }
        Expression::INFIX(BinaryExpression {
            op, left, right, ..
        }) => {
            let left = eval_expression(left, env)?;
            let right = eval_expression(right, env)?;
            eval_infix(op, &left, &right)
        }
        Expression::IF(IF {
            condition,
            consequent,
            alternate,
            ..
        }) => {
            let condition = eval_expression(condition, env)?;
            if is_truthy(&condition) {
                eval_block_statements(&consequent.body, env)
            } else {
                match alternate {
                    Some(alt) => eval_block_statements(&alt.body, env),
                    None => Ok(Rc::new(Object::Null)),
                }
            }
        }
        Expression::While(While {
            condition, body, ..
        }) => {
            let mut result: Rc<Object> = Rc::new(Object::Null);
            loop {
                let cond = eval_expression(condition, env)?;
                if !is_truthy(&cond) {
                    break;
                }
                result = eval_block_statements(&body.body, env)?;
                if let Object::ReturnValue(_) = &*result {
                    return Ok(result);
                }
            }
            Ok(result)
        }
        Expression::IDENTIFIER(IDENTIFIER { name: id, .. }) => eval_identifier(id, env),
        Expression::FUNCTION(FunctionDeclaration { params, body, .. }) => Ok(Rc::new(
            Object::Function(params.clone(), body.clone(), Rc::clone(env)),
        )),
        Expression::FunctionCall(FunctionCall {
            callee, arguments, ..
        }) => {
            let func = eval_expression(callee, env)?;
            let args = eval_expressions(arguments, env)?;
            apply_function(&func, &args)
        }
        Expression::Index(Index {
            object: left,
            index,
            ..
        }) => {
            let literal = eval_expression(left, env)?;
            let index = eval_expression(index, env)?;
            eval_index_expression(&literal, &index)
        }
    }
}

fn eval_index_expression(left: &Rc<Object>, index: &Rc<Object>) -> Result<Rc<Object>, EvalError> {
    match (&**left, &**index) {
        (Object::Array(arr), Object::Integer(idx)) => Ok(arr
            .get(*idx as usize)
            .cloned()
            .unwrap_or_else(|| Rc::new(Object::Null))),
        (Object::Hash(map), key) => {
            let hash_key = HashKey::try_from(key).map_err(|()| EvalError::InvalidHashKey)?;
            Ok(map
                .get(&hash_key)
                .cloned()
                .unwrap_or_else(|| Rc::new(Object::Null)))
        }
        _ => Err(EvalError::UnsupportedIndexOperator(left.to_string())),
    }
}

fn apply_function(function: &Rc<Object>, args: &[Rc<Object>]) -> Result<Rc<Object>, EvalError> {
    match &**function {
        Object::Function(params, body, env) => {
            if params.len() != args.len() {
                return Err(EvalError::WrongArity {
                    expected: params.len(),
                    got: args.len(),
                });
            }

            let mut env = Environment::new_enclosed_environment(env);
            for (param, arg) in params.iter().zip(args) {
                env.set(param.name.clone(), Rc::clone(arg));
            }

            let evaluated = eval_block_statements(&body.body, &Rc::new(RefCell::new(env)))?;
            Ok(match &*evaluated {
                Object::ReturnValue(val) => Rc::clone(val),
                _ => evaluated,
            })
        }
        Object::Builtin(b) => Ok(b(args.to_vec())),
        f => Err(EvalError::NotFunction(f.to_string())),
    }
}

fn eval_expressions(exprs: &[Expression], env: &Env) -> Result<Vec<Rc<Object>>, EvalError> {
    exprs
        .iter()
        .map(|expr| eval_expression(expr, env))
        .collect()
}

fn eval_identifier(identifier: &str, env: &Env) -> Result<Rc<Object>, EvalError> {
    if let Some(obj) = env.borrow().get(identifier) {
        return Ok(obj);
    }
    BUILT_INS
        .iter()
        .find(|&&b| b.0 == identifier)
        .map(|obj| Rc::new(Object::Builtin(obj.1)))
        .ok_or_else(|| EvalError::UnknownIdentifier(identifier.to_string()))
}

fn eval_prefix(op: &Token, right: &Object) -> Result<Rc<Object>, EvalError> {
    match op.kind {
        TokenKind::BANG => Ok(Rc::new(Object::Boolean(!is_truthy(right)))),
        TokenKind::MINUS => match *right {
            Object::Integer(i) => Ok(Rc::from(Object::Integer(-i))),
            _ => Err(EvalError::CannotApplyPrefixMinus(right.to_string())),
        },
        _ => Err(EvalError::UnknownPrefixOperator(op.kind.clone())),
    }
}

fn eval_infix(op: &Token, left: &Object, right: &Object) -> Result<Rc<Object>, EvalError> {
    match (left, right) {
        (Object::Integer(left), Object::Integer(right)) => eval_integer_infix(op, *left, *right),
        (Object::Boolean(left), Object::Boolean(right)) => eval_boolean_infix(op, *left, *right),
        (Object::String(left), Object::String(right)) => eval_string_infix(op, left, right),
        _ => Err(EvalError::InfixTypeMismatch {
            op: op.kind.clone(),
            left: left.to_string(),
            right: right.to_string(),
        }),
    }
}

fn eval_integer_infix(op: &Token, left: i64, right: i64) -> Result<Rc<Object>, EvalError> {
    let result = match &op.kind {
        TokenKind::PLUS => Object::Integer(left + right),
        TokenKind::MINUS => Object::Integer(left - right),
        TokenKind::ASTERISK => Object::Integer(left * right),
        TokenKind::SLASH => Object::Integer(left / right),
        TokenKind::PERCENT => Object::Integer(left % right),
        TokenKind::LT => Object::Boolean(left < right),
        TokenKind::GT => Object::Boolean(left > right),
        TokenKind::LTE => Object::Boolean(left <= right),
        TokenKind::GTE => Object::Boolean(left >= right),
        TokenKind::EQ => Object::Boolean(left == right),
        TokenKind::NotEq => Object::Boolean(left != right),
        op => return Err(EvalError::InvalidIntegerOperator(op.clone())),
    };

    Ok(Rc::from(result))
}

fn eval_boolean_infix(op: &Token, left: bool, right: bool) -> Result<Rc<Object>, EvalError> {
    let result = match &op.kind {
        TokenKind::EQ => Object::Boolean(left == right),
        TokenKind::NotEq => Object::Boolean(left != right),
        op => return Err(EvalError::InvalidBooleanOperator(op.clone())),
    };

    Ok(Rc::from(result))
}

fn eval_string_infix(op: &Token, left: &str, right: &str) -> Result<Rc<Object>, EvalError> {
    let result = match &op.kind {
        TokenKind::EQ => Object::Boolean(left == right),
        TokenKind::NotEq => Object::Boolean(left != right),
        TokenKind::PLUS => Object::String(format!("{}{}", left, right)),
        op => return Err(EvalError::InvalidStringOperator(op.clone())),
    };

    Ok(Rc::from(result))
}

fn eval_literal(literal: &Literal, env: &Env) -> Result<Rc<Object>, EvalError> {
    match literal {
        Literal::Integer(Integer { raw: i, .. }) => Ok(Rc::from(Object::Integer(*i))),
        Literal::Boolean(Boolean { raw: b, .. }) => Ok(Rc::from(Object::Boolean(*b))),
        Literal::String(StringType { raw: s, .. }) => Ok(Rc::from(Object::String(s.clone()))),
        Literal::Array(Array { elements, .. }) => {
            let list = eval_expressions(elements, env)?;
            Ok(Rc::from(Object::Array(list)))
        }
        Literal::Hash(Hash { elements: map, .. }) => {
            let mut hash_map = HashMap::new();

            for (k, v) in map {
                let key = eval_expression(k, env)?;
                let hash_key = HashKey::try_from(key.as_ref())
                    .map_err(|()| EvalError::KeyNotHashable(key.to_string()))?;
                let value = eval_expression(v, env)?;
                hash_map.insert(hash_key, value);
            }

            Ok(Rc::new(Object::Hash(hash_map)))
        }
    }
}

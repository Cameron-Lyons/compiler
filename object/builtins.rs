use crate::{BuiltinFunc, Object};
use std::rc::Rc;
use std::sync::LazyLock;

pub static BUILT_INS: LazyLock<Vec<(&'static str, BuiltinFunc)>> = LazyLock::new(|| {
    vec![
        ("len", len),
        ("puts", puts),
        ("first", first),
        ("last", last),
        ("rest", rest),
        ("push", push),
        ("print", puts),
    ]
});

fn wrong_arity(name: &str, expected: usize, got: usize) -> Rc<Object> {
    Rc::new(Object::Error(format!(
        "builtin {} expected {} argument{}, got {}",
        name,
        expected,
        if expected == 1 { "" } else { "s" },
        got
    )))
}

fn unsupported_type(name: &str, obj: &Object) -> Rc<Object> {
    Rc::new(Object::Error(format!(
        "builtin {} not supported for type {}",
        name, obj
    )))
}

pub fn len(args: Vec<Rc<Object>>) -> Rc<Object> {
    if args.len() != 1 {
        return wrong_arity("len", 1, args.len());
    }
    match &*args[0] {
        Object::String(s) => Rc::new(Object::Integer(s.len() as i64)),
        Object::Array(a) => Rc::new(Object::Integer(a.len() as i64)),
        o => unsupported_type("len", o),
    }
}

pub fn puts(args: Vec<Rc<Object>>) -> Rc<Object> {
    args.iter().for_each(|obj| println!("{}", obj));
    Rc::from(Object::Null)
}

pub fn first(args: Vec<Rc<Object>>) -> Rc<Object> {
    if args.len() != 1 {
        return wrong_arity("first", 1, args.len());
    }
    match &*args[0] {
        Object::Array(s) => s.first().cloned().unwrap_or_else(|| Rc::new(Object::Null)),
        o => unsupported_type("first", o),
    }
}

pub fn last(args: Vec<Rc<Object>>) -> Rc<Object> {
    if args.len() != 1 {
        return wrong_arity("last", 1, args.len());
    }
    match &*args[0] {
        Object::Array(s) => s.last().cloned().unwrap_or_else(|| Rc::new(Object::Null)),
        o => unsupported_type("last", o),
    }
}

pub fn rest(args: Vec<Rc<Object>>) -> Rc<Object> {
    if args.len() != 1 {
        return wrong_arity("rest", 1, args.len());
    }
    match &*args[0] {
        Object::Array(s) => match s.split_first() {
            Some((_, tail)) => Rc::new(Object::Array(tail.to_vec())),
            None => Rc::new(Object::Null),
        },
        o => unsupported_type("rest", o),
    }
}

pub fn push(args: Vec<Rc<Object>>) -> Rc<Object> {
    if args.len() != 2 {
        return wrong_arity("push", 2, args.len());
    }
    match &*args[0] {
        Object::Array(s) => {
            let mut new_array = s.clone();
            new_array.push(Rc::clone(&args[1]));
            Rc::new(Object::Array(new_array))
        }
        o => unsupported_type("push", o),
    }
}

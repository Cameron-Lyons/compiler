use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SymbolScope {
    Local,
    Global,
    Builtin,
    Free,
    Function,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Symbol {
    pub name: String,
    pub scope: SymbolScope,
    pub index: usize,
}

#[derive(Debug, Clone)]
pub struct SymbolTable {
    outer: Option<Rc<SymbolTable>>,
    symbols: RefCell<HashMap<String, Rc<Symbol>>>,
    free_symbols: RefCell<Vec<Rc<Symbol>>>,
    num_definitions: Cell<usize>,
}

impl Default for SymbolTable {
    fn default() -> Self {
        Self::new()
    }
}

impl SymbolTable {
    pub fn new() -> Self {
        Self {
            symbols: RefCell::new(HashMap::new()),
            free_symbols: RefCell::new(Vec::new()),
            num_definitions: Cell::new(0),
            outer: None,
        }
    }

    pub fn new_enclosed(outer: Rc<Self>) -> Self {
        Self {
            outer: Some(outer),
            ..Self::new()
        }
    }

    pub fn define(&self, name: &str) -> Rc<Symbol> {
        if let Some(existing) = self.symbols.borrow().get(name)
            && (existing.scope == SymbolScope::Global || existing.scope == SymbolScope::Local)
        {
            return Rc::clone(existing);
        }

        let scope = if self.outer.is_some() {
            SymbolScope::Local
        } else {
            SymbolScope::Global
        };

        let index = self.num_definitions.get();
        self.num_definitions.set(index + 1);
        self.insert_symbol(name, scope, index)
    }

    pub fn resolve(&self, name: &str) -> Option<Rc<Symbol>> {
        if let Some(symbol) = self.symbols.borrow().get(name) {
            return Some(Rc::clone(symbol));
        }

        let symbol = self.outer.as_ref()?.resolve(name)?;
        match symbol.scope {
            SymbolScope::Local | SymbolScope::Free => Some(self.define_free(symbol)),
            _ => Some(symbol),
        }
    }

    pub fn define_builtin(&self, index: usize, name: &str) -> Rc<Symbol> {
        self.insert_symbol(name, SymbolScope::Builtin, index)
    }

    pub fn define_function_name(&self, name: &str) -> Rc<Symbol> {
        self.insert_symbol(name, SymbolScope::Function, 0)
    }

    fn define_free(&self, original: Rc<Symbol>) -> Rc<Symbol> {
        let mut free_symbols = self.free_symbols.borrow_mut();
        let index = free_symbols.len();
        free_symbols.push(Rc::clone(&original));
        drop(free_symbols);
        self.insert_symbol(&original.name, SymbolScope::Free, index)
    }

    fn insert_symbol(&self, name: &str, scope: SymbolScope, index: usize) -> Rc<Symbol> {
        let symbol = Rc::new(Symbol {
            name: name.to_string(),
            index,
            scope,
        });
        self.symbols
            .borrow_mut()
            .insert(name.to_string(), Rc::clone(&symbol));
        symbol
    }

    pub fn num_definitions(&self) -> usize {
        self.num_definitions.get()
    }

    pub fn free_symbols(&self) -> Vec<Rc<Symbol>> {
        self.free_symbols.borrow().clone()
    }

    pub fn outer(&self) -> Option<&Rc<Self>> {
        self.outer.as_ref()
    }
}

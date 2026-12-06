# Monkey compiler in Rust

This project is a compiler and virtual machine for the Monkey programming language, written in Rust. It follows Thorsten Ball's book "Writing a Compiler in Go". The workspace also includes a tree-walking interpreter.

## What is Monkey?

Monkey is a small programming language that Thorsten Ball designed for his books on writing interpreters and compilers. This project runs Monkey code in four stages:

- The lexer turns source text into tokens such as identifiers, literals, and operators.
- The parser builds an abstract syntax tree (AST) from the tokens. It is a recursive descent parser that uses Pratt parsing for expressions.
- The compiler turns the AST into bytecode for a stack-based virtual machine (VM).
- The VM runs the bytecode. It supports functions, closures, and built-in functions.

The runtime holds objects in Rust's reference-counted `Rc` pointers, so there is no separate garbage collector.

## Features

### Language features

- The data types are integers, booleans, strings, arrays, and hash maps.
- `if`/`else` is an expression. A `while` loop repeats its body while the condition is true.
- Functions are first-class values with closures and lexical scoping.
- The built-in functions are `len()`, `first()`, `last()`, `rest()`, `push()`, `puts()`, and `print()`. `print()` is an alias for `puts()`.
- The arithmetic operators are `+`, `-`, `*`, `/`, and `%`. The comparison operators are `==`, `!=`, `<`, `>`, `<=`, and `>=`. The logical operator is `!`.

### Compiler features

- The symbol table resolves global, local, built-in, and free variables. Closures use free variables to capture values from enclosing functions.
- The compiler evaluates constant expressions on literals, such as `3 * 2`, `1 < 2`, and `!true`, at compile time.
- When the last statement of a named function is a call to itself, the compiler emits `OpTailCall` and the VM reuses the current frame.
- The parser records an error for each statement it cannot parse and then continues, so it can report several errors at once. The compiler and the VM return `CompileError` and `VMError` values for problems such as undefined variables, wrong argument counts, and stack overflow.

## Quick start

### Prerequisites
- Rust 1.100.1 and Cargo (pinned in `rust-toolchain.toml`; rustup installs it automatically). The code needs at least Rust 1.88 for edition 2024 and let chains.
- macOS, Linux, or Windows

### Installation

1. Clone the repository:
   ```bash
   git clone <repository-url>
   cd compiler
   ```

2. Build the project:
   ```bash
   cargo build
   ```

3. Run the interactive REPL:
   ```bash
   cargo run --bin monkey-compiler
   ```

### Usage examples

#### Basic arithmetic
```monkey
let x = 5 + 3 * 2;
puts(x);  // Output: 11
```

#### Functions and closures
```monkey
let add = fn(x, y) { x + y };
let result = add(10, 5);
puts(result);  // Output: 15

let make_adder = fn(x) {
    fn(y) { x + y }
};
let add_two = make_adder(2);
puts(add_two(5));  // Output: 7
```

#### Arrays and hash maps
```monkey
let arr = [1, 2, 3, 4];
puts(len(arr));  // Output: 4
puts(first(arr));  // Output: 1

let person = {"name": "Alice", "age": 30};
puts(person["name"]);  // Output: Alice
```

#### Control flow
```monkey
let x = 10;
if (x > 5) {
    puts("x is greater than 5");
} else {
    puts("x is less than or equal to 5");
}
```

## Project structure

```
compiler/
├── lexer/         # Lexer and token types
├── parser/        # Parser and AST types
├── object/        # Runtime objects and built-in functions
├── interpreter/   # Tree-walking interpreter
└── compiler/      # Bytecode compiler, opcodes, VM, and REPL
```

## Testing

Run the test suite:

```bash
cargo test
```

The tests cover the lexer, the parser, the tree-walking interpreter, the bytecode compiler, the VM, and the built-in functions. The lexer and AST tests compare their output with the `insta` snapshots in `lexer/snapshots/` and `parser/snapshots/`.

## Development

### Building from source

```bash
# Build all crates
cargo build

# Build with optimizations
cargo build --release

# Run tests
cargo test

# Check for warnings
cargo check
```

### Adding new features

- To add a language feature, extend the lexer, the parser, and the compiler.
- To add a built-in function, write it in `object/builtins.rs` and add a name and function pair to the `BUILT_INS` list in that file.
- Optimizations go in the bytecode compiler in `compiler/compiler.rs` or the VM in `compiler/vm.rs`.

### Code style

Format code with `cargo fmt` and lint it with `cargo clippy`. CI fails on any formatting difference and on any compiler or Clippy warning. Follow the Rust naming conventions, and document public APIs with doc comments.

## Learning resources

- [Writing a Compiler in Go](https://compilerbook.com/) by Thorsten Ball is the book this project follows.
- [The Rust Programming Language](https://doc.rust-lang.org/book/) is the official Rust book.
- [Crafting Interpreters](https://craftinginterpreters.com/) by Robert Nystrom covers a tree-walking interpreter and a bytecode VM.

## Contributing

Pull requests are welcome. For a major change, open an issue first to discuss what you would like to change.

### Development setup

1. Fork the repository.
2. Create a feature branch with `git checkout -b feature/amazing-feature`.
3. Commit your changes with `git commit -m 'Add amazing feature'`.
4. Push the branch with `git push origin feature/amazing-feature`.
5. Open a pull request.

## License

This project is licensed under the MIT License. See the [LICENSE](LICENSE) file for details.

## Acknowledgments

Thanks to Thorsten Ball for "Writing a Compiler in Go" and its Go implementation of Monkey.

### claude辅助学习编译器原理
## 项目介绍

本项目是一个基于 Rust 语言的编译器，用于学习和实现编译器原理。

## 项目结构
```text
├── Cargo.toml
├── readme.md
├── src
│   ├── codegen
│   │   ├── mod.rs
│   │   ├── regalloc.rs
│   │   └── taget.rs
│   ├── error.rs
│   ├── ir
│   │   ├── inst.rs
│   │   ├── mod.rs
│   │   └── opt.rs
│   ├── lexer
│   │   ├── mod.rs
│   │   └── token.rs
│   ├── lib.rs
│   ├── main.rs
│   ├── parser
│   │   ├── ast.rs
│   │   └── mod.rs
│   ├── sema
│   │   ├── mod.rs
│   │   ├── symtab.rs
│   │   └── types.rs
│   └── span.rs
└── test
    ├── cases
    └── e2e.rs

8 directories, 20 files
```

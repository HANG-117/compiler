## 项目结构
.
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

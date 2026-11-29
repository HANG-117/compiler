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

## 模块与文件职责

### 根目录与通用基础设施
- `Cargo.toml`：Rust 项目配置，管理包元信息与依赖。
- `readme.md`：项目说明与目录结构文档。
- `src/main.rs`：编译器 CLI 入口，负责解析命令行参数、读取源码并驱动编译流程。
- `src/lib.rs`：编译器库根文件，统一声明和导出各阶段子模块。
- `src/span.rs`：源码位置信息（`Span` 字节区间与 `LineIndex` 行列号换算），用于诊断定位。
- `src/error.rs`：统一错误类型与诊断信息定义（如 `LexError` 等各阶段错误结构与报告）。

### 词法分析（`src/lexer/`）
- `src/lexer/design.md`：词法分析器设计文档（正规定义、种别码表、DFA 状态转换与错误恢复规范）。
- `src/lexer/mod.rs`：`lexer` 模块入口与核心扫描器 `Lexer`，负责字节游标扫描、注释/空白剥离、错误收集与 `tokenize` 输出。
- `src/lexer/token.rs`：定义 `Token`、`TokenKind` 枚举（关键字、标识符、字面量、运算符、界符、`Eof`）及种别码映射。

### 语法分析（`src/parser/`）
- `src/parser/mod.rs`：`parser` 模块入口与语法分析器，将 `Token` 序列解析为抽象语法树（AST）。
- `src/parser/ast.rs`：抽象语法树（AST）节点定义，描述表达式、语句、声明与函数等语法结构。

### 语义分析（`src/sema/`）
- `src/sema/mod.rs`：`sema` 模块入口与语义检查主流程（名称解析、类型检查、控制流合法性校验等）。
- `src/sema/symtab.rs`：符号表，管理嵌套作用域以及变量、函数、类型等符号的注册与查找。
- `src/sema/types.rs`：类型系统定义及类型推导、兼容性检查与隐式转换规则。

### 中间表示与优化（`src/ir/`）
- `src/ir/mod.rs`：`ir` 模块入口，负责将 AST 降级（Lowering）为中间表示（IR）。
- `src/ir/inst.rs`：IR 指令集、基本块、函数与控制流图等核心数据结构定义。
- `src/ir/opt.rs`：IR 优化 Pass（如常量折叠、死代码消除等）。

### 代码生成（`src/codegen/`）
- `src/codegen/mod.rs`：`codegen` 模块入口，驱动指令选择与目标汇编生成。
- `src/codegen/regalloc.rs`：寄存器分配，负责将虚拟寄存器映射到物理寄存器或栈帧。
- `src/codegen/taget.rs`：目标平台后端定义（指令集架构、寄存器集合、ABI 调用约定与汇编发射）。

### 测试（`test/`）
- `test/cases/`：用于验证词法、语法、语义和端到端编译的 C 测试用例。
- `test/e2e.rs`：端到端集成测试入口，批量运行测试用例并校验输出。

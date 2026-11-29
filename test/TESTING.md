# mini-cc 测试与中间产物验证方案

> 核心思路：**每个模块 3 层测试** + **CLI 一键导出中间文件到 `output/`** + **golden file 自动比对**

---

## 总览：测试体系架构

```text
┌─────────────────────────────────────────────────────────┐
│                     测试金字塔                           │
│                                                         │
│                    ┌──────────┐                          │
│                    │  端到端   │  test/e2e.rs            │
│                    │  E2E     │  输入 .c → 检查最终结果   │
│                   ┌┴──────────┴┐                        │
│                   │  集成测试   │  tests/integration/    │
│                   │ Integration │  跨模块串联            │
│                  ┌┴────────────┴┐                       │
│                  │  单元测试     │  各 mod.rs 内 #[test]  │
│                  │  Unit Tests  │  单个函数级别          │
│                  └──────────────┘                       │
│                                                         │
│  另外：CLI --dump-xxx 命令导出中间文件到 output/           │
│       用于人眼检查 + 实验报告截图                         │
└─────────────────────────────────────────────────────────┘
```

---

## 1. 目录结构规划

```text
compiler/
├── Cargo.toml
├── src/
│   ├── main.rs              ← CLI 入口，解析参数，驱动各阶段
│   ├── lib.rs               ← 库根，声明所有模块
│   ├── span.rs
│   ├── error.rs
│   ├── lexer/
│   │   ├── mod.rs           ← 底部嵌入 #[cfg(test)] mod tests
│   │   └── token.rs
│   ├── parser/
│   │   ├── mod.rs           ← 底部嵌入 #[cfg(test)] mod tests
│   │   └── ast.rs
│   ├── sema/
│   │   ├── mod.rs           ← 底部嵌入 #[cfg(test)] mod tests
│   │   ├── symtab.rs
│   │   └── types.rs
│   ├── ir/
│   │   ├── mod.rs
│   │   ├── inst.rs
│   │   └── opt.rs
│   └── codegen/
│       ├── mod.rs
│       ├── regalloc.rs
│       └── taget.rs
│
├── tests/                   ← Cargo 集成测试目录（自动发现）
│   └── pipeline.rs          ← 跨模块串联测试
│
├── test/
│   ├── cases/               ← 输入的 C 源文件
│   │   ├── lexer_basic.c
│   │   ├── lexer_edge.c
│   │   ├── parser_expr.c
│   │   └── ...
│   ├── expected/            ← 预期输出（golden files）
│   │   ├── lexer_basic.tokens
│   │   ├── lexer_edge.tokens
│   │   ├── parser_expr.ast
│   │   └── ...
│   └── e2e.rs
│
└── output/                  ← CLI 导出的中间产物（人工检查用）
    ├── 01_tokens.txt
    ├── 02_ast.txt
    ├── 03_symtab.txt
    ├── 04_ir.txt
    └── 05_asm.s
```

---

## 2. 第一层：模块内单元测试

每个模块在自己的 `mod.rs` 底部写 `#[cfg(test)]` 测试。用 `cargo test` 一键运行所有测试，或用 `cargo test lexer` 只跑 lexer 的测试。

### 2.1 Lexer 单元测试（`src/lexer/mod.rs` 底部）

```rust
// ===== 放在 src/lexer/mod.rs 文件最底部 =====

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::token::TokenKind;

    // ---- 辅助函数 ----

    /// 只提取 TokenKind 列表（忽略 Span），方便断言
    fn kinds(src: &str) -> Vec<TokenKind> {
        let (tokens, _) = Lexer::tokenize(src);
        tokens.into_iter().map(|t| t.kind).collect()
    }

    /// 提取 (TokenKind, 词素原文) 对，用于检查 Span 切片是否正确
    fn kinds_with_text(src: &str) -> Vec<(TokenKind, String)> {
        let (tokens, _) = Lexer::tokenize(src);
        tokens.into_iter().map(|t| {
            let text = if t.kind == TokenKind::Eof {
                "EOF".to_string()
            } else {
                src[t.span.start..t.span.end].to_string()
            };
            (t.kind, text)
        }).collect()
    }

    /// 只提取错误列表
    fn errors(src: &str) -> Vec<LexError> {
        let (_, errs) = Lexer::tokenize(src);
        errs
    }

    // ---- 分组测试 ----

    // ========== 组 1: 关键字与标识符 ==========

    #[test]
    fn test_all_keywords() {
        // 确保每个关键字都能被正确识别
        let src = "int void char float double if else while for do \
                   return break continue const struct sizeof typedef";
        let ks = kinds(src);
        assert_eq!(ks[0], TokenKind::KwInt);
        assert_eq!(ks[1], TokenKind::KwVoid);
        assert_eq!(ks[2], TokenKind::KwChar);
        // ... 每个关键字都检查
        assert_eq!(*ks.last().unwrap(), TokenKind::Eof);
    }

    #[test]
    fn test_identifier_vs_keyword() {
        // "int1" 是标识符，不是关键字
        assert_eq!(kinds("int1")[0], TokenKind::Ident("int1".to_string()));
        // "int" 后面跟空格是关键字
        assert_eq!(kinds("int ")[0], TokenKind::KwInt);
        // "_if" 是标识符，不是关键字
        assert_eq!(kinds("_if")[0], TokenKind::Ident("_if".to_string()));
    }

    // ========== 组 2: 数字常量 ==========

    #[test]
    fn test_decimal_integers() {
        assert_eq!(kinds("0")[0], TokenKind::IntLit(0));
        assert_eq!(kinds("42")[0], TokenKind::IntLit(42));
        assert_eq!(kinds("123456")[0], TokenKind::IntLit(123456));
    }

    #[test]
    fn test_hex_integers() {
        assert_eq!(kinds("0xFF")[0], TokenKind::IntLit(255));
        assert_eq!(kinds("0X1a")[0], TokenKind::IntLit(26));
        assert_eq!(kinds("0x0")[0], TokenKind::IntLit(0));
    }

    #[test]
    fn test_octal_integers() {
        assert_eq!(kinds("077")[0], TokenKind::IntLit(63));
        assert_eq!(kinds("01")[0], TokenKind::IntLit(1));
    }

    #[test]
    fn test_float_literals() {
        assert_eq!(kinds("3.14")[0], TokenKind::FloatLit(3.14));
        assert_eq!(kinds("1.0e10")[0], TokenKind::FloatLit(1.0e10));
        assert_eq!(kinds("2.5E-3")[0], TokenKind::FloatLit(2.5e-3));
    }

    // ========== 组 3: 字符串与字符 ==========

    #[test]
    fn test_simple_string() {
        assert_eq!(kinds(r#""hello""#)[0], TokenKind::StrLit("hello".to_string()));
    }

    #[test]
    fn test_string_with_escapes() {
        assert_eq!(
            kinds(r#""a\nb\tc""#)[0],
            TokenKind::StrLit("a\nb\tc".to_string())
        );
    }

    #[test]
    fn test_char_literal() {
        assert_eq!(kinds("'a'")[0], TokenKind::CharLit('a'));
        assert_eq!(kinds(r"'\n'")[0], TokenKind::CharLit('\n'));
    }

    // ========== 组 4: 运算符最长匹配 ==========

    #[test]
    fn test_longest_match_plusplus() {
        // a+++b → a ++ + b
        assert_eq!(kinds("a+++b"), vec![
            TokenKind::Ident("a".into()),
            TokenKind::PlusPlus,
            TokenKind::Plus,
            TokenKind::Ident("b".into()),
            TokenKind::Eof,
        ]);
    }

    #[test]
    fn test_longest_match_shift_assign() {
        // x<<=1 → x <<= 1
        assert_eq!(kinds("x<<=1"), vec![
            TokenKind::Ident("x".into()),
            TokenKind::ShlEq,
            TokenKind::IntLit(1),
            TokenKind::Eof,
        ]);
    }

    // ========== 组 5: 注释 ==========

    #[test]
    fn test_line_comment() {
        assert_eq!(kinds("a // comment\nb"), vec![
            TokenKind::Ident("a".into()),
            TokenKind::Ident("b".into()),
            TokenKind::Eof,
        ]);
    }

    #[test]
    fn test_block_comment() {
        assert_eq!(kinds("a /* comment */ b"), vec![
            TokenKind::Ident("a".into()),
            TokenKind::Ident("b".into()),
            TokenKind::Eof,
        ]);
    }

    #[test]
    fn test_string_contains_comment_syntax() {
        // 字符串内部的 // 和 /* 不应该被当作注释
        assert_eq!(kinds(r#""a//b/*c*/""#)[0],
            TokenKind::StrLit("a//b/*c*/".to_string()));
    }

    // ========== 组 6: 错误与恢复 ==========

    #[test]
    fn test_illegal_char_recovery() {
        let (tokens, errs) = Lexer::tokenize("int @a;");
        let ks: Vec<_> = tokens.into_iter().map(|t| t.kind).collect();
        // @ 被跳过，前后的 Token 仍能正确识别
        assert_eq!(ks, vec![
            TokenKind::KwInt,
            TokenKind::Ident("a".into()),
            TokenKind::Semi,
            TokenKind::Eof,
        ]);
        assert_eq!(errs.len(), 1);
    }

    #[test]
    fn test_invalid_octal() {
        let errs = errors("089");
        assert!(errs.len() >= 1);
    }

    // ========== 组 7: 完整程序 ==========

    #[test]
    fn test_complete_program() {
        let src = "int main() { return 0; }";
        assert_eq!(kinds(src), vec![
            TokenKind::KwInt,
            TokenKind::Ident("main".into()),
            TokenKind::LParen,
            TokenKind::RParen,
            TokenKind::LBrace,
            TokenKind::KwReturn,
            TokenKind::IntLit(0),
            TokenKind::Semi,
            TokenKind::RBrace,
            TokenKind::Eof,
        ]);
    }

    // ========== 组 8: Span 正确性 ==========

    #[test]
    fn test_span_positions() {
        let result = kinds_with_text("int x");
        assert_eq!(result[0], (TokenKind::KwInt, "int".to_string()));
        assert_eq!(result[1], (TokenKind::Ident("x".into()), "x".to_string()));
    }
}
```

**运行方式**：

```bash
# 只跑 lexer 模块的测试
cargo test lexer

# 跑某一个具体测试
cargo test test_longest_match_plusplus

# 显示详细输出（包括 println! 信息）
cargo test lexer -- --nocapture
```

### 2.2 以后的 Parser / Sema 也类似

```rust
// ===== src/parser/mod.rs 底部（以后写到 parser 阶段时用）=====
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_return_stmt() {
        let src = "return 42;";
        let (tokens, _) = crate::lexer::Lexer::tokenize(src);
        let ast = Parser::parse(tokens);
        // 检查 AST 结构...
    }
}
```

---

## 3. 第二层：跨模块集成测试

**文件**：`tests/pipeline.rs`（Cargo 会自动发现 `tests/` 目录下的 `.rs` 文件）

```rust
// ===== tests/pipeline.rs =====
// 这个文件测试 "lexer → parser" 或 "lexer → parser → sema" 的串联是否正确

use compiler::lexer::Lexer;
// use compiler::parser::Parser;  // 以后写到 parser 时启用

/// 读取 test/cases/ 下的 .c 文件，跑完整流水线
fn read_test_case(name: &str) -> String {
    std::fs::read_to_string(format!("test/cases/{}", name))
        .unwrap_or_else(|_| panic!("找不到测试用例: test/cases/{}", name))
}

#[test]
fn test_lexer_basic() {
    let src = read_test_case("lexer_basic.c");
    let (tokens, errors) = Lexer::tokenize(&src);
    assert!(errors.is_empty(), "不应有词法错误: {:?}", errors);
    assert!(tokens.len() > 1, "应该产出多个 Token");
}

#[test]
fn test_lexer_edge_cases() {
    let src = read_test_case("lexer_edge.c");
    let (tokens, errors) = Lexer::tokenize(&src);
    // lexer_edge.c 中有故意的非法字符 '@' 和非法八进制 '089'
    assert!(errors.len() >= 2, "应至少有 2 个词法错误, 实际: {}", errors.len());
    // 但 Token 流仍应包含合法部分
    assert!(tokens.len() > 5);
}

#[test]
fn test_lexer_all_cases() {
    // 批量测试：遍历所有 .c 文件，确保 lexer 不会 panic
    let dir = std::fs::read_dir("test/cases").unwrap();
    for entry in dir {
        let path = entry.unwrap().path();
        if path.extension().map(|e| e == "c").unwrap_or(false) {
            let src = std::fs::read_to_string(&path).unwrap();
            let (tokens, _) = Lexer::tokenize(&src);
            assert!(
                !tokens.is_empty(),
                "文件 {:?} 应至少产出 Eof Token", path
            );
        }
    }
}
```

**运行方式**：

```bash
# 跑集成测试
cargo test --test pipeline
```

---

## 4. 第三层：Golden File 自动比对

**思路**：把 Lexer 的输出格式化成文本文件，和预先保存的"标准答案"逐行比较。

### 4.1 给 Lexer 加一个格式化输出方法

在 `src/lexer/mod.rs` 中加：

```rust
impl<'a> Lexer<'a> {
    /// 把 Token 队列格式化为实验二元式文本
    /// 用于导出 output/01_tokens.txt 和 golden file 比对
    pub fn dump_tokens(src: &str) -> String {
        let (tokens, errors) = Self::tokenize(src);
        let mut output = String::new();

        // 输出 Token 列表
        for token in &tokens {
            let lexeme = if token.kind == TokenKind::Eof {
                "EOF".to_string()
            } else {
                src[token.span.start..token.span.end].to_string()
            };
            output.push_str(&format!(
                "({:>2}, {:?})\n",
                token.kind.type_code(),
                lexeme
            ));
        }

        // 输出错误列表
        if !errors.is_empty() {
            output.push_str("\n--- ERRORS ---\n");
            for err in &errors {
                let snippet = &src[err.span.start..err.span.end];
                output.push_str(&format!(
                    "[{}-{}] {:?}: {:?}\n",
                    err.span.start, err.span.end,
                    err.kind, snippet
                ));
            }
        }

        output
    }
}
```

### 4.2 生成 Golden File（预期输出）

第一次跑通后，把输出保存为标准答案：

```bash
# 假设你在 main.rs 里实现了 --dump-tokens（见下面第 5 节）
cargo run -- --dump-tokens test/cases/lexer_basic.c > test/expected/lexer_basic.tokens
cargo run -- --dump-tokens test/cases/return_42.c > test/expected/return_42.tokens
```

**示例 `test/expected/return_42.tokens`**：
```text
( 1, "int")
(30, "main")
(82, "(")
(83, ")")
(84, "{")
(11, "return")
(31, "42")
(88, ";")
(85, "}")
( 0, "EOF")
```

### 4.3 Golden File 比对测试

```rust
// ===== tests/pipeline.rs 中新增 =====

/// 自动比对 golden file
/// 读取 test/cases/xxx.c 的 lexer 输出，和 test/expected/xxx.tokens 比较
fn assert_golden(case_name: &str) {
    let src = read_test_case(&format!("{}.c", case_name));
    let actual = compiler::lexer::Lexer::dump_tokens(&src);

    let expected_path = format!("test/expected/{}.tokens", case_name);
    match std::fs::read_to_string(&expected_path) {
        Ok(expected) => {
            assert_eq!(
                actual.trim(), expected.trim(),
                "\n===== Golden file 不匹配: {} =====\n\
                 --- 实际输出 ---\n{}\n\
                 --- 预期输出 ---\n{}\n",
                case_name, actual, expected
            );
        }
        Err(_) => {
            // Golden file 不存在 → 自动创建（首次运行）
            std::fs::create_dir_all("test/expected").unwrap();
            std::fs::write(&expected_path, &actual).unwrap();
            println!("✅ 已自动创建 golden file: {}", expected_path);
        }
    }
}

#[test]
fn golden_return_42() { assert_golden("return_42"); }

#[test]
fn golden_lexer_basic() { assert_golden("lexer_basic"); }

#[test]
fn golden_lexer_edge() { assert_golden("lexer_edge"); }
```

**工作流程**：

```text
第一次运行:
  cargo test golden → golden file 不存在 → 自动创建 test/expected/xxx.tokens
  你人工检查生成的文件是否正确 ✓

以后每次修改代码后:
  cargo test golden → 自动比对 → 如果输出变了就报错
  确认改动是对的 → 删掉旧 golden file → 重新运行生成新的
```

---

## 5. CLI 命令行导出中间文件

修改 `src/main.rs`，让编译器支持 `--dump-xxx` 参数，把每个阶段的结果写入 `output/` 目录：

```rust
// ===== src/main.rs =====

use std::env;
use std::fs;

fn main() {
    let args: Vec<String> = env::args().collect();

    if args.len() < 2 {
        eprintln!("用法: compiler [选项] <源文件>");
        eprintln!("选项:");
        eprintln!("  --dump-tokens    导出词法分析结果到 output/01_tokens.txt");
        eprintln!("  --dump-ast       导出语法树到 output/02_ast.txt");
        eprintln!("  --dump-symtab    导出符号表到 output/03_symtab.txt");
        eprintln!("  --dump-ir        导出中间表示到 output/04_ir.txt");
        eprintln!("  --dump-all       导出所有阶段");
        std::process::exit(1);
    }

    // 解析参数
    let mut dump_tokens = false;
    // let mut dump_ast = false;     // 以后启用
    // let mut dump_symtab = false;
    // let mut dump_ir = false;
    let mut source_file = None;

    for arg in &args[1..] {
        match arg.as_str() {
            "--dump-tokens" => dump_tokens = true,
            "--dump-all"    => { dump_tokens = true; /* dump_ast = true; ... */ }
            _ if !arg.starts_with("--") => source_file = Some(arg.clone()),
            other => {
                eprintln!("未知选项: {}", other);
                std::process::exit(1);
            }
        }
    }

    // 读取源文件
    let source_path = source_file.unwrap_or_else(|| {
        eprintln!("错误: 未指定源文件");
        std::process::exit(1);
    });
    let source = fs::read_to_string(&source_path).unwrap_or_else(|e| {
        eprintln!("错误: 无法读取文件 '{}': {}", source_path, e);
        std::process::exit(1);
    });

    // 确保 output 目录存在
    fs::create_dir_all("output").unwrap();

    // ===== Phase 1: 词法分析 =====
    let (tokens, lex_errors) = compiler::lexer::Lexer::tokenize(&source);

    if dump_tokens {
        let dump = compiler::lexer::Lexer::dump_tokens(&source);
        fs::write("output/01_tokens.txt", &dump).unwrap();
        println!("✅ 词法分析结果已导出到 output/01_tokens.txt");
        println!("   Token 数量: {}", tokens.len());
        println!("   词法错误数: {}", lex_errors.len());

        // 同时在终端打印
        print!("{}", dump);
    }

    // 报告词法错误
    if !lex_errors.is_empty() {
        eprintln!("\n⚠️  发现 {} 个词法错误:", lex_errors.len());
        for err in &lex_errors {
            eprintln!("  [{}-{}] {:?}", err.span.start, err.span.end, err.kind);
        }
    }

    // ===== Phase 2: 语法分析（以后实现）=====
    // if dump_ast {
    //     let ast = compiler::parser::Parser::parse(tokens);
    //     fs::write("output/02_ast.txt", format!("{:#?}", ast)).unwrap();
    //     println!("✅ AST 已导出到 output/02_ast.txt");
    // }

    // ===== Phase 3~5: 以后逐步实现 =====
}
```

**使用方式**：

```bash
# 导出词法分析结果
cargo run -- --dump-tokens test/cases/main.c

# 导出所有阶段（目前只有 lexer）
cargo run -- --dump-all test/cases/main.c

# 查看生成的中间文件
cat output/01_tokens.txt
```

**输出示例**（`output/01_tokens.txt`）：

```text
( 1, "int")
(30, "main")
(82, "(")
(83, ")")
(84, "{")
(11, "return")
(31, "0")
(88, ";")
(85, "}")
( 0, "EOF")
```

---

## 6. lib.rs 模块声明

为了让上面的 `tests/pipeline.rs` 和 `main.rs` 能正常引用各模块，需要正确设置 `lib.rs`：

```rust
// ===== src/lib.rs =====

pub mod span;
pub mod error;
pub mod lexer;
// pub mod parser;  // 以后启用
// pub mod sema;
// pub mod ir;
// pub mod codegen;
```

---

## 7. 日常开发工作流

```bash
# ===== 开发循环 =====

# 1. 写代码 / 改代码
#    修改 src/lexer/mod.rs

# 2. 编译检查（最快，只检查语法错误）
cargo check

# 3. 跑单元测试（只跑 lexer 模块）
cargo test lexer

# 4. 跑某个具体测试
cargo test test_longest_match

# 5. 跑所有测试（单元 + 集成 + golden）
cargo test

# 6. 导出中间文件，人眼检查
cargo run -- --dump-tokens test/cases/main.c
cat output/01_tokens.txt

# 7. 对比多个测试用例
for f in test/cases/*.c; do
    echo "===== $f ====="
    cargo run -- --dump-tokens "$f" 2>/dev/null | head -20
    echo
done

# ===== 更新 Golden File =====

# 确认输出正确后，重新生成 golden file
rm test/expected/lexer_basic.tokens
cargo test golden_lexer_basic
# → 自动创建新的 golden file
```

---

## 8. 以后每个阶段的测试扩展清单

| 阶段 | 单元测试重点 | 中间产物文件 | Golden file 后缀 |
|:---|:---|:---|:---|
| **Lexer** | 关键字、数字、字符串、运算符最长匹配、错误恢复 | `output/01_tokens.txt` | `.tokens` |
| **Parser** | 表达式优先级、语句嵌套、声明解析、错误恢复 | `output/02_ast.txt` | `.ast` |
| **Sema** | 类型检查、未声明变量、重复定义、隐式转换 | `output/03_symtab.txt` | `.symtab` |
| **IR** | 三地址码生成、SSA 形式、基本块划分 | `output/04_ir.txt` | `.ir` |
| **Codegen** | 指令选择、寄存器分配 | `output/05_asm.s` | `.s` |

每新增一个阶段，只需要：
1. 在对应 `mod.rs` 底部加 `#[cfg(test)]` 单元测试
2. 在 `main.rs` 加一个 `--dump-xxx` 分支
3. 在 `tests/pipeline.rs` 加 golden file 比对测试

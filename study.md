# mini-cc 编译器学习路线图 📚

> **目标语言**：C 语言子集 → **实现语言**：Rust  
> **学习方式**：从文法理论开始，逐步实现，每阶段有明确的输入/输出/测试/产物文件

### 术语中英文对照速查

| 英文 | 中文 | 一句话解释 |
|:---|:---|:---|
| **Grammar** | **文法** | 用规则描述语言结构的数学工具 |
| **Formal Language** | **形式语言** | 由文法产生的所有合法字符串的集合 |
| **Regular Grammar** | **正则文法** | 能被有限自动机识别的文法（描述词法） |
| **Context-Free Grammar (CFG)** | **上下文无关文法** | 能被下推自动机识别的文法（描述语法） |
| **Lexer / Scanner** | **词法分析器** | 把字符流拆成 Token（单词）序列 |
| **Parser** | **语法分析器** | 把 Token 序列组织成语法树（AST） |
| **Semantic Analysis** | **语义分析** | 检查类型、作用域等语法之外的约束 |
| **IR (Intermediate Representation)** | **中间表示** | 介于源码和汇编之间的平台无关指令 |
| **Codegen** | **代码生成** | 把 IR 翻译为目标平台的汇编/机器码 |
| **Token** | **词法单元 / 属性字** | 源码中一个有意义的最小单位（如关键字、标识符、运算符） |
| **AST (Abstract Syntax Tree)** | **抽象语法树** | 源码的层次结构表示（树形） |
| **DFA / NFA** | **确定/非确定 有限自动机** | 识别正则语言的状态机 |
| **BNF / EBNF** | **巴科斯范式 / 扩展巴科斯范式** | 书写文法规则的标准记法 |

---

## 总览：编译器流水线

```text
源代码 (.c)
  │
  ▼
┌──────────────────┐    output/
│  Phase 0         │──→  00_grammar.txt      (文法产生式 + FIRST/FOLLOW 集)
│  文法理论         │
│  Formal Grammar  │
└──────┬───────────┘
       │ 理论基础
       ▼
┌──────────────┐    output/
│  Phase 1     │──→  01_tokens.txt       (种别码二元式)
│  词法分析     │
│  Lexer       │
│  (词法分析器) │
└──────┬───────┘
       │ VecDeque<Token>
       ▼
┌──────────────┐    output/
│  Phase 2     │──→  02_ast.txt          (AST 文本转储)
│  语法分析     │──→  02_ast.dot          (AST 可视化图)
│  Parser      │
└──────┬───────┘
       │ AST
       ▼
┌──────────────┐    output/
│  Phase 3     │──→  03_symtab.txt       (符号表快照)
│  语义分析     │──→  03_typed_ast.txt    (类型标注后的 AST)
│  Sema        │
└──────┬───────┘
       │ Typed AST
       ▼
┌──────────────┐    output/
│  Phase 4     │──→  04_ir.txt           (三地址码 / SSA)
│  中间表示     │──→  04_ir_opt.txt       (优化后 IR)
│  IR          │
└──────┬───────┘
       │ IR
       ▼
┌──────────────┐    output/
│  Phase 5     │──→  05_asm.s            (汇编代码)
│  代码生成     │──→  05_regalloc.txt     (寄存器分配结果)
│  Codegen     │
└──────┬───────┘
       │ 汇编
       ▼
┌──────────────┐
│  Phase 6     │──→  a.out               (可执行文件)
│  链接执行     │
│  Linker      │
└──────────────┘
```

### 产物目录结构

```text
compiler/
├── output/                     ← 每阶段的中间产物（git 追踪，方便回顾）
│   ├── 00_grammar.txt
│   ├── 00_first_follow.txt
│   ├── 01_tokens.txt
│   ├── 02_ast.txt
│   ├── 02_ast.dot
│   ├── 03_symtab.txt
│   ├── 03_typed_ast.txt
│   ├── 04_ir.txt
│   ├── 04_ir_opt.txt
│   ├── 05_asm.s
│   └── 05_regalloc.txt
├── test/
│   ├── cases/                  ← 测试用 C 源文件
│   │   ├── main.c
│   │   ├── lexer_basic.c
│   │   ├── lexer_edge.c
│   │   ├── parser_expr.c
│   │   ├── parser_stmt.c
│   │   ├── sema_types.c
│   │   └── ...
│   └── e2e.rs
└── src/
    └── ...（已有框架）
```

---

## Phase 0：形式语言与文法理论

> **目标**：理解文法的分类、表示方法，掌握从文法推导到自动机的核心理论  
> **前置知识**：无（这是一切的起点）  
> **产物文件**：`output/00_grammar.txt`、`output/00_first_follow.txt`

### 0.1 什么是文法（Grammar）？

**文法**是一组**规则（产生式）**，用来精确描述一门语言中哪些字符串是合法的。

类比：中文语法说「主语 + 谓语 + 宾语」是合法的句子结构，`"我 吃 饭"` 合法，`"饭 吃 我"` 不合法。编译器中的文法做的是同样的事——定义哪些代码是合法的。

#### 文法的四元组定义

一个文法 **G = (V_N, V_T, P, S)** 由四部分组成：

| 符号 | 名称 | 含义 | 例子 |
|:---|:---|:---|:---|
| **V_N** | 非终结符集 | 可以继续展开的符号（语法变量） | `Expr`, `Stmt`, `Program` |
| **V_T** | 终结符集 | 不可再展开的符号（最终出现在代码中的） | `int`, `+`, `42`, `;` |
| **P** | 产生式集 | 把非终结符展开为一串符号的规则 | `Expr → Expr + Term` |
| **S** | 开始符号 | 推导的起点（属于 V_N） | `Program` |

#### 一个完整的小例子

描述简单算术表达式 `1+2*3` 的文法：

```text
G = ({Expr, Term, Factor}, {+, *, (, ), number}, P, Expr)

产生式 P：
  Expr   → Expr + Term        // 加法
         | Term                 // 单独一个 Term 也是 Expr
  Term   → Term * Factor       // 乘法
         | Factor               // 单独一个 Factor 也是 Term
  Factor → ( Expr )            // 括号表达式
         | number               // 数字字面量
```

用这个文法推导 `1 + 2 * 3`：

```text
Expr
 → Expr + Term                   (用 Expr → Expr + Term)
 → Term + Term                   (用 Expr → Term)
 → Factor + Term                 (用 Term → Factor)
 → 1 + Term                      (用 Factor → number)
 → 1 + Term * Factor             (用 Term → Term * Factor)
 → 1 + Factor * Factor           (用 Term → Factor)
 → 1 + 2 * Factor                (用 Factor → number)
 → 1 + 2 * 3                     (用 Factor → number)  ✓
```

注意：文法的**结构本身**就编码了**优先级**——`*` 在 `Term` 层处理，`+` 在 `Expr` 层处理，所以 `*` 自然比 `+` 优先级高。

### 0.2 Chomsky 文法层次（文法分类）

Noam Chomsky 把文法分为四个层次，从强到弱：

```text
┌─────────────────────────────────────────┐
│  0 型：无限制文法 (Unrestricted)         │  ← 图灵机识别
│  ┌─────────────────────────────────────┐ │
│  │  1 型：上下文相关文法 (CSG)          │ │  ← 线性有界自动机
│  │  ┌─────────────────────────────────┐│ │
│  │  │  2 型：上下文无关文法 (CFG) ★   ││ │  ← 下推自动机 (PDA)
│  │  │  ┌─────────────────────────────┐││ │
│  │  │  │  3 型：正则文法 (RG) ★      │││ │  ← 有限自动机 (DFA/NFA)
│  │  │  └─────────────────────────────┘││ │
│  │  └─────────────────────────────────┘│ │
│  └─────────────────────────────────────┘ │
└─────────────────────────────────────────┘
```

**编译器中只用到两种**（带 ★ 标记的）：

| 文法类型 | 编译器中的角色 | 对应的自动机 | 例子 |
|:---|:---|:---|:---|
| **3 型：正则文法** | **词法分析**（识别 Token） | DFA / NFA | 标识符 `[a-z][a-z0-9]*` |
| **2 型：上下文无关文法** | **语法分析**（构建 AST） | 下推自动机 (PDA) | `if (Expr) Stmt else Stmt` |

**为什么词法用正则文法就够了？**  
因为 Token（关键字、数字、运算符）的结构很简单，不需要「递归嵌套」。而语法结构需要递归嵌套（`if` 里面套 `if`，表达式里面套括号），所以需要上下文无关文法。

### 0.3 BNF 与 EBNF（文法书写标准）

#### BNF（巴科斯范式）

BNF 是书写产生式最经典的记法：

```bnf
<expr>   ::= <expr> "+" <term> | <term>
<term>   ::= <term> "*" <factor> | <factor>
<factor> ::= "(" <expr> ")" | <number>
```

- `<expr>` = 非终结符（尖括号包裹）
- `"+"` = 终结符（引号包裹）
- `::=` = "定义为"
- `|` = "或者"

#### EBNF（扩展巴科斯范式）

EBNF 增加了三个便捷符号，减少递归：

| 符号 | 含义 | BNF 等价 |
|:---|:---|:---|
| `{ ... }` | 重复 0 次或多次 | 用递归产生式替代 |
| `[ ... ]` | 可选（0 或 1 次） | 增加一个空产生式 |
| `( ... )` | 分组 | — |

```ebnf
expr   = term { "+" term }          (* 等价于 expr → term ('+' term)* *)
term   = factor { "*" factor }
factor = "(" expr ")" | number
if_stmt = "if" "(" expr ")" stmt [ "else" stmt ]
```

> **在本项目中，我们用 EBNF 风格来书写文法规则**，这也是大多数教科书和工业编译器的做法。

### 0.4 正则表达式与有限自动机（词法分析的理论基础）

#### 正则表达式（Regular Expression）

正则表达式描述**正则语言**，对应 Chomsky 3 型文法。

| 记法 | 含义 | 例子 |
|:---|:---|:---|
| `a` | 匹配字符 `a` | `a` 匹配 `"a"` |
| `ab` | 连接 | `ab` 匹配 `"ab"` |
| `a\|b` | 或 | `a\|b` 匹配 `"a"` 或 `"b"` |
| `a*` | 重复 0 次或多次 | `a*` 匹配 `""`, `"a"`, `"aa"`, ... |
| `a+` | 重复 1 次或多次 | `a+` 匹配 `"a"`, `"aa"`, ... |
| `a?` | 可选 | `a?` 匹配 `""` 或 `"a"` |
| `[a-z]` | 字符类 | `[a-z]` 匹配任意小写字母 |

**C 语言标识符的正则表达式**：`[a-zA-Z_][a-zA-Z0-9_]*`

含义：以字母或下划线开头，后面跟零个或多个字母/数字/下划线。

#### NFA → DFA 转换

**NFA（非确定有限自动机）**：一个状态在同一输入下可以转移到多个状态。
**DFA（确定有限自动机）**：每个状态在每个输入下只有唯一的下一状态。

> 正则表达式 → NFA（Thompson 构造法）→ DFA（子集构造法）→ 最小化 DFA

词法分析器本质上就是一个 DFA，每次从起始状态出发，读入字符，沿着状态转移走，到达终态时输出一个 Token。

**示例：识别标识符的 DFA**

```text
        letter/_           letter/digit/_
  ┌───┐ ────────► ┌───┐ ──────────────┐
  │ S0 │          │ S1 │◄─────────────┘
  └───┘           └───┘ (终态：输出 Ident Token)
                    │
                    │ 其他字符
                    ▼
                  输出 Token, 回到 S0
```

### 0.5 上下文无关文法与下推自动机（语法分析的理论基础）

上下文无关文法（CFG）能描述**递归嵌套**结构，这正是编程语言语法的核心特征。

#### 推导方式

| 推导方式 | 说明 | 对应的解析方法 |
|:---|:---|:---|
| **最左推导** | 每步展开最左边的非终结符 | LL 解析（自顶向下） |
| **最右推导** | 每步展开最右边的非终结符 | LR 解析（自底向上） |

#### LL(1) 分析与 FIRST/FOLLOW 集

**LL(1)** = 从**L**eft to right 扫描，**L**eftmost 推导，向前看 **1** 个 Token。

要构造 LL(1) 分析表，需要计算两个集合：

**FIRST(α)** = 从符号串 α 能推导出的所有**开头终结符**的集合

```text
例：FIRST(Term) = FIRST(Factor) = { '(', number }
    FIRST(Expr + Term) = FIRST(Expr) = { '(', number }
```

**FOLLOW(A)** = 在所有句型中，紧跟在非终结符 A **后面**的终结符集合

```text
例：FOLLOW(Expr) = { ')', $ }     （$ 表示输入结束）
    FOLLOW(Term) = { '+', ')', $ }
```

**LL(1) 判定条件**：对于 `A → α | β`，要求：
- `FIRST(α) ∩ FIRST(β) = ∅`（两个分支的开头不冲突）
- 若 `ε ∈ FIRST(α)`，则 `FIRST(β) ∩ FOLLOW(A) = ∅`

#### 消除左递归

LL 解析无法处理**左递归**文法（会无限循环）：

```text
❌ Expr → Expr + Term        // 左递归！

✅ 消除后：
   Expr  → Term Expr'
   Expr' → + Term Expr' | ε   // 用右递归替代
```

> **本项目的 Parser 使用递归下降 + Pratt 解析**，这是实践中最常用的方式。对于表达式（有优先级的左递归），Pratt 解析比手工消除左递归更优雅。

### 0.6 递归下降解析（实践中最常用的方法）

**递归下降**是将 CFG 直接翻译为代码的方法——每个非终结符对应一个函数：

```text
文法规则：
  if_stmt → 'if' '(' expr ')' stmt [ 'else' stmt ]

对应 Rust 代码：
  fn parse_if_stmt(&mut self) -> Stmt {
      self.expect(Token::KwIf);        // 匹配 'if'
      self.expect(Token::LParen);      // 匹配 '('
      let cond = self.parse_expr();    // 递归调用 parse_expr
      self.expect(Token::RParen);      // 匹配 ')'
      let then = self.parse_stmt();    // 递归调用 parse_stmt
      let else_ = if self.eat(Token::KwElse) {
          Some(self.parse_stmt())       // 可选的 else 分支
      } else {
          None
      };
      Stmt::If(cond, then, else_)
  }
```

看到了吗？**文法规则和代码几乎是一一对应的**！这就是递归下降的魅力。

### 0.7 动手练习：为 mini-cc 写文法并计算 FIRST/FOLLOW

#### 练习 1：写出简化版表达式文法（消除左递归后）

```text
Expr   → Term Expr'
Expr'  → '+' Term Expr' | '-' Term Expr' | ε
Term   → Factor Term'
Term'  → '*' Factor Term' | '/' Factor Term' | ε
Factor → '(' Expr ')' | number | ident
```

#### 练习 2：计算 FIRST 集

请手动计算以下 FIRST 集（答案附后）：

```text
FIRST(Factor) = ?
FIRST(Term)   = ?
FIRST(Expr)   = ?
FIRST(Expr')  = ?
FIRST(Term')  = ?
```

<details>
<summary>点击查看答案</summary>

```text
FIRST(Factor) = { '(', number, ident }
FIRST(Term)   = FIRST(Factor) = { '(', number, ident }
FIRST(Expr)   = FIRST(Term) = { '(', number, ident }
FIRST(Expr')  = { '+', '-', ε }
FIRST(Term')  = { '*', '/', ε }
```

</details>

#### 练习 3：计算 FOLLOW 集

```text
FOLLOW(Expr)   = ?
FOLLOW(Expr')  = ?
FOLLOW(Term)   = ?
FOLLOW(Term')  = ?
FOLLOW(Factor) = ?
```

<details>
<summary>点击查看答案</summary>

```text
FOLLOW(Expr)   = { ')', $ }
FOLLOW(Expr')  = FOLLOW(Expr) = { ')', $ }
FOLLOW(Term)   = FIRST(Expr') \ {ε} ∪ FOLLOW(Expr) = { '+', '-', ')', $ }
FOLLOW(Term')  = FOLLOW(Term) = { '+', '-', ')', $ }
FOLLOW(Factor) = FIRST(Term') \ {ε} ∪ FOLLOW(Term) = { '*', '/', '+', '-', ')', $ }
```

</details>

### 0.8 产物导出

完成上述练习后，将结果整理为产物文件：

**`output/00_grammar.txt`** — mini-cc 完整文法定义：
```text
=== mini-cc C 子集文法 (EBNF) ===

Program      → FuncDef*
FuncDef      → TypeSpec Ident '(' ParamList? ')' Block
TypeSpec     → 'int' | 'void' | 'char' | 'float' | 'double' | TypeSpec '*'
...
(把 Phase 2 中定义的完整文法抄写到此文件)
```

**`output/00_first_follow.txt`** — FIRST/FOLLOW 集计算结果：
```text
=== FIRST 集 ===
FIRST(Program)  = { 'int', 'void', 'char', 'float', 'double', $ }
FIRST(FuncDef)  = { 'int', 'void', 'char', 'float', 'double' }
FIRST(Expr)     = { '(', number, ident, '+', '-', '!', '~', '&', '*' }
...

=== FOLLOW 集 ===
FOLLOW(Program)  = { $ }
FOLLOW(Expr)     = { ')', ';', ',', ']', ':', '?' }
...
```

### 0.9 本阶段完成标志 ✅

- [ ] 理解文法四元组 G = (V_N, V_T, P, S)
- [ ] 理解 Chomsky 文法层次：正则文法 vs 上下文无关文法
- [ ] 能用 BNF/EBNF 书写文法规则
- [ ] 理解 NFA → DFA 转换过程
- [ ] 能计算 FIRST 集和 FOLLOW 集
- [ ] 理解左递归的问题以及消除方法
- [ ] 理解递归下降的思想（文法规则 ↔ 解析函数）
- [ ] `output/00_grammar.txt` 和 `output/00_first_follow.txt` 已整理

---

## Phase 1：词法分析（Lexer / 词法分析器）

> **目标**：将 C 源代码字符流转换为 Token 序列  
> **前置知识**：正则表达式、DFA（确定有限自动机）、最长匹配原则  
> **涉及文件**：`src/span.rs`、`src/error.rs`、`src/lexer/token.rs`、`src/lexer/mod.rs`  
> **设计文档**：[design.md](file:///home/daydream/code/compiler/src/lexer/design.md)

### 1.1 理论准备

#### 什么是词法分析？

词法分析是编译器的第一个阶段。它读取源代码的**字符流**，将连续的字符组合成有意义的**词素（Lexeme）**，并为每个词素打上**种别码（Token Kind）**，输出一个**Token 序列**。

类比：就像你读一篇英文文章时，不会逐字母阅读，而是自动把字母组合成「单词」——词法分析器做的就是这件事。

#### 核心概念

| 概念 | 解释 | 例子 |
|:---|:---|:---|
| **词素 (Lexeme)** | 源码中匹配某个模式的原始字符序列 | `"int"`, `"main"`, `"42"`, `"<="` |
| **Token** | 词素 + 类别信息的结构化表示 | `Token { kind: KwInt, span: 0..3 }` |
| **种别码** | 标识 Token 属于哪一类 | 关键字=1~29, 标识符=30, ... |
| **正则表达式** | 描述词素合法形态的数学工具 | `[a-zA-Z_][a-zA-Z0-9_]*` 描述标识符 |
| **DFA** | 识别正则语言的状态机 | 见 design.md §4.1 状态转换表 |
| **最长匹配** | 遇到 `<=` 时匹配为一个 Token 而非 `<` 和 `=` | `<<=` 是一个 Token, 不是 `<<` + `=` |

#### 推荐阅读

- 《编译原理》(龙书) 第 3 章：词法分析
- [Crafting Interpreters - Scanning](https://craftinginterpreters.com/scanning.html)

### 1.2 实现步骤

按以下顺序逐步实现，每完成一步都运行测试确认：

#### Step 1-1：Span 与 LineIndex（`src/span.rs`）

```rust
// 实现要点：
// 1. Span 结构体：记录 [start, end) 字节偏移
// 2. LineIndex：从源码构建行首偏移表
// 3. line_col() 方法：用二分查找把字节偏移转为 (行, 列)
```

**测试检查点**：
```rust
#[test]
fn test_line_col() {
    let src = "int main() {\n    return 42;\n}";
    let idx = LineIndex::new(src);
    assert_eq!(idx.line_col(0),  (1, 1));  // 'i'
    assert_eq!(idx.line_col(13), (2, 1));  // 第二行开头
    assert_eq!(idx.line_col(27), (3, 1));  // '}'
}
```

#### Step 1-2：Token 与种别码（`src/lexer/token.rs`）

```rust
// 实现要点：
// 1. TokenKind 枚举：关键字、标识符、字面量、运算符、界符、EOF
// 2. Token 结构体：kind + span
// 3. type_code() 方法：TokenKind → 整数种别码
// 4. lookup_keyword() 函数：字符串 → Option<TokenKind>
```

**测试检查点**：
```rust
#[test]
fn test_type_codes() {
    assert_eq!(TokenKind::KwInt.type_code(), 1);
    assert_eq!(TokenKind::Ident("x".into()).type_code(), 30);
    assert_eq!(TokenKind::IntLit(42).type_code(), 31);
    assert_eq!(TokenKind::Semi.type_code(), 88);
}

#[test]
fn test_keyword_lookup() {
    assert_eq!(lookup_keyword("int"), Some(TokenKind::KwInt));
    assert_eq!(lookup_keyword("main"), None); // 不是关键字
}
```

#### Step 1-3：错误类型（`src/error.rs`）

```rust
// 实现要点：
// 1. LexErrorKind 枚举：7 种词法错误
// 2. LexError 结构体：kind + span
// 3. Display trait 实现：人类可读的错误消息
```

#### Step 1-4：Lexer 核心扫描（`src/lexer/mod.rs`）

分阶段实现扫描器，每阶段加入新能力：

| 子步骤 | 新增能力 | 测试输入 |
|:---|:---|:---|
| **1-4a** | 跳过空白 + 识别单字符界符 `( ) { } ; ,` | `( ) ;` |
| **1-4b** | 标识符与关键字 | `int main return x` |
| **1-4c** | 十进制整数 | `0 42 1024` |
| **1-4d** | 十六进制/八进制/浮点 | `0xFF 077 3.14` |
| **1-4e** | 字符串与字符字面量 | `"hello" '\n'` |
| **1-4f** | 单/双/三字符运算符 (最长匹配) | `+ ++ += << <<= <= < ->` |
| **1-4g** | 注释跳过 | `// 注释` 和 `/* 块注释 */` |
| **1-4h** | 错误收集与恢复 | `@` 非法字符、未闭合字符串 |

#### Step 1-5：CLI 集成与产物导出

在 `main.rs` 中加入 `--dump-tokens` 选项：

```bash
cargo run -- --dump-tokens test/cases/main.c
# 输出写入 output/01_tokens.txt
```

**产物格式** (`output/01_tokens.txt`)：
```text
=== 词法分析结果 ===
源文件: test/cases/main.c

[Line  1, Col  1]  ( 1, "int")
[Line  1, Col  5]  (30, "main")
[Line  1, Col  9]  (82, "(")
[Line  1, Col 10]  (83, ")")
[Line  1, Col 12]  (84, "{")
...
[Line 13, Col  1]  (85, "}")
[Line 13, Col  2]  ( 0, "EOF")

共 58 个 Token, 0 个词法错误
```

### 1.3 测试用例文件

创建以下测试 C 文件：

**`test/cases/lexer_basic.c`** — 基础覆盖：
```c
int main() {
    int x = 42;
    return x;
}
```

**`test/cases/lexer_edge.c`** — 边界与消歧：
```c
// 最长匹配测试
int a = x+++y;      // x ++ + y
int b = x<<=1;      // x <<= 1
// 各种字面量
int hex = 0xFF;
int oct = 077;
float f = 3.14e-2;
char c = '\n';
char *s = "hello \"world\"";
// 错误恢复
int @bad = 089;
```

### 1.4 本阶段完成标志 ✅

- [ ] `cargo test` 中所有 lexer 相关测试通过
- [ ] `--dump-tokens` 对 `test/cases/main.c` 输出正确的二元式序列
- [ ] `output/01_tokens.txt` 文件已生成并保存
- [ ] 对含错误的源码能报出所有词法错误并继续扫描

---

## Phase 2：语法分析（Parser）

> **目标**：将 Token 序列构建为抽象语法树（AST）  
> **前置知识**：上下文无关文法（CFG）、递归下降、Pratt 表达式解析  
> **涉及文件**：`src/parser/ast.rs`、`src/parser/mod.rs`  
> **产物文件**：`output/02_ast.txt`、`output/02_ast.dot`

### 2.1 理论准备

#### 什么是语法分析？

词法分析把字符流变成了 Token 序列，但 Token 序列是**平的（flat）**——它不知道 `if (x > 0) { ... }` 是一个完整的条件语句。语法分析器的任务是识别 Token 序列中的**层次结构**，构建一棵**抽象语法树（AST）**。

类比：词法分析把字母组成了「单词」，语法分析把单词组成了「句子」和「段落」。

#### 核心概念

| 概念 | 解释 |
|:---|:---|
| **上下文无关文法 (CFG)** | 用产生式规则描述语言结构：`Stmt → if ( Expr ) Stmt` |
| **递归下降解析** | 每个文法非终结符对应一个解析函数，函数之间递归调用 |
| **Pratt 解析 (运算符优先级)** | 用 binding power 处理中缀/前缀/后缀表达式，优雅解决优先级和结合性 |
| **AST vs CST** | AST 只保留语义信息（丢弃括号、分号等），CST 保留所有语法细节 |
| **LL(1) / LL(k)** | 从左到右扫描，最左推导，向前看 1/k 个 Token 决定选哪条规则 |

#### 推荐阅读

- 《编译原理》第 4 章：语法分析
- [Pratt Parsing 教程](https://matklad.github.io/2020/04/13/simple-but-powerful-pratt-parsing.html)（Rust 作者写的，强烈推荐）
- [Crafting Interpreters - Parsing Expressions](https://craftinginterpreters.com/parsing-expressions.html)

### 2.2 文法定义（C 子集）

先支持一个**最小可用子集**，后续逐步扩展：

```text
Program      → FuncDef*

FuncDef      → TypeSpec Ident '(' ParamList? ')' Block

TypeSpec     → 'int' | 'void' | 'char' | 'float' | 'double'
                | TypeSpec '*'                          // 指针

ParamList    → Param (',' Param)*
Param        → TypeSpec Ident

Block        → '{' BlockItem* '}'
BlockItem    → Decl | Stmt

Decl         → TypeSpec Ident ('=' Expr)? ';'
                | TypeSpec Ident '[' Expr ']' ';'       // 数组声明

Stmt         → ExprStmt | ReturnStmt | IfStmt | WhileStmt
              | ForStmt | Block | BreakStmt | ContinueStmt

ExprStmt     → Expr? ';'
ReturnStmt   → 'return' Expr? ';'
IfStmt       → 'if' '(' Expr ')' Stmt ('else' Stmt)?
WhileStmt    → 'while' '(' Expr ')' Stmt
ForStmt      → 'for' '(' (Decl | ExprStmt) Expr? ';' Expr? ')' Stmt
BreakStmt    → 'break' ';'
ContinueStmt → 'continue' ';'

Expr         → AssignExpr
AssignExpr   → CondExpr (('=' | '+=' | '-=' | ...) AssignExpr)?
CondExpr     → LogOrExpr ('?' Expr ':' CondExpr)?
LogOrExpr    → LogAndExpr ('||' LogAndExpr)*
LogAndExpr   → EqExpr ('&&' EqExpr)*
EqExpr       → RelExpr (('==' | '!=') RelExpr)*
RelExpr      → AddExpr (('<' | '<=' | '>' | '>=') AddExpr)*
AddExpr      → MulExpr (('+' | '-') MulExpr)*
MulExpr      → UnaryExpr (('*' | '/' | '%') UnaryExpr)*
UnaryExpr    → ('+' | '-' | '!' | '~' | '&' | '*' | '++' | '--') UnaryExpr
              | PostfixExpr
PostfixExpr  → Primary ('[' Expr ']' | '(' ArgList? ')' | '.' Ident
              | '->' Ident | '++' | '--')*
Primary      → IntLit | FloatLit | CharLit | StrLit | Ident | '(' Expr ')'
ArgList      → Expr (',' Expr)*
```

### 2.3 实现步骤

#### Step 2-1：AST 节点定义（`src/parser/ast.rs`）

```rust
// 实现要点：
// 1. 表达式节点 Expr：每个变体对应文法中一种表达式形式
// 2. 语句节点 Stmt：if / while / for / return / block / expr-stmt
// 3. 声明节点 Decl：变量声明、函数定义
// 4. 顶层节点 Program：函数定义列表
// 5. 每个节点都携带 Span 用于错误报告
```

示例结构（逐步完善）：
```rust
pub struct Program {
    pub funcs: Vec<FuncDef>,
}

pub struct FuncDef {
    pub ret_ty: TypeSpec,
    pub name: String,
    pub params: Vec<Param>,
    pub body: Block,
    pub span: Span,
}

pub enum Expr {
    IntLit(u64, Span),
    Ident(String, Span),
    Binary(BinOp, Box<Expr>, Box<Expr>, Span),
    Unary(UnaryOp, Box<Expr>, Span),
    Call(Box<Expr>, Vec<Expr>, Span),
    // ... 逐步添加更多
}
```

#### Step 2-2：Parser 基础设施（`src/parser/mod.rs`）

```rust
// 实现要点：
// 1. Parser 结构体：持有 token 队列 + 当前位置
// 2. 辅助方法：peek(), advance(), expect(), eat()
// 3. 错误处理：ParseError 类型 + 错误恢复（同步到分号/右大括号）
```

#### Step 2-3：分阶段实现语法规则

| 子步骤 | 新增文法 | 测试输入 |
|:---|:---|:---|
| **2-3a** | Primary + 一元运算 | `42`, `-x`, `!flag` |
| **2-3b** | 二元表达式 (Pratt) | `1 + 2 * 3`, `a > b && c < d` |
| **2-3c** | 赋值表达式 | `x = 1`, `a += b` |
| **2-3d** | 变量声明 + 表达式语句 | `int x = 42;`, `x + 1;` |
| **2-3e** | return / if / else | `return 0;`, `if (x) { ... } else { ... }` |
| **2-3f** | while / for / break / continue | `while(1) { break; }` |
| **2-3g** | 函数定义 + 函数调用 | `int add(int a, int b) { return a+b; }` |
| **2-3h** | 数组 + 指针 | `int arr[10];`, `*p = 1;`, `p->x` |

#### Step 2-4：AST 转储与可视化

实现 `--dump-ast` 选项，输出两种格式：

**文本格式** (`output/02_ast.txt`)：
```text
Program
└── FuncDef "main" -> int
    ├── Params: ()
    └── Block
        ├── Decl: int x = 42
        └── ReturnStmt
            └── Ident "x"
```

**DOT 格式** (`output/02_ast.dot`)：
```dot
digraph AST {
    node0 [label="Program"];
    node1 [label="FuncDef: main"];
    node0 -> node1;
    // ...
}
```
可用 `dot -Tpng output/02_ast.dot -o output/02_ast.png` 生成图片。

### 2.4 测试用例文件

**`test/cases/parser_expr.c`**：
```c
int main() {
    int a = 1 + 2 * 3;           // 优先级
    int b = (1 + 2) * 3;         // 括号
    int c = a > 0 ? a : -a;      // 三元运算
    int d = a && b || c;          // 逻辑运算
    return a + b + c + d;
}
```

**`test/cases/parser_stmt.c`**：
```c
int main() {
    int sum = 0;
    for (int i = 0; i < 10; i++) {
        if (i % 2 == 0) {
            sum += i;
        } else {
            continue;
        }
    }
    while (sum > 100) {
        sum = sum / 2;
    }
    return sum;
}
```

### 2.5 本阶段完成标志 ✅

- [ ] `cargo test` 中所有 parser 相关测试通过
- [ ] `--dump-ast` 对测试用例输出正确的 AST 树形结构
- [ ] `output/02_ast.txt` 和 `output/02_ast.dot` 已生成
- [ ] 对语法错误能报出有意义的错误消息并尝试恢复

---

## Phase 3：语义分析（Sema）

> **目标**：在 AST 上执行类型检查、符号解析、作用域校验  
> **前置知识**：符号表、作用域规则、类型系统基础  
> **涉及文件**：`src/sema/mod.rs`、`src/sema/symtab.rs`、`src/sema/types.rs`  
> **产物文件**：`output/03_symtab.txt`、`output/03_typed_ast.txt`

### 3.1 理论准备

#### 什么是语义分析？

语法分析只检查程序的**形式**是否合法（括号是否匹配、语句结构是否正确）。但 `int x = "hello";` 语法上完全正确，语义上却错了——把字符串赋给整数变量。语义分析的任务就是检查这些**语法之外的约束**。

#### 核心概念

| 概念 | 解释 |
|:---|:---|
| **符号表 (Symbol Table)** | 记录每个变量/函数的名字、类型、作用域层级 |
| **作用域 (Scope)** | 名字的可见范围。内层作用域可以遮蔽外层的同名变量 |
| **类型检查** | 确保运算符的操作数类型兼容（如 `int + float` 需隐式转换） |
| **左值 vs 右值** | `x = 1` 中 `x` 必须是左值（可赋值的位置），`42` 是右值 |
| **类型推导与隐式转换** | `int + float → float`，`char → int` 整型提升 |

#### 推荐阅读

- 《编译原理》第 6 章：中间代码生成（类型检查部分）
- 《编译原理》第 2.7 节：符号表

### 3.2 实现步骤

#### Step 3-1：类型系统（`src/sema/types.rs`）

```rust
// 实现要点：
// 1. Type 枚举：Int, Float, Char, Void, Pointer(Box<Type>), Array(Box<Type>, usize)
//              Function { ret: Box<Type>, params: Vec<Type> }
// 2. 类型兼容性检查方法
// 3. 隐式类型转换规则
// 4. 类型大小 (sizeof) 计算
```

#### Step 3-2：符号表（`src/sema/symtab.rs`）

```rust
// 实现要点：
// 1. Symbol 结构体：name, ty, scope_level, is_defined, span
// 2. SymbolTable：用 Vec<HashMap<String, Symbol>> 实现作用域栈
// 3. enter_scope() / leave_scope()
// 4. define() / lookup() / lookup_current_scope()
// 5. 检测重复定义和未定义引用
```

#### Step 3-3：语义检查遍历（`src/sema/mod.rs`）

| 子步骤 | 检查内容 | 错误示例 |
|:---|:---|:---|
| **3-3a** | 变量声明和引用的作用域解析 | `x = 1;`（x 未声明）|
| **3-3b** | 重复定义检测 | `int x; int x;`（同作用域重复）|
| **3-3c** | 表达式类型推导 | `1 + 2` → `int`, `1.0 + 2` → `float` |
| **3-3d** | 赋值类型兼容性 | `int x = "hello";`（类型不兼容）|
| **3-3e** | 函数调用参数检查 | `add(1, 2, 3)` 参数个数不匹配 |
| **3-3f** | return 类型与函数返回值匹配 | `int f() { return "hello"; }` |
| **3-3g** | break/continue 仅出现在循环体内 | 循环外 `break;` |
| **3-3h** | 左值检查 | `42 = x;`（42 不是左值）|

#### Step 3-4：产物导出

**符号表快照** (`output/03_symtab.txt`)：
```text
=== 符号表 ===
Scope 0 (Global):
  main : () -> int  [defined at Line 1]
  add  : (int, int) -> int  [defined at Line 5]

Scope 1 (Function: main):
  x : int  [defined at Line 2]
  y : int  [defined at Line 3]

Scope 2 (Block: for-body):
  i : int  [defined at Line 4]
```

**类型标注 AST** (`output/03_typed_ast.txt`)：
```text
Program
└── FuncDef "main" -> int
    └── Block
        ├── Decl: x : int = IntLit(42) : int
        └── Return: Ident("x") : int
```

### 3.3 测试用例文件

**`test/cases/sema_types.c`**：
```c
int main() {
    int x = 42;
    float y = 3.14;
    float z = x + y;        // int + float -> float (隐式转换)
    int *p = &x;
    int v = *p;
    return 0;
}
```

**`test/cases/sema_errors.c`**（预期报错）：
```c
int main() {
    int x = "hello";         // 类型不兼容
    y = 1;                   // 未声明
    int x = 2;               // 重复定义
    42 = x;                  // 非左值
    break;                   // 不在循环中
    return "world";          // 返回类型不匹配
}
```

### 3.4 本阶段完成标志 ✅

- [ ] 符号表正确维护作用域嵌套
- [ ] 类型检查能捕获所有测试用例中的语义错误
- [ ] `output/03_symtab.txt` 和 `output/03_typed_ast.txt` 已生成
- [ ] 对语义错误能报出精确的行列号和错误描述

---

## Phase 4：中间表示（IR）

> **目标**：将 AST 翻译为低级的三地址码中间表示  
> **前置知识**：三地址码、基本块、控制流图（CFG）、SSA 形式（进阶）  
> **涉及文件**：`src/ir/inst.rs`、`src/ir/mod.rs`、`src/ir/opt.rs`  
> **产物文件**：`output/04_ir.txt`、`output/04_ir_opt.txt`

### 4.1 理论准备

#### 什么是中间表示？

IR 是介于高级源码和低级汇编之间的一种**平台无关**的指令序列。为什么不直接从 AST 生成汇编？因为：

1. **多前端复用**：不同语言（C, Go, Rust）可以翻译成同一种 IR
2. **多后端复用**：同一种 IR 可以翻译成 x86/ARM/RISC-V 汇编
3. **优化在 IR 层做**：常量折叠、死代码删除等优化在 IR 上比在 AST 或汇编上更方便

#### 核心概念

| 概念 | 解释 |
|:---|:---|
| **三地址码** | 每条指令最多三个操作数：`t1 = a + b` |
| **临时变量** | 编译器生成的中间结果：`t0`, `t1`, `t2`, ... |
| **标签 (Label)** | 跳转目标：`L0:`, `L1:`, ... |
| **基本块** | 一段直线代码，只有一个入口一个出口 |
| **控制流图 (CFG)** | 基本块之间的跳转关系图 |

#### 推荐阅读

- 《编译原理》第 6 章：中间代码生成
- 《编译原理》第 8 章：代码生成（IR 相关部分）
- [LLVM Language Reference](https://llvm.org/docs/LangRef.html)（工业级 IR 参考）

### 4.2 实现步骤

#### Step 4-1：IR 指令集定义（`src/ir/inst.rs`）

设计一个精简的三地址码指令集：

```rust
// 操作数
pub enum Operand {
    Const(i64),              // 整数常量
    Temp(usize),             // 临时变量 t0, t1, ...
    Name(String),            // 具名变量
}

// 指令
pub enum Inst {
    // 算术: dst = lhs op rhs
    BinOp { dst: usize, op: BinOp, lhs: Operand, rhs: Operand },
    // 一元: dst = op src
    UnaryOp { dst: usize, op: UnaryOp, src: Operand },
    // 赋值: dst = src
    Copy { dst: usize, src: Operand },
    // 函数调用: dst = call func(args...)
    Call { dst: Option<usize>, func: String, args: Vec<Operand> },
    // 返回
    Return(Option<Operand>),
    // 条件跳转: if cond goto label
    BranchIf { cond: Operand, target: usize },
    // 无条件跳转: goto label
    Jump(usize),
    // 标签
    Label(usize),
    // 内存: dst = load addr  /  store addr, val
    Load { dst: usize, addr: Operand },
    Store { addr: Operand, val: Operand },
}
```

#### Step 4-2：AST → IR 翻译（`src/ir/mod.rs`）

| 子步骤 | 翻译规则 | 示例 |
|:---|:---|:---|
| **4-2a** | 表达式翻译（递归） | `a + b * c` → `t0 = b * c; t1 = a + t0` |
| **4-2b** | 变量声明与赋值 | `int x = 42;` → `x = 42` |
| **4-2c** | if-else 控制流 | `if(c) S1 else S2` → 条件跳转 + 标签 |
| **4-2d** | while / for 循环 | `while(c) S` → 回边跳转 + 条件跳转 |
| **4-2e** | 函数调用与返回 | `add(1,2)` → `param 1; param 2; t0 = call add` |
| **4-2f** | 短路求值 | `a && b` → 如果 a 为假直接跳过 b |

#### Step 4-3：基础优化（`src/ir/opt.rs`）

实现简单但有效的优化 Pass：

| 优化 Pass | 效果 | 示例 |
|:---|:---|:---|
| **常量折叠** | 编译期计算常量表达式 | `t0 = 3 + 4` → `t0 = 7` |
| **常量传播** | 替换已知常量变量 | `x = 5; y = x + 1` → `y = 5 + 1` |
| **死代码删除** | 删除未使用的计算 | 移除 `t0 = ...`（若 t0 从未被读取）|
| **代数化简** | 利用代数恒等式 | `x * 1 → x`, `x + 0 → x`, `x * 2 → x << 1` |

#### Step 4-4：产物导出

**IR 文本** (`output/04_ir.txt`)：
```text
=== 中间表示 (IR) ===

function main:
    t0 = 0          ; int s = 0
    t1 = 0          ; int e = 0
    ...
L0:                  ; for 循环头
    t5 = t3 <= t1
    brif t5, L1
    jump L2
L1:                  ; 循环体
    t6 = t3 % 2
    t7 = t6 == 0
    brif t7, L3
    jump L4
L3:
    param t3
    call printf
L4:
    t3 = t3 + 1
    jump L0
L2:
    return 0
```

**优化后 IR** (`output/04_ir_opt.txt`)：
```text
=== 优化后 IR ===
应用的优化: 常量折叠, 死代码删除

function main:
    ... (优化后的指令，可与优化前对比)
```

### 4.3 本阶段完成标志 ✅

- [ ] AST 能正确翻译为三地址码
- [ ] 控制流（if/while/for）翻译正确
- [ ] 至少实现 2 种优化 Pass
- [ ] `output/04_ir.txt` 和 `output/04_ir_opt.txt` 已生成并可与源码对照

---

## Phase 5：代码生成（Codegen）

> **目标**：将 IR 翻译为目标平台汇编代码  
> **前置知识**：x86-64 / RISC-V 汇编基础、调用约定、寄存器分配  
> **涉及文件**：`src/codegen/mod.rs`、`src/codegen/regalloc.rs`、`src/codegen/taget.rs`  
> **产物文件**：`output/05_asm.s`、`output/05_regalloc.txt`

### 5.1 理论准备

#### 核心概念

| 概念 | 解释 |
|:---|:---|
| **指令选择** | 将 IR 指令映射为目标平台机器指令 |
| **寄存器分配** | 决定哪些临时变量放在寄存器中，哪些溢出到栈上 |
| **调用约定 (Calling Convention)** | 函数参数如何传递、返回值在哪、哪些寄存器由调用者/被调用者保存 |
| **栈帧布局** | 局部变量、溢出的寄存器、返回地址在栈上的位置 |
| **指令调度** | 重排指令以减少流水线停顿（进阶优化）|

#### 推荐阅读

- 《编译原理》第 8 章：代码生成
- [x86-64 System V ABI](https://refspecs.linuxbase.org/elf/x86_64-abi-0.99.pdf) 第 3.2 节（调用约定）
- [RISC-V 指令集手册](https://riscv.org/specifications/)

### 5.2 实现步骤（以 x86-64 为目标）

#### Step 5-1：目标平台抽象（`src/codegen/taget.rs`）

```rust
// 实现要点：
// 1. Register 枚举：RAX, RBX, RCX, ... (或 RISC-V: a0-a7, t0-t6, s0-s11)
// 2. 调用约定：参数寄存器列表、caller-saved / callee-saved 分类
// 3. 汇编指令文本生成辅助
```

#### Step 5-2：简单寄存器分配（`src/codegen/regalloc.rs`）

先用最简单的策略，后续优化：

| 策略 | 复杂度 | 适合阶段 |
|:---|:---|:---|
| **全部溢出到栈** | 最简单 | v0.1 — 先跑通 |
| **线性扫描分配** | 中等 | v0.2 — 性能提升 |
| **图着色** | 经典算法 | v0.3 — 课本标准 |

#### Step 5-3：IR → 汇编翻译（`src/codegen/mod.rs`）

| 子步骤 | 新增能力 |
|:---|:---|
| **5-3a** | 函数序幕/尾声 (prologue/epilogue) |
| **5-3b** | 算术指令翻译 (`add`, `sub`, `imul`, `idiv`) |
| **5-3c** | 比较与条件跳转 (`cmp`, `je`, `jne`, `jl`, ...) |
| **5-3d** | 函数调用 (按 System V ABI 传参) |
| **5-3e** | 局部变量栈分配 |
| **5-3f** | 全局变量 (.data 段) |

#### Step 5-4：产物导出

**汇编代码** (`output/05_asm.s`)：
```asm
    .text
    .globl main
main:
    pushq   %rbp
    movq    %rsp, %rbp
    subq    $16, %rsp
    movl    $42, -4(%rbp)       # int x = 42
    movl    -4(%rbp), %eax      # return x
    leave
    ret
```

**寄存器分配详情** (`output/05_regalloc.txt`)：
```text
=== 寄存器分配 ===
t0 → %eax (live: inst 3..5)
t1 → %ecx (live: inst 4..7)
t2 → SPILL [-8(%rbp)] (live: inst 1..10, 超出可用寄存器数)
```

### 5.3 本阶段完成标志 ✅

- [ ] 生成的汇编能被 `gcc -c` 或 `as` 成功汇编
- [ ] 简单程序（算术+函数调用）能正确执行并返回预期值
- [ ] `output/05_asm.s` 已生成，可手工检查
- [ ] 寄存器分配无误（至少实现栈溢出方案）

---

## Phase 6：端到端集成与测试

> **目标**：串联所有阶段，实现完整的编译流程  
> **涉及文件**：`src/main.rs`、`test/e2e.rs`

### 6.1 CLI 接口设计

```bash
# 完整编译
mini-cc test/cases/main.c -o main

# 分阶段调试（每个阶段都可独立导出产物）
mini-cc test/cases/main.c --dump-tokens      # → output/01_tokens.txt
mini-cc test/cases/main.c --dump-ast         # → output/02_ast.txt + .dot
mini-cc test/cases/main.c --dump-symtab      # → output/03_symtab.txt
mini-cc test/cases/main.c --dump-ir          # → output/04_ir.txt
mini-cc test/cases/main.c --dump-ir-opt      # → output/04_ir_opt.txt
mini-cc test/cases/main.c --dump-asm         # → output/05_asm.s
mini-cc test/cases/main.c --dump-all         # 导出所有阶段产物

# 在特定阶段停止
mini-cc test/cases/main.c --stop-after=lexer
mini-cc test/cases/main.c --stop-after=parser
mini-cc test/cases/main.c --stop-after=sema
mini-cc test/cases/main.c --stop-after=ir
```

### 6.2 端到端测试（`test/e2e.rs`）

```rust
// 对每个测试用例 .c 文件：
// 1. 调用 mini-cc 编译生成可执行文件
// 2. 运行可执行文件
// 3. 检查退出码和标准输出是否与预期一致

#[test]
fn test_return_42() {
    let status = compile_and_run("test/cases/return_42.c");
    assert_eq!(status.code(), Some(42));
}

#[test]
fn test_arithmetic() {
    let output = compile_and_run("test/cases/arithmetic.c");
    assert_eq!(output.stdout, "15\n");
}
```

### 6.3 本阶段完成标志 ✅

- [ ] `mini-cc main.c -o main && ./main` 能正确编译并运行
- [ ] `--dump-all` 一次性生成所有 6 个阶段的产物文件
- [ ] 端到端测试覆盖至少 10 个不同的测试用例
- [ ] 所有 `output/` 下的产物文件都已保存，可供回顾

---

## 学习进度追踪

在每个阶段完成后，回到此处打勾：

| 阶段 | 状态 | 预计耗时 | 核心难点 |
|:---|:---|:---|:---|
| Phase 0: 文法理论 | ⬜ 未开始 | 1 周 | 文法分类、FIRST/FOLLOW 集计算、左递归消除 |
| Phase 1: 词法分析 | ⬜ 未开始 | 1-2 周 | DFA 状态机设计、最长匹配、错误恢复 |
| Phase 2: 语法分析 | ⬜ 未开始 | 2-3 周 | Pratt 表达式解析、文法消歧、错误恢复 |
| Phase 3: 语义分析 | ⬜ 未开始 | 1-2 周 | 作用域嵌套、类型推导与隐式转换 |
| Phase 4: 中间表示 | ⬜ 未开始 | 2-3 周 | 控制流翻译、短路求值、SSA（进阶）|
| Phase 5: 代码生成 | ⬜ 未开始 | 2-3 周 | 寄存器分配、调用约定、栈帧布局 |
| Phase 6: 集成测试 | ⬜ 未开始 | 1 周 | CLI 设计、端到端测试框架 |

---

## 附录 A：每阶段 `cargo test` 命令速查

```bash
# 只运行某个模块的测试
cargo test --lib span::          # Span 相关测试
cargo test --lib lexer::         # 词法分析测试
cargo test --lib parser::        # 语法分析测试
cargo test --lib sema::          # 语义分析测试
cargo test --lib ir::            # IR 相关测试
cargo test --lib codegen::       # 代码生成测试
cargo test --test e2e            # 端到端测试

# 运行全部测试
cargo test

# 显示测试输出（用于调试）
cargo test -- --nocapture
```

## 附录 B：推荐开发工具

| 工具 | 用途 |
|:---|:---|
| `rust-analyzer` | Rust IDE 支持（VSCode / Emacs） |
| `cargo watch -x test` | 文件变更自动重跑测试 |
| `graphviz` (`dot`) | 将 `.dot` 文件渲染为 AST / CFG 图片 |
| `objdump -d` | 反汇编查看生成的机器码 |
| `gdb` / `lldb` | 调试生成的可执行文件 |
| `diff` | 对比优化前后的 IR |

## 附录 C：参考编译器项目

- [chibicc](https://github.com/rui314/chibicc) — 最小 C 编译器（C 语言实现，教学级）
- [shecc](https://github.com/jserv/shecc) — 自举 C 编译器（极简）
- [cproc](https://sr.ht/~mcf/cproc/) — 基于 QBE 后端的 C11 编译器
- [Crafting Interpreters](https://craftinginterpreters.com/) — 完整的解释器教程

---

> **提示**：准备好开始 Phase 1 了吗？告诉我，我会带你一步一步实现词法分析器！

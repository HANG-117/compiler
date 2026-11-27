# mini-cc 词法分析器（Lexer）设计文档

## 1. 模块目标与职责边界

本模块对应 `mini-cc` 编译器前端的**阶段 1（`src/lexer/`）**，同时满足两项设计目标：

1. **编译流水线职责**：将 C 语言子集源代码（`&str`）从左到右扫描为带有源码字节偏移（`Span`）的 `Token` 序列，剥离空白与注释，为后续递归下降与 Pratt 语法分析器提供无歧义输入。
2. **课程实验验收职责**：内置队列缓冲（`VecDeque<Token>`）与标准种别码映射，支持一键导出 `(种别码, 单词值)` 二元式属性字序列。

### 1.1 输入与输出契约

| 接口项 | Rust 类型 | 说明 |
| :--- | :--- | :--- |
| **输入** | `source: &str` | UTF-8 编码的 C 源程序完整文本 |
| **核心输出** | `VecDeque<Token>` | 按源码出现顺序入队的属性字队列，末尾固定追加 `TokenKind::Eof` |
| **错误集合** | `Vec<LexError>` | 扫描期间收集的所有词法错误，支持错误恢复与批量报告 |

### 1.2 首版范围界定（V1 Scope）

* **纳入支持**：常用 C 核心关键字、标识符、十进制/十六进制/八进制整数常量、基础浮点常量、字符与字符串字面量（含常用转义字符）、单/双/三字符运算符、界符、单行与多行注释。
* **暂不纳入**：完整 C 预处理器（`#include`、`#define` 宏展开，首版可将 `#` 开头行作为预处理指令跳过或留待独立预处理器阶段）、三字符组（Trigraphs）、复数/宽字符前缀（`L"..."`）。

---

## 2. 词法规范与种别码设计

### 2.1 正规定义（Regular Definitions）

以下正规式定义了非固定字面量单词的合法形态（扫描时遵循**最长匹配原则**与**关键字优先于标识符**两条消歧规则）：

```text
letter     -> [a-zA-Z_]
digit      -> [0-9]
hex_digit  -> [0-9a-fA-F]
oct_digit  -> [0-7]

ident      -> letter (letter | digit)*
int_dec    -> [1-9] digit* | 0
int_hex    -> 0 [xX] hex_digit+
int_oct    -> 0 oct_digit+
float_lit  -> digit+ '.' digit+ ([eE] [+-]? digit+)?
char_lit   -> '\'' ( [^'\\\n] | '\\' [ntrb0'\"\\] ) '\''
str_lit    -> '"'  ( [^"\\\n] | '\\' [ntrb0'\"\\] )* '"'

line_cmt   -> "//" [^\n]*
block_cmt  -> "/*" ( [^*] | '*' [^/] )* "*/"
```

### 2.2 种别码分配表（属性字编码规范）

采用**分段一词一码 + 字面量一类一码**方案，兼顾实验报告的清晰度与 Rust `enum` 的紧凑性：

| 类别 | 种别码区间 | 单词示例与对应编码 |
| :--- | :--- | :--- |
| **结束标记** | `0` | `EOF`（`0`） |
| **关键字** | `1` ～ `29` | `int`(1), `void`(2), `char`(3), `float`(4), `double`(5), `if`(6), `else`(7), `while`(8), `for`(9), `do`(10), `return`(11), `break`(12), `continue`(13), `const`(14), `struct`(15), `sizeof`(16), `typedef`(17) |
| **标识符** | `30` | 所有非关键字的合法 `ident`（`30`） |
| **常量字面量** | `31` ～ `34` | 整数常量 `IntLit`(31), 浮点常量 `FloatLit`(32), 字符常量 `CharLit`(33), 字符串常量 `StrLit`(34) |
| **算术与自增** | `40` ～ `46` | `+`(40), `-`(41), `*`(42), `/`(43), `%`(44), `++`(45), `--`(46) |
| **关系与逻辑** | `50` ～ `58` | `==`(50), `!=`(51), `<`(52), `<=`(53), `>`(54), `>=`(55), `&&`(56), `||`(57), `!`(58) |
| **位运算符** | `60` ～ `65` | `&`(60), `|`(61), `^`(62), `~`(63), `<<`(64), `>>`(65) |
| **赋值与复合赋值** | `70` ～ `79` | `=`(70), `+=`(71), `-=`(72), `*=`(73), `/=`(74), `%=`(75), `&=`(76), `|=`(77), `^=`(78), `<<=`/`>>=`(79) |
| **指针与界符** | `80` ～ `92` | `->`(80), `.`(81), `(`(82), `)`(83), `{`(84), `}`(85), `[`(86), `]`(87), `;`(88), `,`(89), `:`(90), `?`(91) |

---

## 3. 核心数据结构设计（Rust 实现规范）

### 3.1 源码位置信息（`src/span.rs`）

词法分析阶段只记录轻量的字节区间 `Span`，不急于在每个 Token 中冗余存储行列号；真正需要打印诊断信息时，再通过预构建的 `LineIndex`（记录每行换行符的字节偏移，配合二分查找）按需换算 `(line, col)`，降低内存占用。

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: usize, // 起始字节偏移（含）
    pub end: usize,   // 结束字节偏移（不含）
}

pub struct LineIndex {
    line_starts: Vec<usize>, // 每行首字节偏移，索引 0 固定为 0
}

impl LineIndex {
    pub fn new(src: &str) -> Self {
        /* 扫描 '\n' 记录行首偏移 */
        unimplemented!()
    }

    pub fn line_col(&self, offset: usize) -> (usize, usize) {
        /* 二分查找返回 1-based 行列号 */
        unimplemented!()
    }
}
```

### 3.2 单词与属性字定义（`src/lexer/token.rs`）

`Token` 同时保存强类型的 `TokenKind`（供语法分析器 `match` 使用）和源码区间 `Span`（供报错与截取原始词素 `&src[span.start..span.end]` 使用）。通过 `TokenKind::type_code(&self)` 直接映射实验所需的整数种别码。

```rust
use crate::span::Span;

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // 关键字
    KwInt, KwVoid, KwChar, KwFloat, KwDouble,
    KwIf, KwElse, KwWhile, KwFor, KwDo,
    KwReturn, KwBreak, KwContinue, KwConst, KwStruct, KwSizeof, KwTypedef,

    // 标识符与字面量
    Ident(String),
    IntLit(u64),
    FloatLit(f64),
    CharLit(char),
    StrLit(String),

    // 运算符
    Plus, Minus, Star, Slash, Percent, PlusPlus, MinusMinus,
    EqEq, BangEq, Lt, LtEq, Gt, GtEq, AndAnd, OrOr, Bang,
    Amp, Pipe, Caret, Tilde, Shl, Shr,
    Eq, PlusEq, MinusEq, StarEq, SlashEq, PercentEq, AmpEq, PipeEq, CaretEq, ShlEq, ShrEq,
    Arrow, Dot,

    // 界符与结束符
    LParen, RParen, LBrace, RBrace, LBracket, RBracket,
    Semi, Comma, Colon, Question,
    Eof,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}
```

### 3.3 扫描器核心结构（`src/lexer/mod.rs`）

**关键架构选择：基于字节切片游标扫描，而非 `Peekable<Chars>`。**

C 语言词法结构以 ASCII 为主，直接持有 `bytes: &'a [u8]` 和游标 `pos: usize` 具备三大优势：

* **任意位超前查看（Lookahead）**：`peek(0)`、`peek(1)`、`peek(2)` 均为 O(1) 切片读取，轻松区分 `<`、`<=`、`<<`、`<<=`。
* **零拷贝切片**：`&self.src[start..self.pos]` 直接拿到词素，无需逐字符 `String::push`。
* **UTF-8 安全兜底**：仅在遇到最高位为 1 的非 ASCII 字节（如注释或字符串中的中文、非法中文标点）时，通过 `self.src[self.pos..].chars().next()` 按完整 UTF-8 字符步长推进，避免切片落在字符中间引发 Panic。

```rust
use std::collections::VecDeque;
use crate::error::LexError;
use self::token::Token;

pub struct Lexer<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
    tokens: VecDeque<Token>,
    errors: Vec<LexError>,
}
```

---

## 4. 自动机状态转换与扫描算法

### 4.1 确定有限自动机（DFA）状态转换表

主循环始终从 `S0（初始态）` 出发，根据首字符分派至对应子自动机，直到达到终态输出一个 `Token` 后复位回 `S0`：

| 当前状态 | 输入字符类别 | 动作 | 下一状态 |
| :--- | :--- | :--- | :--- |
| **S0 (Start)** | 空白符 (`' '`, `\t`, `\r`, `\n`) | 丢弃并推进游标 | S0 |
| **S0 (Start)** | `a-z`, `A-Z`, `_` | 记录起点 `start = pos`，推进 | **S1 (Ident)** |
| **S0 (Start)** | `0` | 记录起点，推进并检查后续进制前缀 | **S2 (ZeroPrefix)** |
| **S0 (Start)** | `1-9` | 记录起点，推进 | **S3 (IntDec)** |
| **S0 (Start)** | `"` | 跳过左引号，初始化转义缓冲区 | **S4 (StrLit)** |
| **S0 (Start)** | `'` | 跳过左单引号 | **S5 (CharLit)** |
| **S0 (Start)** | `/` | 查看下一字符：`/` 入 S6，`*` 入 S7，`=` 输出 `/=`，否则输出 `/` | S6 / S7 / S0 |
| **S0 (Start)** | 运算符首字符 (`+`, `-`, `<`, `>`, `=`, `!`, `&`, `|`, `*`, `%`, `^`) | 进入多字符运算符最长匹配分支 | **S8 (OpMatch)** |
| **S0 (Start)** | 单字符界符 (`( ) { } [ ] ; , : ? ~ .`) | 直接构造对应 `Token` 入队 | S0 |
| **S0 (Start)** | 其他未定义字符 | 记录 `IllegalChar` 错误，按 UTF-8 字符步长跳过 | S0 |
| **S1 (Ident)** | `a-z`, `A-Z`, `0-9`, `_` | 持续推进 | S1 |
| **S1 (Ident)** | 其他字符 | 截取词素，查关键字表（命中→关键字，未命中→`Ident`）入队，**不消费当前字符** | S0 |
| **S2 (ZeroPrefix)** | `x` 或 `X` | 推进，继续读取 `hex_digit+` 并按 16 进制解析 | S0 |
| **S2 (ZeroPrefix)** | `.` | 推进，转入小数部分扫描 | **S3_F (Float)** |
| **S2 (ZeroPrefix)** | `0-7` | 推进，按 8 进制解析（若遇 `8`/`9` 报非法八进制错误） | S0 |
| **S2 (ZeroPrefix)** | 其他字符 | 输出 `IntLit(0)`，**不消费当前字符** | S0 |
| **S3 (IntDec)** | `0-9` | 持续推进 | S3 |
| **S3 (IntDec)** | `.` 且下一位为 `0-9` | 推进，进入浮点数小数扫描 | **S3_F (Float)** |
| **S3 (IntDec)** | 其他字符 | 解析 `u64`（检查溢出）并输出 `IntLit`，**不消费当前字符** | S0 |
| **S4 (StrLit)** | `\` | 读取并翻译转义字符（`\n`, `\t`, `\"`, `\\`, `\0` 等） | S4 |
| **S4 (StrLit)** | `"` | 消费右引号，输出 `StrLit` | S0 |
| **S4 (StrLit)** | `\n` 或 `EOF` | 报 `UnterminatedString` 错误，停止本词扫描 | S0 |
| **S6 (LineCmt)** | 非 `\n` 且非 `EOF` | 丢弃并推进 | S6 |
| **S6 (LineCmt)** | `\n` 或 `EOF` | 注释结束，回到初始态 | S0 |
| **S7 (BlockCmt)** | `*/` | 消费两个字符，注释结束 | S0 |
| **S7 (BlockCmt)** | `EOF` | 报 `UnterminatedComment` 错误 | S0 |

### 4.2 关键扫描细节与边界处理

* **关键字查找优化**：由于关键字集合在编译期固定，直接在 `lookup_keyword(lexeme: &str) -> Option<TokenKind>` 中使用 Rust 的 `match` 字符串模式匹配。编译器会自动将其优化为长度分派或跳转表，比运行时初始化 `HashMap` 更快且零堆分配。
* **最长匹配（Maximal Munch）顺序**：在 `S8` 状态中必须按**先三字符 → 再双字符 → 最后单字符**的顺序尝试匹配。例如遇到 `<` 时，依次检查 `<<=` → `<<` / `<=` → `<`。
* **负号处理原则**：词法分析器**不把 `-42` 合并为单个负整数常量**，而是拆分为 `Minus` 与 `IntLit(42)`。原因在于表达式 `a-1` 与 `return -1` 在词法层面无法区分减号与负号，交由语法分析器的一元前缀运算符规则处理才是标准做法。
* **非法标识符后缀检查**：遇到数字紧跟字母（如 `123abc`），若不特殊处理会被误拆为 `IntLit(123)` 和 `Ident("abc")`。建议在数字扫描结束时检查紧随字符是否为字母或下划线，若是则持续吞并至非字母数字边界并报告 `InvalidNumberLiteral` 错误，防止后续语法分析产生连锁假报错。

---

## 5. 错误处理与恢复策略（`src/error.rs`）

词法分析器采用**错误收集 + 最小粒度跳过恢复**策略：单次扫描尽可能暴露源码中所有词法错误，避免遇错即退。

```rust
use crate::span::Span;

#[derive(Debug, Clone, PartialEq)]
pub enum LexErrorKind {
    IllegalChar(char),         // 非法字符，如 '@', '$', 中文逗号 '，'
    UnterminatedString,        // 字符串跨行或到文件尾未闭合
    UnterminatedChar,          // 字符常量未闭合或内容为空/多于1个字符
    UnterminatedBlockComment,  // 块注释 '/*' 直到 EOF 未遇到 '*/'
    InvalidEscape(char),       // 不支持的转义序列，如 '\q'
    InvalidNumberLiteral,      // 非法进制（如 0x 无后续数字、089 八进制越界、123abc）
    IntegerOverflow,           // 整数字面量超过 u64 上限
}

#[derive(Debug, Clone, PartialEq)]
pub struct LexError {
    pub kind: LexErrorKind,
    pub span: Span,
}
```

### 错误恢复规则表

| 错误场景 | 恢复策略 |
| :--- | :--- |
| **非法字符**（如 `@`、中文分号 `；`） | 记录该字符的 `Span`，推进 1 个完整 UTF-8 字符，直接回到 `S0` 继续扫描。 |
| **未闭合字符串** | 扫描到换行符 `\n` 或 `EOF` 时终止当前字符串，记录错误并保留 `\n` 交回 `S0`，防止把后续多行正常代码全部吞进字符串里。 |
| **非法转义字符** | 记录 `InvalidEscape` 错误，继续扫描直到遇到闭合引号 `"`，保证字符串边界不被破坏。 |
| **未闭合块注释** | 消耗至 `EOF`，记录从 `/*` 起点到 `EOF` 的错误，随后正常追加 `TokenKind::Eof` 结束。 |

---

## 6. 双模式输出接口设计

为了同时服务于课程作业检查和后续编译器联调，`Lexer` 提供两套消费方式：

1. **编译器内部模式**：`pub fn tokenize(src: &str) -> (VecDeque<Token>, Vec<LexError>)`，直接将队列交由 `parser` 消费。
2. **实验属性字导出模式（CLI 参数 `--dump-tokens`）**：循环调用 `tokens.pop_front()` 从队列头部依次取出单词，结合原文本 `src` 输出标准二元式（附带位置信息便于调试）：

```text
[Line 1, Col 1]  ( 1, "int")
[Line 1, Col 5]  (30, "main")
[Line 1, Col 9]  (82, "(")
[Line 1, Col 10] (83, ")")
[Line 1, Col 12] (84, "{")
[Line 2, Col 5]  (11, "return")
[Line 2, Col 12] (31, "42")
[Line 2, Col 14] (88, ";")
[Line 3, Col 1]  (85, "}")
```

---

## 7. 单元测试与验收用例矩阵

在 `src/lexer/mod.rs` 内嵌 `#[cfg(test)]` 单元测试模块，覆盖以下 4 类必测场景：

| 测试分类 | 输入样例 | 预期结果 |
| :--- | :--- | :--- |
| **基础全覆盖** | 完整包含 `int/if/while/return`、数组、指针的函数 | 所有种别码、词素及 `Span` 字节区间与预期完全一致 |
| **最长匹配与消歧** | `a+++b`、`a===b`、`x<<=1`、`int1` vs `int 1` | 依次切分为 `a`, `++`, `+`, `b`；`a`, `==`, `=`, `b`；`x`, `<<=`, `1`；`Ident("int1")` |
| **注释与字面量边界** | `a/*注释*/b`、`"a//b/*c*/"`、`'\n'`、`0xFF`、`3.14e-2` | 注释拆开 `a` 和 `b`；字符串内的注释符号不被当作注释；转义与进制正确解析 |
| **错误与恢复** | `int @a = 089; "unclosed\n return 0;` | 准确报出 `@` 非法字符、`089` 非法八进制、未闭合字符串 3 处错误，且仍能正确识别末尾的 `return 0;` |
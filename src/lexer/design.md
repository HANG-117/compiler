# mini-cc 词法分析器（Lexer）设计文档

> 本文档不仅说明"设计了什么"，还会手把手解释**为什么这样做**、**代码怎么一步一步写**，以及对输入源码**逐字符走查的完整示例**。建议按照文末的 §8 实现路线图分 4 步完成。

---

## 目录

1. [模块目标与整体流程图](#1-模块目标与整体流程图)
2. [词法规范速查（正规定义 + 种别码表）](#2-词法规范速查正规定义--种别码表)
3. [基础设施：Span（先写这个）](#3-基础设施span先写这个)
4. [第一个文件 token.rs：逐行讲解](#4-第一个文件-tokenrs逐行讲解)
5. [第二个文件 mod.rs：扫描器核心逐行讲解](#5-第二个文件-modrs扫描器核心逐行讲解)
6. [完整走查示例：一行 C 代码从输入到输出](#6-完整走查示例一行-c-代码从输入到输出)
7. [错误处理（error.rs）与恢复策略](#7-错误处理errorrs与恢复策略)
8. [实现路线图：分 4 步完成](#8-实现路线图分-4-步完成)
9. [单元测试示例](#9-单元测试示例)

---

## 1. 模块目标与整体流程图

**一句话概括**：Lexer 负责把一整段 C 源码字符串拆分成一个个"单词"（Token），同时扔掉空白和注释。

```text
     ┌──────────────────────────┐
     │  输入: C 源码字符串 &str  │
     │  "int main() { ... }"   │
     └────────────┬─────────────┘
                  │
                  ▼
     ┌──────────────────────────┐
     │        Lexer 扫描        │
     │  逐字节从左到右扫描源码   │
     │  跳过空白、注释          │
     │  遇到关键字/数字/运算符  │
     │  → 构造 Token 放入队列   │
     │  遇到非法字符            │
     │  → 记录错误,继续扫描     │
     └────────────┬─────────────┘
                  │
         ┌────────┴────────┐
         ▼                 ▼
  VecDeque<Token>    Vec<LexError>
  [KwInt, Ident      [如果有非法
   ("main"), LParen,  字符等错误]
   RParen, LBrace,
   ..., Eof]
```

### 输入与输出

| 接口项 | Rust 类型 | 说明 |
|:---|:---|:---|
| **输入** | `source: &str` | UTF-8 编码的 C 源程序完整文本 |
| **核心输出** | `VecDeque<Token>` | 按源码出现顺序入队的 Token 队列，末尾追加 `Eof` |
| **错误集合** | `Vec<LexError>` | 扫描期间收集的所有词法错误 |

### V1 范围界定

* **支持**：C 核心关键字、标识符、十/十六/八进制整数、基础浮点数、字符/字符串字面量（含常用转义）、所有常见运算符、界符、单行/多行注释。
* **暂不支持**：预处理器（`#include`/`#define`）、三字符组、宽字符。

---

## 2. 词法规范速查（正规定义 + 种别码表）

### 2.1 正规定义

这些"正规式"描述了每种 Token 长什么样（扫描时遵循**最长匹配**原则和**关键字优先于标识符**规则）：

```text
letter     -> [a-zA-Z_]          // 字母或下划线
digit      -> [0-9]              // 十进制数字
hex_digit  -> [0-9a-fA-F]        // 十六进制数字
oct_digit  -> [0-7]              // 八进制数字

ident      -> letter (letter | digit)*        // 标识符: 字母开头
int_dec    -> [1-9] digit* | 0                // 十进制整数
int_hex    -> 0 [xX] hex_digit+               // 十六进制: 0x 或 0X 开头
int_oct    -> 0 oct_digit+                    // 八进制: 0 开头
float_lit  -> digit+ '.' digit+ ([eE] [+-]? digit+)?   // 浮点数
char_lit   -> '\'' ( 普通字符 | 转义字符 ) '\''          // 字符常量
str_lit    -> '"'  ( 普通字符 | 转义字符 )* '"'           // 字符串常量
line_cmt   -> "//" 直到行末                     // 单行注释
block_cmt  -> "/*" ... "*/"                     // 多行注释
```

**通俗解释**：
- `int_dec`: 要么是单独一个 `0`，要么是 `1-9` 开头后面跟任意数字，比如 `42`, `100`
- `int_hex`: 以 `0x` 或 `0X` 开头，后面至少一个十六进制字符，比如 `0xFF`, `0X1A`
- `int_oct`: 以 `0` 开头后面跟 `0-7`，比如 `077` 表示八进制的 63
- `float_lit`: 比如 `3.14`, `1.0e10`, `2.5E-3`

### 2.2 种别码分配表

每种 Token 对应一个整数编码（种别码），实验报告导出时使用：

| 类别 | 种别码 | 对应的 TokenKind 枚举 |
|:---|:---|:---|
| **结束标记** | `0` | `Eof` |
| **关键字** | `1`～`17` | `KwInt`(1), `KwVoid`(2), `KwChar`(3), `KwFloat`(4), `KwDouble`(5), `KwIf`(6), `KwElse`(7), `KwWhile`(8), `KwFor`(9), `KwDo`(10), `KwReturn`(11), `KwBreak`(12), `KwContinue`(13), `KwConst`(14), `KwStruct`(15), `KwSizeof`(16), `KwTypedef`(17) |
| **标识符** | `30` | `Ident(String)` |
| **整数常量** | `31` | `IntLit(u64)` |
| **浮点常量** | `32` | `FloatLit(f64)` |
| **字符常量** | `33` | `CharLit(char)` |
| **字符串常量** | `34` | `StrLit(String)` |
| **算术运算符** | `40`～`46` | `+`(40), `-`(41), `*`(42), `/`(43), `%`(44), `++`(45), `--`(46) |
| **关系与逻辑** | `50`～`58` | `==`(50), `!=`(51), `<`(52), `<=`(53), `>`(54), `>=`(55), `&&`(56), `\|\|`(57), `!`(58) |
| **位运算符** | `60`～`65` | `&`(60), `\|`(61), `^`(62), `~`(63), `<<`(64), `>>`(65) |
| **赋值** | `70`～`79` | `=`(70), `+=`(71), `-=`(72), `*=`(73), `/=`(74), `%=`(75), `&=`(76), `\|=`(77), `^=`(78), `<<=`/`>>=`(79) |
| **界符** | `80`～`91` | `->`(80), `.`(81), `(`(82), `)`(83), `{`(84), `}`(85), `[`(86), `]`(87), `;`(88), `,`(89), `:`(90), `?`(91) |

---

## 3. 基础设施：Span（先写这个）

**文件**：`src/span.rs`

`Span` 记录一个 Token 在源码字符串中的字节位置区间。为什么需要它？当编译器报错时需要告诉用户"第几行第几列出了什么错"——`Span` 就是这个定位信息的基础。

### 安全设计原则

直接用 `&src[start..end]` 索引字符串存在两个风险：
1. **越界 panic**：如果 `end > src.len()`，程序直接崩溃
2. **UTF-8 边界 panic**：如果 `start` 或 `end` 落在一个多字节字符（如中文）的中间，切片也会 panic

因此我们做了以下防护：
- **`new()` 返回 `Option`**：`start > end` 时返回 `None`，从源头防止非法区间
- **`slice()` 用 `str::get()` 代替直接索引**：越界或 UTF-8 边界错误时安全返回 `None`
- **字段设为私有**：外部只能通过 `start()` / `end()` 访问器读取，不能随意篡改

```rust
// ===== src/span.rs =====

/// 源码中的字节区间 [start, end)
///
/// 例如源码 "int main" 中:
///   "int"  → Span { start: 0, end: 3 }
///   "main" → Span { start: 4, end: 8 }
///
/// 字段为私有，必须通过 new() 构造，保证 start <= end 恒成立
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Span {
    start: usize,  // 起始字节偏移（包含）—— 注意：私有字段
    end: usize,    // 结束字节偏移（不包含）
}

impl Span {
    /// 创建一个新的 Span，start > end 时返回 None
    pub fn new(start: usize, end: usize) -> Option<Self> {
        if start <= end {
            Some(Span { start, end })
        } else {
            None
        }
    }

    /// 创建零长度 Span（用于 EOF Token 或占位）
    pub fn point(pos: usize) -> Self {
        Span { start: pos, end: pos }
    }

    /// 创建虚拟 Span（仅用于测试中不关心位置时的占位）
    pub fn dummy() -> Self {
        Span { start: 0, end: 0 }
    }

    // ---- 访问器 ----
    pub fn start(&self) -> usize { self.start }
    pub fn end(&self)   -> usize { self.end }
    pub fn len(&self)   -> usize { self.end - self.start }
    pub fn is_empty(&self) -> bool { self.start == self.end }

    // ---- 安全访问源码 ----

    /// 安全截取这个 Span 对应的原始文本
    /// 使用 str::get() 做边界检查，越界或切到 UTF-8 字符中间时返回 None
    ///
    /// 用法：
    ///   span.slice("int main()") → Some("int")
    ///   越界的 span.slice("short") → None（不会 panic）
    pub fn slice<'a>(&self, src: &'a str) -> Option<&'a str> {
        src.get(self.start..self.end)
    }

    /// 安全获取区间内第 offset 个字节
    /// span.byte_at(src_bytes, 0) → 区间内第一个字节
    pub fn byte_at(&self, src: &[u8], offset: usize) -> Option<u8> {
        let idx = self.start + offset;
        if idx < self.end { src.get(idx).copied() } else { None }
    }

    /// 合并两个 Span，生成覆盖两者的最小区间
    /// 用于语法分析：一条语句的 Span = 首 Token.span.merge(末 Token.span)
    pub fn merge(&self, other: &Span) -> Span {
        Span {
            start: self.start.min(other.start),
            end:   self.end.max(other.end),
        }
    }

    /// 检查该 Span 是否在给定源码的合法范围内
    pub fn is_valid_for(&self, src: &str) -> bool {
        self.end <= src.len()
            && src.is_char_boundary(self.start)
            && src.is_char_boundary(self.end)
    }
}
```

### 和旧版（直接索引）的对比

```rust
// ❌ 旧版：直接索引，遇到越界或 UTF-8 边界就 panic
pub fn slice<'a>(&self, src: &'a str) -> &'a str {
    &src[self.start..self.end]  // 危险！
}

// ✅ 新版：用 get() 安全访问，返回 Option
pub fn slice<'a>(&self, src: &'a str) -> Option<&'a str> {
    src.get(self.start..self.end)  // 越界 → None，不 panic
}
```

**关键点**：
- `Span` 本身**不存储文本内容**，只存两个数字（起始和结束位置）
- 需要原始文本时，用 `span.slice(src)` 安全地取，返回 `Option<&str>`
- 字段私有 + `new` 返回 `Option` → 从构造到使用全链路安全
- `#[derive(Copy)]` 表示它可以随意复制，非常轻量（就两个 `usize`）

---

## 4. 第一个文件 token.rs：逐行讲解

**文件**：`src/lexer/token.rs`

这个文件定义"一个单词长什么样"，是纯数据定义，不涉及扫描逻辑。

```rust
// ===== src/lexer/token.rs =====

use crate::span::Span;

// ---- 第一部分：TokenKind 枚举 ----
// 列举所有可能的 Token 类型
// 每个变体要么是固定关键字/符号（不带数据），
// 要么是携带值的字面量/标识符（带数据）

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // ========== 关键字（固定文本，不携带额外数据）==========
    // 这些 Token 的文本内容是确定的，比如 KwInt 一定对应 "int"
    KwInt,       // int
    KwVoid,      // void
    KwChar,      // char
    KwFloat,     // float
    KwDouble,    // double
    KwIf,        // if
    KwElse,      // else
    KwWhile,     // while
    KwFor,       // for
    KwDo,        // do
    KwReturn,    // return
    KwBreak,     // break
    KwContinue,  // continue
    KwConst,     // const
    KwStruct,    // struct
    KwSizeof,    // sizeof
    KwTypedef,   // typedef

    // ========== 标识符与字面量（携带解析后的值）==========
    // 这些 Token 的具体值只有扫描时才知道
    Ident(String),    // 标识符，如 "main", "count", "my_var"
    IntLit(u64),      // 整数常量，如 42, 0xFF, 077
    FloatLit(f64),    // 浮点常量，如 3.14, 1.0e-5
    CharLit(char),    // 字符常量，如 'a', '\n'
    StrLit(String),   // 字符串常量，如 "hello world"

    // ========== 运算符（固定文本）==========
    // 算术
    Plus,         // +
    Minus,        // -
    Star,         // *
    Slash,        // /
    Percent,      // %
    PlusPlus,     // ++
    MinusMinus,   // --

    // 关系与逻辑
    EqEq,         // ==
    BangEq,       // !=
    Lt,           // <
    LtEq,         // <=
    Gt,           // >
    GtEq,         // >=
    AndAnd,       // &&
    OrOr,         // ||
    Bang,         // !

    // 位运算
    Amp,          // &
    Pipe,         // |
    Caret,        // ^
    Tilde,        // ~
    Shl,          // <<
    Shr,          // >>

    // 赋值与复合赋值
    Eq,           // =
    PlusEq,       // +=
    MinusEq,      // -=
    StarEq,       // *=
    SlashEq,      // /=
    PercentEq,    // %=
    AmpEq,        // &=
    PipeEq,       // |=
    CaretEq,      // ^=
    ShlEq,        // <<=
    ShrEq,        // >>=

    // 其他
    Arrow,        // ->
    Dot,          // .

    // ========== 界符与结束标记 ==========
    LParen,       // (
    RParen,       // )
    LBrace,       // {
    RBrace,       // }
    LBracket,     // [
    RBracket,     // ]
    Semi,         // ;
    Comma,        // ,
    Colon,        // :
    Question,     // ?
    Eof,          // 文件结束标记（人造的，不对应实际字符）
}

// ---- 第二部分：种别码映射 ----
// 实验报告需要把每种 Token 映射成一个整数编码

impl TokenKind {
    /// 返回该 Token 类型对应的种别码（整数编码）
    /// 用于实验报告导出 (种别码, 单词值) 二元式
    pub fn type_code(&self) -> u32 {
        match self {
            // 关键字 1~17
            TokenKind::KwInt       => 1,
            TokenKind::KwVoid      => 2,
            TokenKind::KwChar      => 3,
            TokenKind::KwFloat     => 4,
            TokenKind::KwDouble    => 5,
            TokenKind::KwIf        => 6,
            TokenKind::KwElse      => 7,
            TokenKind::KwWhile     => 8,
            TokenKind::KwFor       => 9,
            TokenKind::KwDo        => 10,
            TokenKind::KwReturn    => 11,
            TokenKind::KwBreak     => 12,
            TokenKind::KwContinue  => 13,
            TokenKind::KwConst     => 14,
            TokenKind::KwStruct    => 15,
            TokenKind::KwSizeof    => 16,
            TokenKind::KwTypedef   => 17,

            // 标识符与字面量
            TokenKind::Ident(_)    => 30,
            TokenKind::IntLit(_)   => 31,
            TokenKind::FloatLit(_) => 32,
            TokenKind::CharLit(_)  => 33,
            TokenKind::StrLit(_)   => 34,

            // 算术 40~46
            TokenKind::Plus        => 40,
            TokenKind::Minus       => 41,
            TokenKind::Star        => 42,
            TokenKind::Slash       => 43,
            TokenKind::Percent     => 44,
            TokenKind::PlusPlus    => 45,
            TokenKind::MinusMinus  => 46,

            // 关系与逻辑 50~58
            TokenKind::EqEq        => 50,
            TokenKind::BangEq      => 51,
            TokenKind::Lt          => 52,
            TokenKind::LtEq        => 53,
            TokenKind::Gt          => 54,
            TokenKind::GtEq        => 55,
            TokenKind::AndAnd      => 56,
            TokenKind::OrOr        => 57,
            TokenKind::Bang        => 58,

            // 位运算 60~65
            TokenKind::Amp         => 60,
            TokenKind::Pipe        => 61,
            TokenKind::Caret       => 62,
            TokenKind::Tilde       => 63,
            TokenKind::Shl         => 64,
            TokenKind::Shr         => 65,

            // 赋值 70~79
            TokenKind::Eq          => 70,
            TokenKind::PlusEq      => 71,
            TokenKind::MinusEq     => 72,
            TokenKind::StarEq      => 73,
            TokenKind::SlashEq     => 74,
            TokenKind::PercentEq   => 75,
            TokenKind::AmpEq       => 76,
            TokenKind::PipeEq      => 77,
            TokenKind::CaretEq     => 78,
            TokenKind::ShlEq | TokenKind::ShrEq => 79,

            // 界符 80~91
            TokenKind::Arrow       => 80,
            TokenKind::Dot         => 81,
            TokenKind::LParen      => 82,
            TokenKind::RParen      => 83,
            TokenKind::LBrace      => 84,
            TokenKind::RBrace      => 85,
            TokenKind::LBracket    => 86,
            TokenKind::RBracket    => 87,
            TokenKind::Semi        => 88,
            TokenKind::Comma       => 89,
            TokenKind::Colon       => 90,
            TokenKind::Question    => 91,

            TokenKind::Eof         => 0,
        }
    }
}

// ---- 第三部分：Token 结构体 ----

/// 一个完整的词法单元 = 类型 + 在源码中的位置
#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokenKind,  // 这个 Token 是什么类型
    pub span: Span,       // 它在源码中的起止位置
}

impl Token {
    pub fn new(kind: TokenKind, span: Span) -> Self {
        Token { kind, span }
    }
}
```

### 为什么把 TokenKind 设计成 enum？

关键在于 Rust 的 `match` 表达式会**强制你处理所有情况**。将来写 Parser 时：

```rust
match token.kind {
    TokenKind::KwInt => { /* 解析 int 声明 */ }
    TokenKind::KwIf  => { /* 解析 if 语句 */ }
    TokenKind::Ident(name) => { /* 使用变量名 name */ }
    // ... 如果漏了某个变体，编译器会报 warning
    _ => { /* 其他情况 */ }
}
```

### 为什么有些变体带数据，有些不带？

- `KwInt` 不带数据：因为看到 `KwInt` 就知道它是 `"int"`，不需要额外存
- `Ident(String)` 带数据：因为标识符可以是 `"main"`、`"count"`、`"x"` 等任意名字，必须存下来
- `IntLit(u64)` 带数据：因为整数可以是 `42`、`0xFF`、`077`，必须存解析后的数值

---

## 5. 第二个文件 mod.rs：扫描器核心逐行讲解

**文件**：`src/lexer/mod.rs`

这是最核心也最长的部分。下面先给出完整的结构框架，然后**逐个方法详细讲解**。

### 5.1 文件头部与结构体定义

```rust
// ===== src/lexer/mod.rs =====

pub mod token;  // 声明 token 子模块（对应 token.rs 文件）

use std::collections::VecDeque;
use crate::span::Span;
use crate::error::{LexError, LexErrorKind};
use self::token::{Token, TokenKind};

/// 词法分析器核心结构
/// 生命周期参数 'a 表示它借用了外部的源码字符串
pub struct Lexer<'a> {
    src: &'a str,              // 原始源码字符串（用于切片取词素）
    bytes: &'a [u8],           // 源码的字节数组视图（用于快速逐字节访问）
    pos: usize,                // 当前扫描位置（字节偏移）—— 这就是"游标"
    tokens: VecDeque<Token>,   // 扫描结果队列
    errors: Vec<LexError>,     // 错误收集
}
```

**为什么同时保存 `src` 和 `bytes`？**
- `bytes`（即 `src.as_bytes()`）用于逐字节比较，通过 `self.bytes.get(idx)` 安全读取，避免直接索引越界
- `src` 用于切片取原始文本，通过 `self.src.get(start..self.pos)` 安全截取，避免越界或 UTF-8 边界 panic
- 两者指向同一块内存，不会有额外开销

**`pos` 是什么？**
`pos` 是一个不断往右移动的指针（游标），指向"下一个要看的字节"。扫描就是不断右移 `pos` 直到源码末尾。

```text
源码:  i  n  t     m  a  i  n  (  )
字节:  0  1  2  3  4  5  6  7  8  9
       ^
       pos=0 (开始扫描)

扫描完 "int" 后:
       i  n  t     m  a  i  n  (  )
       0  1  2  3  4  5  6  7  8  9
                ^
                pos=3

跳过空格后:
       i  n  t     m  a  i  n  (  )
       0  1  2  3  4  5  6  7  8  9
                   ^
                   pos=4
```

### 5.2 辅助方法（工具函数）

在写扫描逻辑之前，先准备几个小工具：

```rust
impl<'a> Lexer<'a> {
    /// 创建一个新的 Lexer
    pub fn new(src: &'a str) -> Self {
        Lexer {
            src,
            bytes: src.as_bytes(),
            pos: 0,
            tokens: VecDeque::new(),
            errors: Vec::new(),
        }
    }

    // ---- 以下是核心安全辅助方法 ----

    /// 查看当前位置往后第 offset 个字节，不移动游标
    /// peek(0) = 当前字符，peek(1) = 下一个字符
    /// 使用 checked_add + slice::get() 防止加法溢出或越界，越界时返回 0
    fn peek(&self, offset: usize) -> u8 {
        self.pos
            .checked_add(offset)
            .and_then(|idx| self.bytes.get(idx))
            .copied()
            .unwrap_or(0)
    }

    /// 把游标往前移一步（消费当前字符），确保不超过源码总长度
    fn advance(&mut self) {
        if self.pos < self.bytes.len() {
            self.pos += 1;
        }
    }

    /// 判断是否已经扫描到源码末尾
    fn is_at_end(&self) -> bool {
        self.pos >= self.bytes.len()
    }

    /// 安全截取 [start..self.pos) 对应的源码字符串
    /// 内部使用 str::get()，越界或落在 UTF-8 字符中间时返回 None
    fn slice_from(&self, start: usize) -> Option<&'a str> {
        self.src.get(start..self.pos)
    }

    /// 安全读取当前位置的一个完整 UTF-8 字符（用于多字节字符，如中文）
    fn next_char(&self) -> Option<char> {
        self.src.get(self.pos..).and_then(|s| s.chars().next())
    }

    /// 把一个 Token 放入结果队列
    /// Span::new 返回 Option，这里 start <= self.pos 恒成立所以 unwrap 安全
    fn emit(&mut self, kind: TokenKind, start: usize) {
        let span = Span::new(start, self.pos)
            .expect("emit: start 应 <= pos（Lexer 内部逻辑保证）");
        self.tokens.push_back(Token::new(kind, span));
    }

    /// 记录一个词法错误
    fn emit_error(&mut self, kind: LexErrorKind, start: usize) {
        let span = Span::new(start, self.pos)
            .expect("emit_error: start 应 <= pos");
        self.errors.push(LexError { kind, span });
    }
}
```

**图解 `peek` 方法**：

```text
源码:  a  +  +  b
字节:  0  1  2  3
       ^
       pos=1 时:
       peek(0) = b'+' (当前字符)
       peek(1) = b'+' (下一个字符)
       peek(2) = b'b' (再下一个)
```

这就是为什么 peek 能帮我们区分 `+`（单个加号）和 `++`（自增运算符）。

### 5.3 主扫描循环（最重要的方法）

这是整个 Lexer 的核心——一个大的 `while` 循环 + `match` 分派：

```rust
impl<'a> Lexer<'a> {
    /// 主入口：扫描整个源码，返回 Token 队列和错误列表
    pub fn tokenize(src: &str) -> (VecDeque<Token>, Vec<LexError>) {
        let mut lexer = Lexer::new(src);
        lexer.scan_all();
        (lexer.tokens, lexer.errors)
    }

    /// 主扫描循环
    fn scan_all(&mut self) {
        // 不断扫描直到源码末尾
        while !self.is_at_end() {
            // 看当前字符是什么，决定走哪个分支
            match self.peek(0) {
                // ---- 1. 跳过空白字符 ----
                b' ' | b'\t' | b'\r' | b'\n' => {
                    self.advance(); // 直接跳过，不产生 Token
                }

                // ---- 2. 字母或下划线开头 → 标识符或关键字 ----
                b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                    self.scan_ident_or_keyword();
                }

                // ---- 3. 数字开头 → 数字常量 ----
                b'0'..=b'9' => {
                    self.scan_number();
                }

                // ---- 4. 双引号 → 字符串常量 ----
                b'"' => {
                    self.scan_string();
                }

                // ---- 5. 单引号 → 字符常量 ----
                b'\'' => {
                    self.scan_char();
                }

                // ---- 6. 斜杠 → 可能是注释、除号、/= ----
                b'/' => {
                    self.scan_slash();
                }

                // ---- 7. 运算符（需要判断是否为多字符运算符）----
                b'+' | b'-' | b'*' | b'%' | b'=' | b'!' |
                b'<' | b'>' | b'&' | b'|' | b'^' => {
                    self.scan_operator();
                }

                // ---- 8. 单字符界符（一定只有一个字符，直接产出）----
                b'(' => { let s = self.pos; self.advance(); self.emit(TokenKind::LParen, s); }
                b')' => { let s = self.pos; self.advance(); self.emit(TokenKind::RParen, s); }
                b'{' => { let s = self.pos; self.advance(); self.emit(TokenKind::LBrace, s); }
                b'}' => { let s = self.pos; self.advance(); self.emit(TokenKind::RBrace, s); }
                b'[' => { let s = self.pos; self.advance(); self.emit(TokenKind::LBracket, s); }
                b']' => { let s = self.pos; self.advance(); self.emit(TokenKind::RBracket, s); }
                b';' => { let s = self.pos; self.advance(); self.emit(TokenKind::Semi, s); }
                b',' => { let s = self.pos; self.advance(); self.emit(TokenKind::Comma, s); }
                b':' => { let s = self.pos; self.advance(); self.emit(TokenKind::Colon, s); }
                b'?' => { let s = self.pos; self.advance(); self.emit(TokenKind::Question, s); }
                b'~' => { let s = self.pos; self.advance(); self.emit(TokenKind::Tilde, s); }
                b'.' => { let s = self.pos; self.advance(); self.emit(TokenKind::Dot, s); }

                // ---- 9. 其他未知字符 → 报错并跳过 ----
                _ => {
                    self.scan_illegal_char();
                }
            }
        }
        // 扫描结束，追加 EOF 标记
        self.emit(TokenKind::Eof, self.pos);
    }
}
```

**核心思路就是**：看第一个字符 → 判断该走哪个分支 → 调用对应的 `scan_xxx` 方法。

### 5.4 各 scan 方法详细实现

#### (a) 扫描标识符或关键字

```rust
/// 扫描标识符或关键字
/// 进入条件：当前字符是字母或下划线
/// 算法：一直往后读字母/数字/下划线，读完后查关键字表
fn scan_ident_or_keyword(&mut self) {
    let start = self.pos;  // 记住起始位置

    // 持续消费字母、数字、下划线
    while !self.is_at_end() {
        match self.peek(0) {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' => {
                self.advance();
            }
            _ => break,  // 遇到其他字符就停（注意：不消费这个字符！）
        }
    }

    // 安全截取扫描到的文本（词素），使用 str::get() 避免越界 panic
    let Some(lexeme) = self.slice_from(start) else {
        self.emit_error(LexErrorKind::IllegalChar('\0'), start);
        return;
    };

    // 查关键字表：如果匹配到关键字就用关键字类型，否则是标识符
    let kind = Self::lookup_keyword(lexeme)
        .unwrap_or_else(|| TokenKind::Ident(lexeme.to_string()));

    self.emit(kind, start);
}

/// 关键字查找表
/// 输入一个字符串，如果它是 C 关键字就返回对应的 TokenKind
fn lookup_keyword(lexeme: &str) -> Option<TokenKind> {
    match lexeme {
        "int"      => Some(TokenKind::KwInt),
        "void"     => Some(TokenKind::KwVoid),
        "char"     => Some(TokenKind::KwChar),
        "float"    => Some(TokenKind::KwFloat),
        "double"   => Some(TokenKind::KwDouble),
        "if"       => Some(TokenKind::KwIf),
        "else"     => Some(TokenKind::KwElse),
        "while"    => Some(TokenKind::KwWhile),
        "for"      => Some(TokenKind::KwFor),
        "do"       => Some(TokenKind::KwDo),
        "return"   => Some(TokenKind::KwReturn),
        "break"    => Some(TokenKind::KwBreak),
        "continue" => Some(TokenKind::KwContinue),
        "const"    => Some(TokenKind::KwConst),
        "struct"   => Some(TokenKind::KwStruct),
        "sizeof"   => Some(TokenKind::KwSizeof),
        "typedef"  => Some(TokenKind::KwTypedef),
        _          => None,  // 不是关键字
    }
}
```

**走查示例**：扫描 `"int1"` vs `"int "`

```text
输入 "int1":
  pos=0: 'i' → 字母，继续
  pos=1: 'n' → 字母，继续
  pos=2: 't' → 字母，继续
  pos=3: '1' → 数字，继续（标识符可以包含数字）
  pos=4: 到末尾/其他字符 → 停止
  词素 = "int1" → 查关键字表 → 未命中 → Ident("int1")

输入 "int ":
  pos=0: 'i' → 字母，继续
  pos=1: 'n' → 字母，继续
  pos=2: 't' → 字母，继续
  pos=3: ' ' → 空格，不是字母/数字/下划线 → 停止
  词素 = "int" → 查关键字表 → 命中 → KwInt
```

#### (b) 扫描数字常量

```rust
/// 扫描数字常量（整数或浮点数）
/// 进入条件：当前字符是 '0'-'9'
fn scan_number(&mut self) {
    let start = self.pos;
    let first = self.peek(0);

    if first == b'0' {
        // ---- 以 0 开头：可能是十六进制、八进制、浮点数、或者就是 0 ----
        self.advance(); // 消费 '0'

        match self.peek(0) {
            // 0x 或 0X → 十六进制
            b'x' | b'X' => {
                self.advance(); // 消费 'x'

                // 至少需要一个十六进制数字
                if !self.peek(0).is_ascii_hexdigit() {
                    self.emit_error(LexErrorKind::InvalidNumberLiteral, start);
                    return;
                }

                // 持续消费十六进制数字
                while self.peek(0).is_ascii_hexdigit() {
                    self.advance();
                }

                // 解析十六进制值（使用 get(2..) 安全去掉 "0x"/"0X" 前缀）
                let value = self.slice_from(start)
                    .and_then(|s| s.get(2..))
                    .and_then(|digits| u64::from_str_radix(digits, 16).ok())
                    .unwrap_or_else(|| {
                        self.emit_error(LexErrorKind::IntegerOverflow, start);
                        0
                    });
                self.check_invalid_suffix(start);
                self.emit(TokenKind::IntLit(value), start);
            }

            // 0 后面跟 0-7 → 八进制
            b'0'..=b'7' => {
                while matches!(self.peek(0), b'0'..=b'9') {
                    if self.peek(0) == b'8' || self.peek(0) == b'9' {
                        // 八进制中出现 8 或 9 → 非法
                        self.advance();
                        self.emit_error(LexErrorKind::InvalidNumberLiteral, start);
                        // 继续消费完剩余数字
                        while self.peek(0).is_ascii_digit() { self.advance(); }
                        self.check_invalid_suffix(start);
                        return;
                    }
                    self.advance();
                }

                // 解析八进制值（使用 get(1..) 安全去掉前导 '0'）
                let value = self.slice_from(start)
                    .and_then(|s| s.get(1..))
                    .and_then(|digits| u64::from_str_radix(digits, 8).ok())
                    .unwrap_or_else(|| {
                        self.emit_error(LexErrorKind::IntegerOverflow, start);
                        0
                    });
                self.check_invalid_suffix(start);
                self.emit(TokenKind::IntLit(value), start);
            }

            // 0 后面跟 '.' → 浮点数（如 0.5）
            b'.' if self.peek(1).is_ascii_digit() => {
                self.scan_float_after_dot(start);
            }

            // 其他情况：就是整数 0
            _ => {
                self.check_invalid_suffix(start);
                self.emit(TokenKind::IntLit(0), start);
            }
        }
    } else {
        // ---- 以 1-9 开头：十进制整数或浮点数 ----
        // 持续消费十进制数字
        while self.peek(0).is_ascii_digit() {
            self.advance();
        }

        // 检查是否有小数点 → 浮点数
        if self.peek(0) == b'.' && self.peek(1).is_ascii_digit() {
            self.scan_float_after_dot(start);
        } else {
            // 纯十进制整数
            let value = self.slice_from(start)
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or_else(|| {
                    self.emit_error(LexErrorKind::IntegerOverflow, start);
                    0
                });
            self.check_invalid_suffix(start);
            self.emit(TokenKind::IntLit(value), start);
        }
    }
}

/// 扫描浮点数的小数部分（从 '.' 开始）
/// 调用时 pos 指向 '.'
fn scan_float_after_dot(&mut self, start: usize) {
    self.advance(); // 消费 '.'

    // 消费小数部分的数字
    while self.peek(0).is_ascii_digit() {
        self.advance();
    }

    // 可选：指数部分 e/E
    if self.peek(0) == b'e' || self.peek(0) == b'E' {
        self.advance(); // 消费 'e'/'E'
        // 可选符号
        if self.peek(0) == b'+' || self.peek(0) == b'-' {
            self.advance();
        }
        // 指数数字
        while self.peek(0).is_ascii_digit() {
            self.advance();
        }
    }

    let value: f64 = self.slice_from(start)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0.0);
    self.emit(TokenKind::FloatLit(value), start);
}

/// 检查数字后面是否紧跟字母/下划线（如 "123abc"），如果是则报错
fn check_invalid_suffix(&mut self, start: usize) {
    if matches!(self.peek(0), b'a'..=b'z' | b'A'..=b'Z' | b'_') {
        // 吞并到非字母数字边界
        while matches!(self.peek(0), b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_') {
            self.advance();
        }
        self.emit_error(LexErrorKind::InvalidNumberLiteral, start);
    }
}
```

**走查示例**：扫描 `"0xFF"`

```text
  pos=0: '0' → 以 0 开头，advance → pos=1
  pos=1: 'x' → 十六进制！advance → pos=2
  pos=2: 'F' → 十六进制数字，advance → pos=3
  pos=3: 'F' → 十六进制数字，advance → pos=4
  pos=4: 到末尾 → 停止
  词素 = "0xFF", 解析 "FF" → 255
  输出: IntLit(255), Span{0, 4}
```

#### (c) 扫描字符串常量

```rust
/// 扫描字符串常量
/// 进入条件：当前字符是 '"'
fn scan_string(&mut self) {
    let start = self.pos;
    self.advance(); // 消费左引号 '"'

    let mut value = String::new(); // 存放解析后的字符串内容

    loop {
        if self.is_at_end() || self.peek(0) == b'\n' {
            // 到了文件末尾或换行但字符串还没闭合 → 报错
            self.emit_error(LexErrorKind::UnterminatedString, start);
            return;
        }

        match self.peek(0) {
            b'"' => {
                // 右引号 → 字符串结束
                self.advance(); // 消费右引号
                self.emit(TokenKind::StrLit(value), start);
                return;
            }
            b'\\' => {
                // 转义字符
                let esc_start = self.pos;
                self.advance(); // 消费 '\'
                if self.is_at_end() || self.peek(0) == b'\n' {
                    // '\' 后面直接到了行末或 EOF，避免继续推进越界
                    self.emit_error(LexErrorKind::UnterminatedString, start);
                    return;
                }
                match self.peek(0) {
                    b'n'  => { value.push('\n'); self.advance(); }
                    b't'  => { value.push('\t'); self.advance(); }
                    b'r'  => { value.push('\r'); self.advance(); }
                    b'\\' => { value.push('\\'); self.advance(); }
                    b'"'  => { value.push('"');  self.advance(); }
                    b'0'  => { value.push('\0'); self.advance(); }
                    b'\'' => { value.push('\''); self.advance(); }
                    _ => {
                        // 不认识的转义 → 按完整 UTF-8 字符跳过并报错，继续扫描
                        if let Some(ch) = self.next_char() {
                            self.pos += ch.len_utf8();
                            self.emit_error(LexErrorKind::InvalidEscape(ch), esc_start);
                        }
                    }
                }
            }
            _ => {
                // 普通字符：按完整 UTF-8 字符读取，避免中文等非 ASCII 字符被拆成单字节
                if let Some(ch) = self.next_char() {
                    value.push(ch);
                    self.pos += ch.len_utf8();
                } else {
                    self.emit_error(LexErrorKind::UnterminatedString, start);
                    return;
                }
            }
        }
    }
}
```

**走查示例**：扫描 `"he\nllo"`（包含转义的 `\n`）

```text
  pos=0: '"' → 左引号，advance → pos=1
  pos=1: 'h' → 普通字符，push 'h' → pos=2
  pos=2: 'e' → 普通字符，push 'e' → pos=3
  pos=3: '\' → 转义开始，advance → pos=4
  pos=4: 'n' → 转义 \n，push 换行符 → pos=5
  pos=5: 'l' → 普通字符，push 'l' → pos=6
  pos=6: 'l' → 普通字符，push 'l' → pos=7
  pos=7: 'o' → 普通字符，push 'o' → pos=8
  pos=8: '"' → 右引号，advance → pos=9
  输出: StrLit("he\nllo"), Span{0, 9}
```

#### (d) 扫描字符常量

```rust
/// 扫描字符常量
/// 进入条件：当前字符是 '\''
fn scan_char(&mut self) {
    let start = self.pos;
    self.advance(); // 消费左单引号

    if self.is_at_end() || self.peek(0) == b'\n' {
        self.emit_error(LexErrorKind::UnterminatedChar, start);
        return;
    }

    let ch: char;
    if self.peek(0) == b'\\' {
        // 转义字符
        self.advance(); // 消费 '\'
        if self.is_at_end() || self.peek(0) == b'\n' {
            self.emit_error(LexErrorKind::UnterminatedChar, start);
            return;
        }
        ch = match self.peek(0) {
            b'n'  => '\n',
            b't'  => '\t',
            b'r'  => '\r',
            b'\\' => '\\',
            b'\'' => '\'',
            b'0'  => '\0',
            _ => {
                if let Some(bad) = self.next_char() {
                    self.pos += bad.len_utf8();
                    self.emit_error(LexErrorKind::InvalidEscape(bad), start);
                }
                // 尝试消费闭合引号
                if self.peek(0) == b'\'' { self.advance(); }
                return;
            }
        };
        self.advance(); // 消费转义字符本体
    } else {
        // 普通字符：按完整 UTF-8 字符读取，保证游标落在字符边界上
        if let Some(c) = self.next_char() {
            ch = c;
            self.pos += c.len_utf8();
        } else {
            self.emit_error(LexErrorKind::UnterminatedChar, start);
            return;
        }
    }

    // 期望右单引号
    if self.peek(0) == b'\'' {
        self.advance();
        self.emit(TokenKind::CharLit(ch), start);
    } else {
        self.emit_error(LexErrorKind::UnterminatedChar, start);
    }
}
```

#### (e) 扫描斜杠（注释 / 除号 / /=）

```rust
/// 扫描斜杠开头的 Token
/// 进入条件：当前字符是 '/'
fn scan_slash(&mut self) {
    let start = self.pos;
    self.advance(); // 消费 '/'

    match self.peek(0) {
        b'/' => {
            // "//" → 单行注释，跳过直到行末
            while !self.is_at_end() && self.peek(0) != b'\n' {
                self.advance();
            }
            // 不产生 Token（注释被丢弃）
        }
        b'*' => {
            // "/*" → 多行注释
            self.advance(); // 消费 '*'
            loop {
                if self.is_at_end() {
                    // 到文件末尾都没找到 "*/" → 报错
                    self.emit_error(LexErrorKind::UnterminatedBlockComment, start);
                    return;
                }
                if self.peek(0) == b'*' && self.peek(1) == b'/' {
                    self.advance(); // 消费 '*'
                    self.advance(); // 消费 '/'
                    break;
                }
                self.advance();
            }
            // 不产生 Token
        }
        b'=' => {
            // "/=" → 除法赋值
            self.advance();
            self.emit(TokenKind::SlashEq, start);
        }
        _ => {
            // 单独的 "/" → 除法运算符
            self.emit(TokenKind::Slash, start);
        }
    }
}
```

#### (f) 扫描运算符（最长匹配）

这是最需要耐心的部分。核心思路：**先尝试匹配最长的运算符，再退而求其次**。

```rust
/// 扫描运算符
/// 进入条件：当前字符是 + - * % = ! < > & | ^
fn scan_operator(&mut self) {
    let start = self.pos;
    let ch = self.peek(0);
    let next = self.peek(1);     // 超前查看 1 个字符
    let next2 = self.peek(2);    // 超前查看 2 个字符

    // 注意：先检查三字符 → 再双字符 → 最后单字符
    match (ch, next, next2) {
        // ---- 三字符运算符 ----
        (b'<', b'<', b'=') => {
            self.pos += 3;
            self.emit(TokenKind::ShlEq, start);  // <<=
        }
        (b'>', b'>', b'=') => {
            self.pos += 3;
            self.emit(TokenKind::ShrEq, start);  // >>=
        }

        // ---- 双字符运算符 ----
        _ => match (ch, next) {
            (b'+', b'+') => { self.pos += 2; self.emit(TokenKind::PlusPlus, start); }    // ++
            (b'+', b'=') => { self.pos += 2; self.emit(TokenKind::PlusEq, start); }      // +=
            (b'-', b'-') => { self.pos += 2; self.emit(TokenKind::MinusMinus, start); }  // --
            (b'-', b'=') => { self.pos += 2; self.emit(TokenKind::MinusEq, start); }     // -=
            (b'-', b'>') => { self.pos += 2; self.emit(TokenKind::Arrow, start); }       // ->
            (b'*', b'=') => { self.pos += 2; self.emit(TokenKind::StarEq, start); }      // *=
            (b'%', b'=') => { self.pos += 2; self.emit(TokenKind::PercentEq, start); }   // %=
            (b'=', b'=') => { self.pos += 2; self.emit(TokenKind::EqEq, start); }        // ==
            (b'!', b'=') => { self.pos += 2; self.emit(TokenKind::BangEq, start); }      // !=
            (b'<', b'=') => { self.pos += 2; self.emit(TokenKind::LtEq, start); }        // <=
            (b'<', b'<') => { self.pos += 2; self.emit(TokenKind::Shl, start); }          // <<
            (b'>', b'=') => { self.pos += 2; self.emit(TokenKind::GtEq, start); }        // >=
            (b'>', b'>') => { self.pos += 2; self.emit(TokenKind::Shr, start); }          // >>
            (b'&', b'&') => { self.pos += 2; self.emit(TokenKind::AndAnd, start); }      // &&
            (b'&', b'=') => { self.pos += 2; self.emit(TokenKind::AmpEq, start); }       // &=
            (b'|', b'|') => { self.pos += 2; self.emit(TokenKind::OrOr, start); }        // ||
            (b'|', b'=') => { self.pos += 2; self.emit(TokenKind::PipeEq, start); }      // |=
            (b'^', b'=') => { self.pos += 2; self.emit(TokenKind::CaretEq, start); }     // ^=

            // ---- 单字符运算符 ----
            _ => {
                self.advance();
                let kind = match ch {
                    b'+' => TokenKind::Plus,
                    b'-' => TokenKind::Minus,
                    b'*' => TokenKind::Star,
                    b'%' => TokenKind::Percent,
                    b'=' => TokenKind::Eq,
                    b'!' => TokenKind::Bang,
                    b'<' => TokenKind::Lt,
                    b'>' => TokenKind::Gt,
                    b'&' => TokenKind::Amp,
                    b'|' => TokenKind::Pipe,
                    b'^' => TokenKind::Caret,
                    _    => unreachable!(),
                };
                self.emit(kind, start);
            }
        }
    }
}
```

**走查示例**：扫描 `"<<="`

```text
  pos=0: peek(0)='<', peek(1)='<', peek(2)='='
  匹配三字符 (b'<', b'<', b'=') → 命中！
  pos += 3 → pos=3
  输出: ShlEq, Span{0, 3}
```

**走查示例**：扫描 `"<="`

```text
  pos=0: peek(0)='<', peek(1)='=', peek(2)=（下一个字符）
  三字符检查: ('<','=',?) → 不匹配 <<= 也不匹配 >>=
  双字符检查: ('<','=') → 命中 <=！
  pos += 2 → pos=2
  输出: LtEq, Span{0, 2}
```

#### (g) 处理非法字符

```rust
/// 处理非法字符（如 @、$、中文标点等）
fn scan_illegal_char(&mut self) {
    let start = self.pos;

    // 安全地按 UTF-8 字符步长跳过（使用 str::get() 避免越界或边界 panic）
    if let Some(ch) = self.next_char() {
        self.pos += ch.len_utf8(); // 推进完整字符的字节数
        self.emit_error(LexErrorKind::IllegalChar(ch), start);
    } else {
        self.advance();
    }
}
```

**为什么不能直接 `self.pos += 1`？**
因为中文字符在 UTF-8 中占 3 个字节。如果你只跳 1 字节，`pos` 会落在一个汉字的中间，之后用 `&self.src[self.pos..]` 切片就会 panic。

---

## 6. 完整走查示例：一行 C 代码从输入到输出

输入源码：`int x = 42;`

```text
字节索引:  0  1  2  3  4  5  6  7  8  9 10
字符:      i  n  t     x     =     4  2  ;
```

**扫描过程**：

| 步骤 | pos | 看到 | 动作 | 产出的 Token |
|:---|:---|:---|:---|:---|
| 1 | 0 | `'i'` | → 进入 scan_ident_or_keyword | |
| | | | 消费 i,n,t → pos=3, 遇到空格停 | |
| | | | 词素="int", 查表命中 KwInt | `KwInt, Span{0,3}` |
| 2 | 3 | `' '` | → 空白，跳过 | (无) |
| 3 | 4 | `'x'` | → 进入 scan_ident_or_keyword | |
| | | | 消费 x → pos=5, 遇到空格停 | |
| | | | 词素="x", 查表未命中 → Ident | `Ident("x"), Span{4,5}` |
| 4 | 5 | `' '` | → 空白，跳过 | (无) |
| 5 | 6 | `'='` | → 进入 scan_operator | |
| | | | peek(0)='=', peek(1)=' ' | |
| | | | 双字符 ('=', ' ') 不匹配任何 | |
| | | | → 单字符 '=' → Eq | `Eq, Span{6,7}` |
| 6 | 7 | `' '` | → 空白，跳过 | (无) |
| 7 | 8 | `'4'` | → 进入 scan_number | |
| | | | 1-9 开头，消费 4,2 → pos=10 | |
| | | | 词素="42", 解析 → 42 | `IntLit(42), Span{8,10}` |
| 8 | 10 | `';'` | → 单字符界符 | `Semi, Span{10,11}` |
| 9 | 11 | EOF | → 循环结束 | `Eof, Span{11,11}` |

**最终输出队列**（`--dump-tokens` 格式）：
```text
( 1, "int")
(30, "x")
(70, "=")
(31, "42")
(88, ";")
( 0, "EOF")
```

---

## 7. 错误处理（error.rs）与恢复策略

**文件**：`src/error.rs`

```rust
// ===== src/error.rs =====

use crate::span::Span;

/// 词法错误的具体类型
#[derive(Debug, Clone, PartialEq)]
pub enum LexErrorKind {
    IllegalChar(char),         // 非法字符，如 '@', '$', 中文逗号 '，'
    UnterminatedString,        // 字符串到行末或文件末都没闭合
    UnterminatedChar,          // 字符常量未闭合或格式错误
    UnterminatedBlockComment,  // /* 一直到 EOF 都没有 */
    InvalidEscape(char),       // 不支持的转义，如 \q
    InvalidNumberLiteral,      // 非法数字，如 0xGG, 089, 123abc
    IntegerOverflow,           // 整数超过 u64 上限
}

/// 一个完整的词法错误 = 错误类型 + 在源码中的位置
#[derive(Debug, Clone, PartialEq)]
pub struct LexError {
    pub kind: LexErrorKind,
    pub span: Span,
}
```

### 核心设计原则：遇错不停，收集所有错误

**错误恢复**意味着遇到错误后不直接退出，而是跳过出错的部分继续扫描，尽可能在一次编译中报出所有错误。

| 错误场景 | 恢复策略 | 通俗解释 |
|:---|:---|:---|
| `@` 非法字符 | 记录错误，跳过该字符，继续 | "这个字符我不认识，跳过去看后面的" |
| `"unclosed` 未闭合字符串 | 扫到换行/EOF 停止，报错 | "引号没配对，到行末就别找了" |
| `\q` 非法转义 | 报错，但继续找闭合引号 | "转义不认识，但字符串边界不能乱" |
| `/* ...` 未闭合注释 | 消耗到 EOF，报错 | "注释没关，后面都当注释算了" |
| `089` 非法八进制 | 报错，消费完整数字 | "这不是合法八进制，但我知道这是个数" |
| `123abc` 数字后跟字母 | 吞并到边界，报错 | "这不是合法数字也不是合法标识符" |

---

## 8. 实现路线图：分 4 步完成

**每一步完成后都可以单独编译测试**，不用一次写完。

### Step 1：基础设施（20 分钟）

写好 3 个支撑文件，让项目能编译通过：

- [x] `src/span.rs`：只写 `Span` 结构体（§3 的代码直接抄）
- [x] `src/error.rs`：只写 `LexErrorKind` 和 `LexError`（§7 的代码直接抄）
- [x] `src/lexer/token.rs`：写 `TokenKind` 枚举、`Token` 结构体、`type_code` 方法（§4 的代码直接抄）
- [x] `src/lib.rs`：添加 `pub mod span; pub mod error; pub mod lexer;`

**验收标准**：`cargo check` 通过（无编译错误）。

### Step 2：最小可用 Lexer（1-2 小时）

在 `src/lexer/mod.rs` 中实现 Lexer 结构体，但只支持最基础的功能：

- [x] 辅助方法：`new`, `peek`, `advance`, `is_at_end`, `emit`（§5.2）
- [x] 主循环框架 `scan_all`（§5.3）
- [x] 跳过空白
- [x] `scan_ident_or_keyword`（标识符 + 关键字查表）
- [x] 单字符界符（`( ) { } [ ] ; ,` 等）

**这一步先不管数字、字符串、注释和多字符运算符。**

**验收标准**：能正确扫描 `int main() { return 0; }` 中除 `0` 以外的所有 Token。

### Step 3：补全核心扫描（2-3 小时）

逐个补齐：

- [x] `scan_number`（十进制整数，然后扩展到十六进制、八进制、浮点数）
- [x] `scan_string` + `scan_char`（字符串和字符常量）
- [x] `scan_slash`（注释 + 除号）
- [x] `scan_operator`（多字符运算符最长匹配）

**建议顺序**：先十进制整数 → 注释 → 字符串 → 运算符 → 十六进制/八进制 → 浮点数

**验收标准**：能正确扫描 `test/cases/` 下的所有测试用例文件。

### Step 4：错误处理 + 测试（1-2 小时）

- [x] `scan_illegal_char` + 各种错误收集
- [x] 检查非法数字后缀 `123abc`
- [x] 单元测试（§9）
- [x] `--dump-tokens` CLI 输出

**验收标准**：对包含错误的输入能报出正确的错误列表，且不影响后续正确 Token 的识别。

---

## 9. 单元测试示例

在 `src/lexer/mod.rs` 文件末尾添加：

```rust
#[cfg(test)]
mod tests {
    use super::*;

    // 辅助函数：只提取 TokenKind 列表（忽略 Span），方便断言
    fn kinds(src: &str) -> Vec<TokenKind> {
        let (tokens, _) = Lexer::tokenize(src);
        tokens.into_iter().map(|t| t.kind).collect()
    }

    #[test]
    fn test_simple_function() {
        // 最基础的测试：一个完整的简单函数
        let result = kinds("int main() { return 0; }");
        assert_eq!(result, vec![
            TokenKind::KwInt,
            TokenKind::Ident("main".to_string()),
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

    #[test]
    fn test_keywords_vs_identifiers() {
        // "int1" 是标识符，不是关键字 "int" + 数字 "1"
        assert_eq!(kinds("int1"), vec![
            TokenKind::Ident("int1".to_string()),
            TokenKind::Eof,
        ]);
        // "int 1" 是关键字 + 整数
        assert_eq!(kinds("int 1"), vec![
            TokenKind::KwInt,
            TokenKind::IntLit(1),
            TokenKind::Eof,
        ]);
    }

    #[test]
    fn test_operators_longest_match() {
        // a+++b → a, ++, +, b （最长匹配：先匹配 ++）
        assert_eq!(kinds("a+++b"), vec![
            TokenKind::Ident("a".to_string()),
            TokenKind::PlusPlus,
            TokenKind::Plus,
            TokenKind::Ident("b".to_string()),
            TokenKind::Eof,
        ]);
    }

    #[test]
    fn test_shift_assign() {
        // x<<=1 → x, <<=, 1
        assert_eq!(kinds("x<<=1"), vec![
            TokenKind::Ident("x".to_string()),
            TokenKind::ShlEq,
            TokenKind::IntLit(1),
            TokenKind::Eof,
        ]);
    }

    #[test]
    fn test_hex_and_octal() {
        assert_eq!(kinds("0xFF"), vec![TokenKind::IntLit(255), TokenKind::Eof]);
        assert_eq!(kinds("077"), vec![TokenKind::IntLit(63), TokenKind::Eof]);
    }

    #[test]
    fn test_string_with_escape() {
        assert_eq!(kinds(r#""hello\nworld""#), vec![
            TokenKind::StrLit("hello\nworld".to_string()),
            TokenKind::Eof,
        ]);
    }

    #[test]
    fn test_comments_stripped() {
        // 注释应该被完全丢弃
        assert_eq!(kinds("a // comment\nb"), vec![
            TokenKind::Ident("a".to_string()),
            TokenKind::Ident("b".to_string()),
            TokenKind::Eof,
        ]);
        assert_eq!(kinds("a /* block */ b"), vec![
            TokenKind::Ident("a".to_string()),
            TokenKind::Ident("b".to_string()),
            TokenKind::Eof,
        ]);
    }

    #[test]
    fn test_illegal_char_recovery() {
        // '@' 非法但不影响后面的 Token 识别
        let (tokens, errors) = Lexer::tokenize("int @a;");
        let kinds: Vec<_> = tokens.into_iter().map(|t| t.kind).collect();
        assert_eq!(kinds, vec![
            TokenKind::KwInt,
            TokenKind::Ident("a".to_string()),
            TokenKind::Semi,
            TokenKind::Eof,
        ]);
        assert_eq!(errors.len(), 1); // 应报出 1 个错误
    }
}
```

---

## 附录：关键设计决策速查

| 问题 | 决策 | 原因 |
|:---|:---|:---|
| 为什么用 `bytes: &[u8]` 而不是 `chars()` 迭代器？ | C 源码以 ASCII 为主，字节操作更快且支持任意位超前查看 | `peek(2)` 通过 `self.bytes.get(pos + 2)` 实现，O(1) 且不越界 |
| `-42` 是一个 Token 还是两个？ | 两个：`Minus` + `IntLit(42)` | `a-1` 和 `-1` 在词法层面无法区分，交给语法分析器处理 |
| 关键字怎么和标识符区分？ | 先当标识符扫描完，再查表 | 简单可靠，Rust `match` 编译后效率等同跳转表 |
| `Span` 存行列号吗？ | 不存，只存字节偏移 | 轻量 `Copy`，需要行列号时再通过 `LineIndex` 换算 |
| 遇到错误怎么办？ | 记录错误，跳过最小范围，继续扫描 | 一次扫描报出所有错误，用户体验更好 |

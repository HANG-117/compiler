// ===== src/lexer/token.rs =====

use crate::span::Span;


#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {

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

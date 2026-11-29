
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

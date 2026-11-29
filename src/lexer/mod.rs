pub mod token;  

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
impl<'a> Lexer<'a> {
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

}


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

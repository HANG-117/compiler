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
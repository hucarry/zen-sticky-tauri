/// 与渲染器无关的行内富文本片段。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Span {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub wavy: bool,
    pub strike: bool,
    pub code: bool,
}

impl Span {
    fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Default::default()
        }
    }

    pub fn has_style(&self) -> bool {
        self.bold || self.italic || self.underline || self.wavy || self.strike || self.code
    }
}

/// 备忘录块级结构。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Heading(u8, Vec<Span>),
    Quote(Vec<Span>),
    Hr,
    Ul(Vec<Vec<Span>>),
    Ol(Vec<Vec<Span>>),
    Text(Vec<Span>),
}

type InlineMarker = (&'static str, fn(&mut Span));

/// 行内标记规则，长标记排在短前缀标记之前，避免 `**` 被 `*` 啃掉一半、`~~` 被 `~` 啃掉。
const INLINE_MARKERS: &[InlineMarker] = &[
    ("**", |s| s.bold = true),
    ("~~", |s| s.strike = true),
    ("++", |s| s.underline = true),
    ("~", |s| s.wavy = true),
    ("*", |s| s.italic = true),
    ("`", |s| s.code = true),
];

/// 解析单行行内标记为 `Vec<Span>`（支持多组同种标记独立闭合，不支持跨行）。
pub fn parse_inline(raw: &str) -> Vec<Span> {
    if raw.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut plain_buf = String::new();
    let mut pos = 0;

    while pos < raw.len() {
        let rest = &raw[pos..];
        let mut matched = None;
        for &(delim, apply_style) in INLINE_MARKERS {
            if let Some(after_open) = rest.strip_prefix(delim) {
                if let Some(close_offset) = after_open.find(delim) {
                    if close_offset > 0 {
                        matched = Some((delim, apply_style, &after_open[..close_offset]));
                        break;
                    }
                }
            }
        }

        if let Some((delim, apply_style, inner)) = matched {
            if !plain_buf.is_empty() {
                out.push(Span::plain(std::mem::take(&mut plain_buf)));
            }
            let mut span = Span::plain(inner);
            apply_style(&mut span);
            out.push(span);
            pos += delim.len() * 2 + inner.len();
        } else {
            let ch = rest.chars().next().unwrap();
            plain_buf.push(ch);
            pos += ch.len_utf8();
        }
    }

    if !plain_buf.is_empty() {
        out.push(Span::plain(plain_buf));
    }
    out
}

/// 去掉所有行内标记符，返回纯文本（用于 Slint 降级文本展示及系统通知正文）。
pub fn strip_markers(raw: &str) -> String {
    parse_inline(raw)
        .into_iter()
        .map(|s| s.text)
        .collect::<String>()
}

/// 若整条文本由单一相同样式组成，返回样式汇总（供不支持混排的单行 `Text` 应用整行样式）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct UniformStyle {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub wavy: bool,
    pub strike: bool,
    pub code: bool,
}

pub fn uniform_style(spans: &[Span]) -> UniformStyle {
    if spans.is_empty() {
        return UniformStyle::default();
    }
    let first = &spans[0];
    if !first.has_style() {
        return UniformStyle::default();
    }
    if spans.iter().all(|s| {
        s.bold == first.bold
            && s.italic == first.italic
            && s.underline == first.underline
            && s.wavy == first.wavy
            && s.strike == first.strike
            && s.code == first.code
    }) {
        UniformStyle {
            bold: first.bold,
            italic: first.italic,
            underline: first.underline,
            wavy: first.wavy,
            strike: first.strike,
            code: first.code,
        }
    } else {
        UniformStyle::default()
    }
}

fn is_hr(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return false;
    }
    // 整行只有三个及以上的 - * _，或以空格分隔（如 `- - -`）
    let mut chars = trimmed.chars().filter(|c| !c.is_whitespace());
    let Some(first) = chars.next() else {
        return false;
    };
    if first != '-' && first != '*' && first != '_' {
        return false;
    }
    let mut count = 1usize;
    for ch in chars {
        if ch != first {
            return false;
        }
        count += 1;
    }
    count >= 3
}

fn parse_heading(line: &str) -> Option<(u8, &str)> {
    let bytes = line.as_bytes();
    let mut hashes = 0usize;
    while hashes < bytes.len() && bytes[hashes] == b'#' {
        hashes += 1;
    }
    if (1..=3).contains(&hashes) {
        let rest = &line[hashes..];
        let trimmed = rest.trim_start_matches([' ', '\t']);
        if trimmed.len() < rest.len() {
            return Some((hashes as u8, trimmed));
        }
    }
    None
}

fn parse_quote(line: &str) -> Option<&str> {
    let rest = line.strip_prefix('>')?;
    Some(rest.strip_prefix([' ', '\t']).unwrap_or(rest))
}

fn parse_ul(line: &str) -> Option<&str> {
    let trimmed = line.trim_start_matches(' ');
    let rest = trimmed
        .strip_prefix('-')
        .or_else(|| trimmed.strip_prefix('*'))?;
    let after_ws = rest.trim_start_matches([' ', '\t']);
    // 标记之后必须有空白，否则 `*斜体*` 会被误判为列表项
    if after_ws.len() < rest.len() {
        Some(after_ws)
    } else {
        None
    }
}

fn parse_ol(line: &str) -> Option<&str> {
    let trimmed = line.trim_start_matches(' ');
    let digits = trimmed.bytes().take_while(|b| b.is_ascii_digit()).count();
    if !(1..=9).contains(&digits) {
        return None;
    }
    let after_dot = trimmed[digits..].strip_prefix('.')?;
    let after_ws = after_dot.trim_start_matches([' ', '\t']);
    if after_ws.len() < after_dot.len() {
        Some(after_ws)
    } else {
        None
    }
}

/// 解析备忘正文为块级结构列表，连续同类列表合并为一个 `Ul` / `Ol`。
pub fn parse_memo(raw: &str) -> Vec<Block> {
    if raw.is_empty() {
        return Vec::new();
    }
    let mut blocks: Vec<Block> = Vec::new();

    for line in raw.split('\n') {
        if let Some((level, content)) = parse_heading(line) {
            blocks.push(Block::Heading(level, parse_inline(content)));
            continue;
        }
        if let Some(content) = parse_quote(line) {
            blocks.push(Block::Quote(parse_inline(content)));
            continue;
        }
        // 分隔线必须排在列表之前判定：`- - -` 两条规则都能匹配，它应该是一条线
        if is_hr(line) {
            blocks.push(Block::Hr);
            continue;
        }
        if let Some(content) = parse_ul(line) {
            let item = parse_inline(content);
            if let Some(Block::Ul(items)) = blocks.last_mut() {
                items.push(item);
            } else {
                blocks.push(Block::Ul(vec![item]));
            }
            continue;
        }
        if let Some(content) = parse_ol(line) {
            let item = parse_inline(content);
            if let Some(Block::Ol(items)) = blocks.last_mut() {
                items.push(item);
            } else {
                blocks.push(Block::Ol(vec![item]));
            }
            continue;
        }
        blocks.push(Block::Text(parse_inline(line)));
    }

    blocks
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span_bold(t: &str) -> Span {
        Span {
            text: t.into(),
            bold: true,
            ..Default::default()
        }
    }
    fn span_italic(t: &str) -> Span {
        Span {
            text: t.into(),
            italic: true,
            ..Default::default()
        }
    }
    fn span_underline(t: &str) -> Span {
        Span {
            text: t.into(),
            underline: true,
            ..Default::default()
        }
    }
    fn span_wavy(t: &str) -> Span {
        Span {
            text: t.into(),
            wavy: true,
            ..Default::default()
        }
    }
    fn span_strike(t: &str) -> Span {
        Span {
            text: t.into(),
            strike: true,
            ..Default::default()
        }
    }
    fn span_code(t: &str) -> Span {
        Span {
            text: t.into(),
            code: true,
            ..Default::default()
        }
    }

    #[test]
    fn inline_renders_all_six_markers() {
        assert_eq!(parse_inline("**粗**"), vec![span_bold("粗")]);
        assert_eq!(parse_inline("~~删~~"), vec![span_strike("删")]);
        assert_eq!(parse_inline("++下++"), vec![span_underline("下")]);
        assert_eq!(parse_inline("~波~"), vec![span_wavy("波")]);
        assert_eq!(parse_inline("*斜*"), vec![span_italic("斜")]);
        assert_eq!(parse_inline("`码`"), vec![span_code("码")]);
    }

    #[test]
    fn inline_two_groups_close_independently() {
        assert_eq!(
            parse_inline("**甲**和**乙**"),
            vec![span_bold("甲"), Span::plain("和"), span_bold("乙")]
        );
        assert_eq!(
            parse_inline("*甲*和*乙*"),
            vec![span_italic("甲"), Span::plain("和"), span_italic("乙")]
        );
    }

    #[test]
    fn bold_takes_precedence_over_italic() {
        let spans = parse_inline("**粗**");
        assert_eq!(spans.len(), 1);
        assert!(spans[0].bold && !spans[0].italic);
    }

    #[test]
    fn strike_takes_precedence_over_wavy() {
        let spans = parse_inline("~~删~~");
        assert_eq!(spans.len(), 1);
        assert!(spans[0].strike && !spans[0].wavy);
    }

    #[test]
    fn empty_inline_returns_empty() {
        assert!(parse_inline("").is_empty());
        assert!(parse_memo("").is_empty());
    }

    #[test]
    fn strip_markers_removes_delimiters_only() {
        assert_eq!(
            strip_markers("向**部门主管**汇报~大客户~*情况*"),
            "向部门主管汇报大客户情况"
        );
        assert_eq!(strip_markers("`code`与~~del~~"), "code与del");
    }

    #[test]
    fn uniform_style_detects_whole_line_formatting() {
        assert!(uniform_style(&parse_inline("**全加粗**")).bold);
        assert!(!uniform_style(&parse_inline("**部分**普通")).bold);
        assert!(!uniform_style(&parse_inline("纯文本")).bold);
    }

    #[test]
    fn html_like_text_stays_literal_without_injection() {
        let out = parse_memo("<script>alert(1)</script>");
        assert_eq!(
            out,
            vec![Block::Text(vec![Span::plain("<script>alert(1)</script>")])]
        );
        let img = parse_inline("**<img src=x onerror=alert(1)>**");
        assert_eq!(img, vec![span_bold("<img src=x onerror=alert(1)>")]);
    }

    #[test]
    fn headings_support_levels_1_to_3_and_reject_4() {
        assert_eq!(
            parse_memo("# 一"),
            vec![Block::Heading(1, vec![Span::plain("一")])]
        );
        assert_eq!(
            parse_memo("## 二"),
            vec![Block::Heading(2, vec![Span::plain("二")])]
        );
        assert_eq!(
            parse_memo("### 三"),
            vec![Block::Heading(3, vec![Span::plain("三")])]
        );
        assert_eq!(
            parse_memo("#### 四"),
            vec![Block::Text(vec![Span::plain("#### 四")])]
        );
    }

    #[test]
    fn quote_is_detected_and_plain_gt_stays_text() {
        assert_eq!(
            parse_memo("> 引用"),
            vec![Block::Quote(vec![Span::plain("引用")])]
        );
        assert_eq!(
            parse_memo("a > b"),
            vec![Block::Text(vec![Span::plain("a > b")])]
        );
    }

    #[test]
    fn heading_and_quote_apply_inline_markers() {
        assert_eq!(
            parse_memo("## **重点**"),
            vec![Block::Heading(2, vec![span_bold("重点")])]
        );
        assert_eq!(
            parse_memo("> *提示*"),
            vec![Block::Quote(vec![span_italic("提示")])]
        );
    }

    #[test]
    fn plain_lines_produce_separate_text_blocks() {
        assert_eq!(
            parse_memo("甲\n乙"),
            vec![
                Block::Text(vec![Span::plain("甲")]),
                Block::Text(vec![Span::plain("乙")])
            ]
        );
    }

    #[test]
    fn ul_ol_and_hr_are_parsed() {
        assert_eq!(
            parse_memo("- 无序项"),
            vec![Block::Ul(vec![vec![Span::plain("无序项")]])]
        );
        assert_eq!(
            parse_memo("1. 有序项"),
            vec![Block::Ol(vec![vec![Span::plain("有序项")]])]
        );
        assert_eq!(parse_memo("---"), vec![Block::Hr]);
    }

    #[test]
    fn consecutive_list_lines_merge_into_one_container() {
        assert_eq!(
            parse_memo("- 甲\n- 乙"),
            vec![Block::Ul(vec![
                vec![Span::plain("甲")],
                vec![Span::plain("乙")]
            ])]
        );
        assert_eq!(
            parse_memo("1. 甲\n2. 乙"),
            vec![Block::Ol(vec![
                vec![Span::plain("甲")],
                vec![Span::plain("乙")]
            ])]
        );
    }

    #[test]
    fn switching_list_type_closes_previous_container() {
        assert_eq!(
            parse_memo("- 甲\n1. 乙"),
            vec![
                Block::Ul(vec![vec![Span::plain("甲")]]),
                Block::Ol(vec![vec![Span::plain("乙")]]),
            ]
        );
    }

    #[test]
    fn text_after_list_is_not_swallowed() {
        assert_eq!(
            parse_memo("- 甲\n正文"),
            vec![
                Block::Ul(vec![vec![Span::plain("甲")]]),
                Block::Text(vec![Span::plain("正文")]),
            ]
        );
    }

    #[test]
    fn star_italic_is_not_mistaken_for_list() {
        assert_eq!(
            parse_memo("*斜体*"),
            vec![Block::Text(vec![span_italic("斜体")])]
        );
        assert_eq!(
            parse_memo("* 列表项"),
            vec![Block::Ul(vec![vec![Span::plain("列表项")]])]
        );
    }

    #[test]
    fn hr_variants_and_double_dash_rejection() {
        assert_eq!(parse_memo("- - -"), vec![Block::Hr]);
        assert_eq!(parse_memo("***"), vec![Block::Hr]);
        assert_eq!(parse_memo("___"), vec![Block::Hr]);
        assert_eq!(parse_memo("--"), vec![Block::Text(vec![Span::plain("--")])]);
    }

    #[test]
    fn ordered_list_strips_number_prefix() {
        assert_eq!(
            parse_memo("3. 甲"),
            vec![Block::Ol(vec![vec![Span::plain("甲")]])]
        );
    }

    #[test]
    fn list_item_applies_inline_markers() {
        assert_eq!(
            parse_memo("- **粗**"),
            vec![Block::Ul(vec![vec![span_bold("粗")]])]
        );
    }
}

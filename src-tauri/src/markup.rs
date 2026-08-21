//! 行内标记与富文本。

const WAVY_OPEN: &str = "<u><font color=\"#fb7185\">";
const WAVY_CLOSE: &str = "</font></u>";

const MARKERS: [(&str, &str, &str); 6] = [
    ("**", "**", "**"),
    ("~~", "~~", "~~"),
    ("++", "<u>", "</u>"),
    ("~", WAVY_OPEN, WAVY_CLOSE),
    ("*", "*", "*"),
    ("_", "*", "*"),
];

fn marker_at(chars: &[char], i: usize) -> Option<usize> {
    MARKERS.iter().position(|(m, _, _)| {
        let mc: Vec<char> = m.chars().collect();
        chars.len() >= i + mc.len() && chars[i..i + mc.len()] == mc[..]
    })
}

fn marker_chars(k: usize) -> usize {
    MARKERS[k].0.chars().count()
}

fn find_close(chars: &[char], from: usize, k: usize) -> Option<usize> {
    let want = marker_chars(k);
    let mut j = from;
    while j < chars.len() {
        if let Some(k2) = marker_at(chars, j) {
            if k2 == k {
                return Some(j);
            }
            let len2 = marker_chars(k2);
            if len2 > want {
                j += len2;
                continue;
            }
        }
        j += 1;
    }
    None
}

const NEEDS_ESCAPE: &[char] = &[
    '\\', '`', '*', '_', '[', ']', '<', '>', '&', '~', '|', '#', '-', '+', '!',
];

fn escape_char(c: char, out: &mut String) {
    if NEEDS_ESCAPE.contains(&c) {
        out.push('\\');
    }
    out.push(c);
}

fn convert(chars: &[char], out: &mut String) {
    let mut i = 0;
    while i < chars.len() {
        if let Some(k) = marker_at(chars, i) {
            let mlen = marker_chars(k);
            if let Some(end) = find_close(chars, i + mlen, k) {
                let inner = &chars[i + mlen..end];
                if inner.iter().any(|c| !c.is_whitespace()) {
                    out.push_str(MARKERS[k].1);
                    convert(inner, out);
                    out.push_str(MARKERS[k].2);
                    i = end + mlen;
                    continue;
                }
            }
        }
        escape_char(chars[i], out);
        i += 1;
    }
}

pub fn to_markdown(src: &str) -> String {
    let chars: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len() + 8);
    convert(&chars, &mut out);
    out
}

fn strip(chars: &[char], out: &mut String) {
    let mut i = 0;
    while i < chars.len() {
        if let Some(k) = marker_at(chars, i) {
            let mlen = marker_chars(k);
            if let Some(end) = find_close(chars, i + mlen, k) {
                let inner = &chars[i + mlen..end];
                if inner.iter().any(|c| !c.is_whitespace()) {
                    strip(inner, out);
                    i = end + mlen;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
}

pub fn to_plain(src: &str) -> String {
    let chars: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    strip(&chars, &mut out);
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Heading(u8, String),
    Rule,
    Body(String),
}

fn is_rule(line: &str) -> bool {
    let t = line.trim();
    if t.len() < 3 {
        return false;
    }
    ['-', '*', '_'].iter().any(|c| t.chars().all(|ch| ch == *c))
}

fn heading_level(line: &str) -> Option<(u8, String)> {
    let t = line.trim_start();
    let hashes = t.chars().take_while(|c| *c == '#').count();
    if hashes == 0 || hashes > 6 {
        return None;
    }
    let rest = &t[hashes..];
    if !rest.starts_with(' ') && !rest.is_empty() {
        return None;
    }
    Some((hashes as u8, rest.trim().to_string()))
}

pub fn split_blocks(md: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut body = String::new();
    let mut in_fence = false;

    let flush = |body: &mut String, blocks: &mut Vec<Block>| {
        let trimmed = body.trim_matches('\n');
        if !trimmed.trim().is_empty() {
            blocks.push(Block::Body(trimmed.to_string()));
        }
        body.clear();
    };

    for line in md.lines() {
        let t = line.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            in_fence = !in_fence;
            body.push_str(line);
            body.push('\n');
            if !in_fence {
                flush(&mut body, &mut blocks);
            }
            continue;
        }
        if in_fence {
            body.push_str(line);
            body.push('\n');
            continue;
        }
        if let Some((level, text)) = heading_level(line) {
            flush(&mut body, &mut blocks);
            blocks.push(Block::Heading(level, text));
            continue;
        }
        if is_rule(line) {
            flush(&mut body, &mut blocks);
            blocks.push(Block::Rule);
            continue;
        }
        body.push_str(line);
        body.push('\n');
    }
    flush(&mut body, &mut blocks);
    blocks
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Bold,
    Italic,
    Underline,
    Wavy,
    Strike,
    Code,
    Highlight,
    Heading,
    List,
    Quote,
}

impl Format {
    pub fn from_key(key: &str) -> Option<Format> {
        Some(match key {
            "bold" => Format::Bold,
            "italic" => Format::Italic,
            "underline" => Format::Underline,
            "wavy" => Format::Wavy,
            "strike" => Format::Strike,
            "code" => Format::Code,
            "highlight" => Format::Highlight,
            "heading" => Format::Heading,
            "list" => Format::List,
            "quote" => Format::Quote,
            _ => return None,
        })
    }

    fn pair(self) -> Option<(&'static str, &'static str)> {
        Some(match self {
            Format::Bold => ("**", "**"),
            Format::Italic => ("*", "*"),
            Format::Underline => ("<u>", "</u>"),
            Format::Wavy => (WAVY_OPEN, WAVY_CLOSE),
            Format::Strike => ("~~", "~~"),
            Format::Code => ("`", "`"),
            Format::Highlight => ("<font color=\"#b45309\">", "</font>"),
            _ => return None,
        })
    }

    fn line_prefix(self) -> Option<&'static str> {
        match self {
            Format::Heading => Some("## "),
            Format::List => Some("- "),
            Format::Quote => Some("> "),
            _ => None,
        }
    }
}

fn floor_boundary(text: &str, mut i: usize) -> usize {
    i = i.min(text.len());
    while i > 0 && !text.is_char_boundary(i) {
        i -= 1;
    }
    i
}

pub fn apply_format(
    text: &str,
    sel_start: usize,
    sel_end: usize,
    f: Format,
) -> (String, usize, usize) {
    let a = floor_boundary(text, sel_start.min(sel_end));
    let b = floor_boundary(text, sel_start.max(sel_end));

    if let Some(prefix) = f.line_prefix() {
        return apply_line_prefix(text, a, b, prefix);
    }
    let (open, close) = f.pair().expect("行内格式必有成对标记");

    if text[..a].ends_with(open) && text[b..].starts_with(close) {
        let mut out = String::with_capacity(text.len());
        out.push_str(&text[..a - open.len()]);
        out.push_str(&text[a..b]);
        out.push_str(&text[b + close.len()..]);
        return (out, a - open.len(), b - open.len());
    }

    let mut out = String::with_capacity(text.len() + open.len() + close.len());
    out.push_str(&text[..a]);
    out.push_str(open);
    out.push_str(&text[a..b]);
    out.push_str(close);
    out.push_str(&text[b..]);
    (out, a + open.len(), b + open.len())
}

fn apply_line_prefix(text: &str, a: usize, b: usize, prefix: &str) -> (String, usize, usize) {
    let b = if b > a && text[..b].ends_with('\n') {
        b - 1
    } else {
        b
    };

    let line_start = text[..a].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let line_end = text[b..].find('\n').map(|i| b + i).unwrap_or(text.len());
    let block = &text[line_start..line_end];

    let mut lines: Vec<String> = Vec::new();
    let non_empty: Vec<&str> = block.lines().filter(|l| !l.trim().is_empty()).collect();
    let all_marked = !non_empty.is_empty()
        && non_empty
            .iter()
            .all(|l| l.trim_start().starts_with(prefix.trim_end()));

    for line in block.lines() {
        if line.trim().is_empty() {
            lines.push(line.to_string());
            continue;
        }
        let indent_len = line.len() - line.trim_start().len();
        let (indent, rest) = line.split_at(indent_len);
        if all_marked {
            let stripped = rest
                .strip_prefix(prefix)
                .or_else(|| rest.strip_prefix(prefix.trim_end()))
                .unwrap_or(rest);
            lines.push(format!("{indent}{stripped}"));
        } else {
            lines.push(format!("{indent}{prefix}{rest}"));
        }
    }
    let replaced = lines.join("\n");

    let mut out = String::with_capacity(text.len() + replaced.len());
    out.push_str(&text[..line_start]);
    out.push_str(&replaced);
    out.push_str(&text[line_end..]);
    (out, line_start, line_start + replaced.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prototype_markers_map_to_commonmark() {
        assert_eq!(to_markdown("**粗体**"), "**粗体**");
        assert_eq!(to_markdown("~~删除~~"), "~~删除~~");
        assert_eq!(to_markdown("++下划线++"), "<u>下划线</u>");
        assert_eq!(to_markdown("*斜体*"), "*斜体*");
        assert_eq!(to_markdown("_斜体_"), "*斜体*");
        assert_eq!(
            to_markdown("~波浪~"),
            format!("{WAVY_OPEN}波浪{WAVY_CLOSE}")
        );
    }

    #[test]
    fn seed_text_from_the_prototype_converts() {
        let out = to_markdown("向**部门主管**汇报~大客户跟进情况~与下阶段业务规划");
        assert!(out.starts_with("向**部门主管**汇报"));
        assert!(out.contains(WAVY_OPEN));
        assert!(out.ends_with("与下阶段业务规划"));
    }

    #[test]
    fn nested_markers_recurse() {
        assert_eq!(to_markdown("**粗**中*斜*"), "**粗**中*斜*");
        assert_eq!(to_markdown("**外层*内层*收尾**"), "**外层*内层*收尾**");
        assert_eq!(
            to_markdown("~~删除里的++下划线++~~"),
            "~~删除里的<u>下划线</u>~~"
        );
    }

    #[test]
    fn double_marker_is_not_eaten_by_the_single_one() {
        assert_eq!(to_markdown("~~a~~"), "~~a~~");
        assert_eq!(to_markdown("**a**b**c**"), "**a**b**c**");
    }

    #[test]
    fn unclosed_markers_stay_literal() {
        assert_eq!(to_markdown("**未闭合"), "\\*\\*未闭合");
        assert_eq!(to_markdown("2 * 3 = 6"), "2 \\* 3 = 6");
        assert_eq!(to_markdown("****"), "\\*\\*\\*\\*");
    }

    fn all_angles_escaped(s: &str) -> bool {
        let chars: Vec<char> = s.chars().collect();
        chars
            .iter()
            .enumerate()
            .all(|(i, c)| *c != '<' || (i > 0 && chars[i - 1] == '\\'))
    }

    #[test]
    fn html_in_user_text_can_never_become_html() {
        let out = to_markdown("<script>alert(1)</script>");
        assert_eq!(out, "\\<script\\>alert(1)\\</script\\>");
        assert!(all_angles_escaped(&out), "{out}");

        let out = to_markdown("**加粗的 <img src=x onerror=alert(1)>**");
        assert_eq!(out, "**加粗的 \\<img src=x onerror=alert(1)\\>**");

        let out = to_markdown("++下划线 <b>粗</b>++");
        assert!(out.starts_with("<u>下划线 \\<b\\>"), "{out}");
        assert!(out.ends_with("\\</b\\></u>"), "{out}");
    }

    #[test]
    fn ampersands_and_brackets_are_escaped() {
        let out = to_markdown("A & B [链接](x) `代码`");
        assert!(out.contains("\\&"));
        assert!(out.contains("\\[链接\\]"));
        assert!(out.contains("\\`代码\\`"));
    }

    #[test]
    fn to_plain_strips_every_marker() {
        assert_eq!(to_plain("向**部门主管**汇报~情况~"), "向部门主管汇报情况");
        assert_eq!(to_plain("++下划线++与~~删除~~"), "下划线与删除");
        assert_eq!(to_plain("2 * 3"), "2 * 3");
    }

    #[test]
    fn blocks_split_out_headings_and_rules() {
        let md = "## 标题\n\n正文第一段\n- 列表\n\n---\n\n### 小标题\n收尾";
        assert_eq!(
            split_blocks(md),
            vec![
                Block::Heading(2, "标题".into()),
                Block::Body("正文第一段\n- 列表".into()),
                Block::Rule,
                Block::Heading(3, "小标题".into()),
                Block::Body("收尾".into()),
            ]
        );
    }

    #[test]
    fn fenced_code_keeps_its_hashes_and_dashes() {
        let md = "```\n# 不是标题\n---\n```\n后面";
        let blocks = split_blocks(md);
        assert_eq!(blocks.len(), 2);
        assert!(
            matches!(&blocks[0], Block::Body(b) if b.contains("# 不是标题") && b.contains("---"))
        );
        assert_eq!(blocks[1], Block::Body("后面".into()));
    }

    #[test]
    fn seven_hashes_is_not_a_heading() {
        assert_eq!(split_blocks("####### 七个").len(), 1);
        assert_eq!(
            split_blocks("#没空格").first(),
            Some(&Block::Body("#没空格".into()))
        );
    }

    #[test]
    fn format_wraps_only_the_selection() {
        let text = "前面 目标 后面";
        let start = text.find("目标").unwrap();
        let (out, a, b) = apply_format(text, start, start + "目标".len(), Format::Bold);
        assert_eq!(out, "前面 **目标** 后面");
        assert_eq!(&out[a..b], "目标");
    }

    #[test]
    fn format_toggles_off_when_already_wrapped() {
        let text = "前面 **目标** 后面";
        let start = text.find("目标").unwrap();
        let (out, a, b) = apply_format(text, start, start + "目标".len(), Format::Bold);
        assert_eq!(out, "前面 目标 后面");
        assert_eq!(&out[a..b], "目标");
    }

    #[test]
    fn empty_selection_inserts_the_pair_and_parks_the_cursor_inside() {
        let (out, a, b) = apply_format("ab", 1, 1, Format::Italic);
        assert_eq!(out, "a**b");
        assert_eq!(a, 2);
        assert_eq!(b, 2);
        let (out, a, _) = apply_format("", 0, 0, Format::Underline);
        assert_eq!(out, "<u></u>");
        assert_eq!(a, 3);
    }

    #[test]
    fn line_formats_cover_every_touched_line_and_toggle() {
        let text = "第一行\n第二行\n第三行";
        let (out, _, _) = apply_format(text, 0, text.find("第三行").unwrap(), Format::List);
        assert_eq!(out, "- 第一行\n- 第二行\n第三行");
        let (back, _, _) = apply_format(&out, 0, out.find("第二行").unwrap(), Format::List);
        assert_eq!(back, "第一行\n第二行\n第三行");
    }

    #[test]
    fn heading_and_quote_prefixes_apply_to_the_cursor_line() {
        let text = "上一行\n当前行\n下一行";
        let pos = text.find("当前行").unwrap() + 3;
        let (out, _, _) = apply_format(text, pos, pos, Format::Heading);
        assert_eq!(out, "上一行\n## 当前行\n下一行");
        let (out2, _, _) = apply_format(text, pos, pos, Format::Quote);
        assert_eq!(out2, "上一行\n> 当前行\n下一行");
    }

    #[test]
    fn offsets_inside_a_multibyte_char_do_not_panic() {
        let text = "中文文本";
        let (out, _, _) = apply_format(text, 1, 5, Format::Bold);
        assert!(out.contains("**"));
        let (out, _, _) = apply_format(text, 99, 99, Format::Bold);
        assert_eq!(out, "中文文本****");
    }
}

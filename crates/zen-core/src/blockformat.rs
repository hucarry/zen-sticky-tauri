/// 光标/选区格式化结果（所有偏移均使用 UTF-8 字节下标，与 Slint `TextInput`/`TextEdit` 对齐）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatResult {
    pub text: String,
    pub selection_start: usize,
    pub selection_end: usize,
}

fn clamp_to_char_boundary(s: &str, mut idx: usize) -> usize {
    if idx > s.len() {
        idx = s.len();
    }
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

/// 给选区覆盖到的每一行行首加上 `prefix`（如 `## `、`- `、`> `）。
/// 已经带有同样前缀的行原样跳过，避免连点变成 `- - 内容`。
pub fn apply_block_prefix(value: &str, start: usize, end: usize, prefix: &str) -> FormatResult {
    let s = clamp_to_char_boundary(value, start.min(end));
    let e = clamp_to_char_boundary(value, start.max(end));

    let line_start = if s == 0 {
        0
    } else {
        value[..s].rfind('\n').map_or(0, |i| i + 1)
    };
    let line_end = value[e..].find('\n').map_or(value.len(), |i| e + i);

    let slice = &value[line_start..line_end];
    let lines: Vec<&str> = slice.split('\n').collect();
    let mut added = 0usize;
    let mut prefixed = Vec::with_capacity(lines.len());
    for line in &lines {
        if line.starts_with(prefix) {
            prefixed.push((*line).to_string());
        } else {
            added += prefix.len();
            prefixed.push(format!("{prefix}{line}"));
        }
    }

    let first_shift = if lines[0].starts_with(prefix) {
        0
    } else {
        prefix.len()
    };

    let mut out = String::with_capacity(value.len() + added);
    out.push_str(&value[..line_start]);
    out.push_str(&prefixed.join("\n"));
    out.push_str(&value[line_end..]);

    FormatResult {
        text: out,
        selection_start: s + first_shift,
        selection_end: e + added,
    }
}

/// 行内格式化包裹或取消包裹：
/// - 选中内容已被同一组 `(prefix, suffix)` 包裹时剥掉；
/// - 否则用 `(prefix, suffix)` 包住选中内容；
/// - 未选中任何内容时插入 `{prefix}内容{suffix}` 并选中「内容」。
pub fn wrap_inline_selection(
    value: &str,
    start: usize,
    end: usize,
    prefix: &str,
    suffix: &str,
) -> FormatResult {
    let s = clamp_to_char_boundary(value, start.min(end));
    let e = clamp_to_char_boundary(value, start.max(end));

    if s != e {
        let selected = &value[s..e];
        if selected.starts_with(prefix)
            && selected.ends_with(suffix)
            && selected.len() >= prefix.len() + suffix.len()
        {
            let unwrapped = &selected[prefix.len()..selected.len() - suffix.len()];
            let mut out = String::with_capacity(value.len());
            out.push_str(&value[..s]);
            out.push_str(unwrapped);
            out.push_str(&value[e..]);
            return FormatResult {
                text: out,
                selection_start: s,
                selection_end: s + unwrapped.len(),
            };
        }
        let wrapped = format!("{prefix}{selected}{suffix}");
        let len = wrapped.len();
        let mut out = String::with_capacity(value.len() + prefix.len() + suffix.len());
        out.push_str(&value[..s]);
        out.push_str(&wrapped);
        out.push_str(&value[e..]);
        FormatResult {
            text: out,
            selection_start: s,
            selection_end: s + len,
        }
    } else {
        let placeholder = "内容";
        let insertion = format!("{prefix}{placeholder}{suffix}");
        let mut out = String::with_capacity(value.len() + insertion.len());
        out.push_str(&value[..s]);
        out.push_str(&insertion);
        out.push_str(&value[e..]);
        FormatResult {
            text: out,
            selection_start: s + prefix.len(),
            selection_end: s + prefix.len() + placeholder.len(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_in_middle_inserts_prefix_at_line_start() {
        // 中文按 UTF-8 字节算："你好" = 6 字节，光标在 3 字节处（"你|好"）
        let r = apply_block_prefix("你好", 3, 3, "## ");
        assert_eq!(r.text, "## 你好");
        assert_eq!(r.selection_start, 6);
        assert_eq!(r.selection_end, 6);
    }

    #[test]
    fn cursor_at_zero_with_leading_newline() {
        let r = apply_block_prefix("\n第二行", 0, 0, "- ");
        assert_eq!(r.text, "- \n第二行");
        assert_eq!(r.selection_start, 2);
    }

    #[test]
    fn multiline_selection_prefixes_every_line() {
        let input = "甲\n乙\n丙";
        let r = apply_block_prefix(input, 0, input.len(), "- ");
        assert_eq!(r.text, "- 甲\n- 乙\n- 丙");
        assert_eq!(r.selection_start, 2);
        assert_eq!(r.selection_end, r.text.len());
    }

    #[test]
    fn existing_prefix_is_not_duplicated() {
        let r = apply_block_prefix("- 已有\n新增", 0, "- 已有\n新增".len(), "- ");
        assert_eq!(r.text, "- 已有\n- 新增");
        assert_eq!(r.selection_start, 0);
    }

    #[test]
    fn emoji_and_chinese_byte_offsets_stay_on_char_boundary() {
        let input = "🎉 庆祝一下";
        let r = wrap_inline_selection(input, 0, 4, "**", "**");
        assert_eq!(r.text, "**🎉** 庆祝一下");
        assert_eq!(&r.text[r.selection_start..r.selection_end], "**🎉**");

        // 再调用一次剥离
        let r2 = wrap_inline_selection(&r.text, r.selection_start, r.selection_end, "**", "**");
        assert_eq!(r2.text, input);
        assert_eq!(&r2.text[r2.selection_start..r2.selection_end], "🎉");
    }

    #[test]
    fn empty_selection_inserts_placeholder_and_selects_it() {
        let r = wrap_inline_selection("hello ", 6, 6, "`", "`");
        assert_eq!(r.text, "hello `内容`");
        assert_eq!(&r.text[r.selection_start..r.selection_end], "内容");
    }

    #[test]
    fn unaligned_byte_offset_clamps_safely_without_panic() {
        let input = "中文"; // 6 bytes
        let r = apply_block_prefix(input, 2, 4, "> ");
        assert_eq!(r.text, "> 中文");
    }
}

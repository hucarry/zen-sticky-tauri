//! 行内标记纯文本转换工具。

const MARKERS: [(&str, &str, &str); 6] = [
    ("**", "**", "**"),
    ("~~", "~~", "~~"),
    ("++", "<u>", "</u>"),
    ("~", "<u>", "</u>"),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn to_plain_strips_every_marker() {
        assert_eq!(to_plain("向**部门主管**汇报~情况~"), "向部门主管汇报情况");
        assert_eq!(to_plain("++下划线++与~~删除~~"), "下划线与删除");
        assert_eq!(to_plain("2 * 3"), "2 * 3");
    }
}

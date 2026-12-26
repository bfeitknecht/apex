/// Character columns of every whole-word `word` in `text`.
pub fn word_columns(text: &str, word: &str) -> Vec<usize> {
    let chars: Vec<char> = text.chars().collect();
    let target: Vec<char> = word.chars().collect();
    if target.is_empty() {
        return Vec::new();
    }
    let boundary = |i: usize| chars.get(i).is_none_or(|c| !c.is_alphanumeric());
    (0..=chars.len().saturating_sub(target.len()))
        .filter(|&i| {
            chars[i..].starts_with(&target)
                && (i == 0 || boundary(i - 1))
                && boundary(i + target.len())
        })
        .collect()
}

/// `text` without its `*` marks, and every marked word with the number of
/// unmarked-or-marked occurrences of that word before it.
pub fn emphasis(text: &str) -> (String, Vec<(String, usize)>) {
    let mut plain = String::new();
    let mut marks = Vec::new();
    for (index, part) in text.split('*').enumerate() {
        if index % 2 == 1 && !part.is_empty() {
            let before = word_columns(&plain, part).len();
            marks.push((part.to_string(), before));
        }
        plain.push_str(part);
    }
    (plain, marks)
}

/// Wrap at spaces. Words longer than `width` break anywhere.
pub fn wrap_lines(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut result = Vec::new();
    for paragraph in text.split('\n') {
        let mut line = String::new();
        let mut used = 0;
        for word in paragraph.split_whitespace() {
            if used > 0 && used + 1 + word.chars().count() > width {
                result.push(std::mem::take(&mut line));
                used = 0;
            } else if used > 0 {
                line.push(' ');
                used += 1;
            }
            for c in word.chars() {
                if used == width {
                    result.push(std::mem::take(&mut line));
                    used = 0;
                }
                line.push(c);
                used += 1;
            }
        }
        result.push(line);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_wrap_and_long_words_break() {
        assert_eq!(wrap_lines("one two three", 7), ["one two", "three"]);
        assert_eq!(wrap_lines("abcdefgh", 3), ["abc", "def", "gh"]);
        assert_eq!(wrap_lines("a\n\nb", 5), ["a", "", "b"]);
        assert_eq!(wrap_lines("ab", 0), ["a", "b"]);
    }

    #[test]
    fn only_whole_words_have_a_column() {
        assert_eq!(word_columns("check my cv.", "cv"), [9]);
        assert!(word_columns("cvs recv", "cv").is_empty());
        assert!(word_columns("", "cv").is_empty());
        assert_eq!(word_columns("a cv, a cv", "cv"), [2, 8]);
    }

    #[test]
    fn marks_count_the_occurrences_before_them() {
        let (plain, marks) = emphasis("my blog is the *blog*.");
        assert_eq!(plain, "my blog is the blog.");
        assert_eq!(marks, [("blog".to_string(), 1)]);
        assert_eq!(emphasis("no marks").1, []);
    }
}

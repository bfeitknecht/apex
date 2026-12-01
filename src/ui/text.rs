//! Text layout helpers.

/// Character column of `word` in `text` as a whole word, if present.
pub fn word_column(text: &str, word: &str) -> Option<usize> {
    let chars: Vec<char> = text.chars().collect();
    let target: Vec<char> = word.chars().collect();
    (0..=chars.len().saturating_sub(target.len())).find(|&i| {
        chars[i..].starts_with(&target)
            && (i == 0 || !chars[i - 1].is_alphanumeric())
            && chars
                .get(i + target.len())
                .is_none_or(|c| !c.is_alphanumeric())
    })
}

/// Wrap at spaces. Words longer than `width` break anywhere.
pub fn wrap_lines(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut result = Vec::new();
    for paragraph in text.split('\n') {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let mut chars = word.chars().peekable();
            if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > width {
                result.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            while let Some(c) = chars.next() {
                line.push(c);
                if line.chars().count() == width && chars.peek().is_some() {
                    result.push(std::mem::take(&mut line));
                }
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
        assert_eq!(word_column("check my cv.", "cv"), Some(9));
        assert_eq!(word_column("cvs recv", "cv"), None);
        assert_eq!(word_column("", "cv"), None);
    }
}

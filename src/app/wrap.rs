use textwrap::core::display_width;

#[derive(Debug, Default)]
pub struct WrappedMessage {
    width: usize,
    len: usize,
    lines: Vec<String>,
    tail: String,
}

impl WrappedMessage {
    pub fn sync(&mut self, content: &str, width: usize) {
        let width = width.max(1);

        if self.width != width || self.len > content.len() {
            self.width = width;
            self.len = 0;
            self.lines.clear();
            self.tail.clear();
        }

        if self.len == content.len() {
            return;
        }

        let delta = &content[self.len..];
        self.len = content.len();
        self.feed(delta);
    }

    fn feed(&mut self, mut delta: &str) {
        while let Some(pos) = delta.find('\n') {
            self.tail.push_str(&delta[..pos]);
            let complete = std::mem::take(&mut self.tail);
            self.push_wrapped(&complete);
            delta = &delta[pos + 1..];
        }

        self.tail.push_str(delta);
        self.trim_tail();
    }

    fn push_wrapped(&mut self, text: &str) {
        let wrapped = textwrap::wrap(text, self.width);

        if wrapped.is_empty() {
            self.lines.push(String::new());
        } else {
            self.lines
                .extend(wrapped.into_iter().map(|line| line.into_owned()));
        }
    }

    fn trim_tail(&mut self) {
        let mut cursor = 0;

        loop {
            let cut = line_cut(&self.tail[cursor..], self.width);
            let Some((end, next)) = cut else {
                break;
            };

            let line = self.tail[cursor..cursor + end].trim_end().to_string();
            if !line.is_empty() {
                self.lines.push(line);
            }
            cursor += next;
        }

        if cursor > 0 {
            self.tail = self.tail[cursor..].to_string();
        }
    }

    pub fn committed_lines(&self) -> &[String] {
        &self.lines
    }

    pub fn tail_lines(&self) -> Vec<String> {
        textwrap::wrap(&self.tail, self.width)
            .into_iter()
            .map(|line| line.into_owned())
            .collect()
    }

    pub fn line_count(&self) -> usize {
        self.lines.len() + self.tail_lines().len()
    }
}

fn line_cut(text: &str, width: usize) -> Option<(usize, usize)> {
    let mut used = 0usize;
    let mut last_space = None;
    let mut has_text = false;
    let mut buf = [0u8; 4];

    for (index, ch) in text.char_indices() {
        let ch_width = display_width(ch.encode_utf8(&mut buf));

        if used + ch_width > width {
            if ch.is_whitespace() {
                return Some((index, skip_whitespace(text, index)));
            }

            if let Some(space) = last_space {
                return Some((space, skip_whitespace(text, space)));
            }

            let end = if index == 0 {
                index + ch.len_utf8()
            } else {
                index
            };
            return Some((end, end));
        }

        if ch.is_whitespace() {
            if has_text {
                last_space = Some(index);
            }
        } else {
            has_text = true;
        }

        used += ch_width;
    }

    None
}

fn skip_whitespace(text: &str, from: usize) -> usize {
    text[from..]
        .char_indices()
        .find(|(_, ch)| !ch.is_whitespace())
        .map(|(offset, _)| from + offset)
        .unwrap_or(text.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render_lines(cache: &WrappedMessage) -> Vec<String> {
        let mut lines = cache.committed_lines().to_vec();
        lines.extend(cache.tail_lines());
        lines
    }

    #[test]
    fn wraps_incrementally_and_with_spaces() {
        let mut cache = WrappedMessage::default();
        let mut content = String::new();

        for chunk in ["Hola ", "mundo ", "esto es ", "una prueba ", "larga"] {
            content.push_str(chunk);
            cache.sync(&content, 10);
        }

        let lines = render_lines(&cache);
        assert_eq!(lines, vec!["Hola mundo", "esto es", "una prueba", "larga"]);
    }

    #[test]
    fn empty_content_keeps_one_line() {
        let mut cache = WrappedMessage::default();
        cache.sync("", 10);
        assert_eq!(render_lines(&cache), vec![""]);
    }

    #[test]
    fn long_word_is_split() {
        let mut cache = WrappedMessage::default();
        cache.sync(&"a".repeat(25), 10);
        let lines = render_lines(&cache);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines.concat(), "a".repeat(25));
    }

    #[test]
    fn newline_creates_empty_line() {
        let mut cache = WrappedMessage::default();
        cache.sync("hola\n", 10);
        assert_eq!(render_lines(&cache), vec!["hola", ""]);
    }

    #[test]
    fn width_change_rebuilds() {
        let mut cache = WrappedMessage::default();
        cache.sync("uno dos tres", 20);
        assert_eq!(render_lines(&cache), vec!["uno dos tres"]);
        cache.sync("uno dos tres", 7);
        assert_eq!(render_lines(&cache), vec!["uno dos", "tres"]);
    }
}

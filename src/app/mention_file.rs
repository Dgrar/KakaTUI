use color_eyre::Result;
use ignore::WalkBuilder;
use std::path::Path;
use tui_textarea::TextArea;

#[derive(Debug, Clone)]
pub struct MentionEntry {
    pub path: String,
    pub is_dir: bool,
}

#[derive(Debug)]
pub struct MentionState {
    pub start_col: usize,
    pub query: String,
    pub entries: Vec<MentionEntry>,
    pub index: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub struct MentionToken {
    pub start_col: usize,
    pub query: String,
}

pub fn find_mention_token(line: &str, cursor_col: usize) -> Option<MentionToken> {
    let chars: Vec<char> = line.chars().collect();

    if cursor_col == 0 || cursor_col > chars.len() {
        return None;
    }

    if chars
        .get(cursor_col)
        .is_some_and(|c| !c.is_whitespace())
    {
        return None;
    }

    let mut start = cursor_col;
    while start > 0 && !chars[start - 1].is_whitespace() {
        start -= 1;
    }

    if chars.get(start) != Some(&'@') {
        return None;
    }

    Some(MentionToken {
        start_col: start,
        query: chars[start + 1..cursor_col].iter().collect(),
    })
}

pub fn walk(root: &Path) -> Result<Vec<(String, bool)>> {
    Ok(WalkBuilder::new(root)
        .hidden(false)
        .git_ignore(true)
        .build()
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let rel = entry.path().strip_prefix(root).ok()?;
            if rel.as_os_str().is_empty() {
                return None;
            }

            Some((
                rel.to_string_lossy().replace('\\', "/"),
                entry.file_type().is_some_and(|ft| ft.is_dir()),
            ))
        })
        .collect())
}

fn matches_query(path: &str, query: &str) -> bool {
    if query.is_empty() {
        !path.contains('/')
    } else if query.ends_with('/') {
        path.starts_with(query) && !path[query.len()..].contains('/')
    } else {
        path.contains(query)
    }
}

pub fn filter_correct(root: &Path, query: &str) -> Result<Vec<MentionEntry>> {
    let files = walk(root)?;
    let query = query.replace('\\', "/").to_lowercase();

    let mut filtered: Vec<MentionEntry> = files
        .into_iter()
        .filter(|(file_name, _)| matches_query(&file_name.to_lowercase(), &query))
        .map(|(path, is_dir)| MentionEntry { path, is_dir })
        .collect();

    filtered.sort_by_cached_key(|entry| (!entry.is_dir, entry.path.to_lowercase()));

    Ok(filtered)
}

pub fn mention_range_before_cursor(line: &str, cursor_col: usize) -> Option<(usize, usize)> {
    let chars: Vec<char> = line.chars().collect();

    if cursor_col == 0 || cursor_col > chars.len() {
        return None;
    }

    let mut token_end = cursor_col;
    let mut delete_end = cursor_col;
    if chars[cursor_col - 1].is_whitespace() {
        token_end = cursor_col - 1;
        if token_end == 0 || chars[token_end - 1].is_whitespace() {
            return None;
        }
    }

    if chars
        .get(token_end)
        .is_some_and(|c| !c.is_whitespace())
    {
        return None;
    }

    let mut start = token_end;
    while start > 0 && !chars[start - 1].is_whitespace() {
        start -= 1;
    }

    if chars.get(start) != Some(&'@') {
        return None;
    }

    Some((start, delete_end))
}

pub fn delete_mention_before_cursor(text_area: &mut TextArea<'static>) -> bool {
    let (row, cursor_col) = text_area.cursor();
    let Some(line) = text_area.lines().get(row) else {
        return false;
    };
    let Some((start, delete_end)) = mention_range_before_cursor(line, cursor_col) else {
        return false;
    };

    for _ in start..delete_end {
        text_area.delete_char();
    }

    true
}

pub fn complete_entry(
    text_area: &mut TextArea<'static>,
    start_col: usize,
    entry: &MentionEntry,
) -> bool {
    let (row, cursor_col) = text_area.cursor();
    let has_whitespace_after = text_area
        .lines()
        .get(row)
        .and_then(|line| line.chars().nth(cursor_col))
        .is_some_and(char::is_whitespace);

    let deletes = cursor_col.saturating_sub(start_col);
    for _ in 0..deletes {
        text_area.delete_char();
    }

    let suffix = if entry.is_dir {
        "/"
    } else if has_whitespace_after {
        ""
    } else {
        " "
    };

    text_area.insert_str(format!("@{}{suffix}", entry.path));
    entry.is_dir
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_mention_at_start_and_after_space() {
        assert_eq!(
            find_mention_token("@src/ma", 7),
            Some(MentionToken {
                start_col: 0,
                query: "src/ma".to_string(),
            })
        );
        assert_eq!(
            find_mention_token("mira @src/ma", 12),
            Some(MentionToken {
                start_col: 5,
                query: "src/ma".to_string(),
            })
        );
    }

    #[test]
    fn rejects_mention_inside_word_or_cursor_in_middle() {
        assert_eq!(find_mention_token("correo@dominio.com", 18), None);
        assert_eq!(find_mention_token("mira @src/ma", 8), None);
        assert_eq!(find_mention_token("mira @src/ma", 0), None);
    }

    #[test]
    fn matches_direct_children_and_recursive_queries() {
        assert!(matches_query("src", ""));
        assert!(!matches_query("src/main.rs", ""));
        assert!(matches_query("src/main.rs", "src/"));
        assert!(!matches_query("src/app/state.rs", "src/"));
        assert!(matches_query("src/app/state.rs", "state"));
        assert!(matches_query("src/app/state.rs", "app/st"));
    }

    #[test]
    fn finds_mention_range_before_cursor() {
        assert_eq!(
            mention_range_before_cursor("mira @src/main.rs", 17),
            Some((5, 17))
        );
        assert_eq!(
            mention_range_before_cursor("mira @src/main.rs ", 18),
            Some((5, 18))
        );
        assert_eq!(mention_range_before_cursor("mira @src/main.rs", 8), None);
        assert_eq!(mention_range_before_cursor("correo@dominio.com", 18), None);
        assert_eq!(mention_range_before_cursor("mira @src/main.rs  ", 19), None);
    }

    #[test]
    fn deletes_mention_as_one_character() {
        let mut text_area = TextArea::default();
        text_area.insert_str("mira @src/main.rs");
        assert!(delete_mention_before_cursor(&mut text_area));
        assert_eq!(text_area.lines()[0], "mira ");
        assert_eq!(text_area.cursor(), (0, 5));

        let mut text_area = TextArea::default();
        text_area.insert_str("mira @src/main.rs ");
        assert!(delete_mention_before_cursor(&mut text_area));
        assert_eq!(text_area.lines()[0], "mira ");
        assert_eq!(text_area.cursor(), (0, 5));
    }

    #[test]
    fn completes_file_with_space() {
        let mut text_area = TextArea::default();
        text_area.insert_str("mira @sr");
        let entry = MentionEntry {
            path: "src/main.rs".to_string(),
            is_dir: false,
        };

        let is_dir = complete_entry(&mut text_area, 5, &entry);

        assert!(!is_dir);
        assert_eq!(text_area.lines()[0], "mira @src/main.rs ");
        assert_eq!(text_area.cursor(), (0, 18));
    }

    #[test]
    fn completes_directory_with_slash() {
        let mut text_area = TextArea::default();
        text_area.insert_str("mira @sr");
        let entry = MentionEntry {
            path: "src".to_string(),
            is_dir: true,
        };

        let is_dir = complete_entry(&mut text_area, 5, &entry);

        assert!(is_dir);
        assert_eq!(text_area.lines()[0], "mira @src/");
        assert_eq!(text_area.cursor(), (0, 10));
    }
}

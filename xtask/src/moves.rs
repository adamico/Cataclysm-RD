use std::collections::BTreeMap;

struct Hunk {
    lines: Vec<(u32, Option<u32>)>,
    old_end: u32,
    new_end: u32,
}

struct FileMoves {
    new_path: Option<String>,
    hunks: Vec<Hunk>,
}

pub(crate) struct Moves {
    files: BTreeMap<String, FileMoves>,
}

impl Moves {
    pub(crate) fn none() -> Moves {
        Moves {
            files: BTreeMap::new(),
        }
    }

    pub(crate) fn of_diff(diff: &str) -> Result<Moves, String> {
        let mut files = BTreeMap::new();
        let mut old_path: Option<String> = None;
        let mut current: Option<(String, FileMoves)> = None;
        let mut cursor = (0, 0);
        for line in diff.lines() {
            if let Some(path) = line.strip_prefix("--- ") {
                if let Some((path, moves)) = current.take() {
                    files.insert(path, moves);
                }
                old_path = diff_path(path);
            } else if let Some(path) = line.strip_prefix("+++ ") {
                if let Some(old) = old_path.take() {
                    current = Some((
                        old,
                        FileMoves {
                            new_path: diff_path(path),
                            hunks: Vec::new(),
                        },
                    ));
                }
            } else if let Some(header) = line.strip_prefix("@@ ") {
                let Some((_, moves)) = current.as_mut() else {
                    continue;
                };
                cursor = hunk_start(header)
                    .ok_or_else(|| format!("could not read the diff's hunk header `{line}`"))?;
                moves.hunks.push(Hunk {
                    lines: Vec::new(),
                    old_end: cursor.0,
                    new_end: cursor.1,
                });
            } else if let Some(hunk) = current
                .as_mut()
                .and_then(|(_, moves)| moves.hunks.last_mut())
            {
                let (old, new) = cursor;
                cursor = match line.chars().next() {
                    Some(' ') => {
                        hunk.lines.push((old, Some(new)));
                        (old + 1, new + 1)
                    }
                    Some('-') => {
                        hunk.lines.push((old, None));
                        (old + 1, new)
                    }
                    Some('+') => (old, new + 1),
                    _ => cursor,
                };
                (hunk.old_end, hunk.new_end) = cursor;
            }
        }
        if let Some((path, moves)) = current {
            files.insert(path, moves);
        }
        Ok(Moves { files })
    }

    pub(crate) fn moved(&self, name: &str) -> Option<String> {
        let mut parts = name.splitn(3, ':');
        let (Some(file), Some(line), Some(rest)) = (parts.next(), parts.next(), parts.next())
        else {
            return Some(name.to_owned());
        };
        let (Ok(line), Some(moves)) = (line.parse::<u32>(), self.files.get(file)) else {
            return Some(name.to_owned());
        };
        let new_path = moves.new_path.as_deref()?;
        Some(format!("{new_path}:{}:{rest}", moves.new_line(line)?))
    }
}

impl FileMoves {
    fn new_line(&self, old: u32) -> Option<u32> {
        if let Some(&(_, new)) = self
            .hunks
            .iter()
            .flat_map(|hunk| &hunk.lines)
            .find(|(line, _)| *line == old)
        {
            return new;
        }
        let shift = self
            .hunks
            .iter()
            .rev()
            .find(|hunk| hunk.old_end <= old)
            .map_or(0, |hunk| i64::from(hunk.new_end) - i64::from(hunk.old_end));
        u32::try_from(i64::from(old) + shift).ok()
    }
}

fn diff_path(path: &str) -> Option<String> {
    let path = path.split('\t').next().unwrap_or(path);
    ["a/", "b/"]
        .iter()
        .find_map(|prefix| path.strip_prefix(prefix))
        .map(str::to_owned)
}

fn hunk_start(header: &str) -> Option<(u32, u32)> {
    let mut ranges = header.split(' ');
    let start = |range: Option<&str>, sign: char| -> Option<u32> {
        let mut parts = range?.strip_prefix(sign)?.split(',');
        let start: u32 = parts.next()?.parse().ok()?;
        let count: u32 = parts.next().map_or(Some(1), |count| count.parse().ok())?;
        Some(if count == 0 { start + 1 } else { start })
    };
    Some((start(ranges.next(), '-')?, start(ranges.next(), '+')?))
}

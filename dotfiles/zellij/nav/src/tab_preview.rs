use serde::Deserialize;
use std::collections::HashMap;
use std::fmt::Write;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

#[derive(Deserialize)]
pub struct Pane {
    pub id: u32,
    pub is_plugin: bool,
    pub is_floating: bool,
    pub is_focused: bool,
    pub is_fullscreen: bool,
    pub is_selectable: bool,
    pub is_suppressed: bool,
    pub is_collapsed: bool,
    pub title: String,
    pane_x: usize,
    pane_y: usize,
    pane_columns: usize,
    pane_rows: usize,
    pane_content_x: usize,
    pane_content_y: usize,
    pane_content_columns: usize,
    pane_content_rows: usize,
}

impl Pane {
    pub fn key(&self) -> String {
        let kind = if self.is_plugin { "plugin" } else { "terminal" };
        format!("{kind}_{}", self.id)
    }

    pub fn has_area(&self) -> bool {
        self.pane_columns > 0
            && self.pane_rows > 0
            && self.pane_x.saturating_add(self.pane_columns) <= u16::MAX as usize
            && self.pane_y.saturating_add(self.pane_rows) <= u16::MAX as usize
            && self.pane_content_x >= self.pane_x
            && self.pane_content_y >= self.pane_y
            && self
                .pane_content_x
                .saturating_add(self.pane_content_columns)
                <= self.pane_x + self.pane_columns
            && self.pane_content_y.saturating_add(self.pane_content_rows)
                <= self.pane_y + self.pane_rows
    }

    pub fn has_viewport(&self) -> bool {
        self.pane_content_rows > 0 && self.pane_content_columns > 0
    }

    pub fn area(&self) -> usize {
        self.pane_columns * self.pane_rows
    }
}

pub struct TabSnapshot {
    pub panes: Vec<Pane>,
    pub viewports: HashMap<String, Vec<String>>,
}

struct Tile<'a> {
    left: usize,
    right: usize,
    top: usize,
    bottom: usize,
    left_frame: usize,
    right_frame: usize,
    top_frame: usize,
    bottom_frame: usize,
    title: &'a str,
    selected: bool,
    viewport: Option<&'a [String]>,
    has_viewport: bool,
}

pub fn render(
    snapshot: TabSnapshot,
    label: &str,
    columns: usize,
    lines: usize,
    selected: Option<u32>,
) -> String {
    let mut output = String::from("\x1b[H\x1b[2J\x1b[1m");
    output.push_str(&styled_slice(label, 0, columns));
    output.push_str("\x1b[m\n");
    if lines <= 1 {
        return output;
    }

    let original_columns = snapshot
        .panes
        .iter()
        .map(|pane| pane.pane_x + pane.pane_columns)
        .max()
        .unwrap_or(1);
    let original_lines = snapshot
        .panes
        .iter()
        .map(|pane| pane.pane_y + pane.pane_rows)
        .max()
        .unwrap_or(1);
    let columns = columns.min(original_columns);
    let lines = (lines - 1).min(original_lines);
    let tiles: Vec<_> = snapshot
        .panes
        .iter()
        .map(|pane| {
            // Project outer pane bounds. Keep text legible by clipping each viewport in cells.
            let left = pane.pane_x * columns / original_columns;
            let top = pane.pane_y * lines / original_lines;
            let right =
                ((pane.pane_x + pane.pane_columns) * columns / original_columns).max(left + 1);
            let bottom = ((pane.pane_y + pane.pane_rows) * lines / original_lines).max(top + 1);
            let (left_frame, right_frame) = frames(
                right - left,
                pane.pane_content_x > pane.pane_x,
                pane.pane_content_x + pane.pane_content_columns < pane.pane_x + pane.pane_columns,
            );
            let (top_frame, bottom_frame) = frames(
                bottom - top,
                pane.pane_content_y > pane.pane_y,
                pane.pane_content_y + pane.pane_content_rows < pane.pane_y + pane.pane_rows,
            );
            Tile {
                left,
                right,
                top,
                bottom,
                left_frame,
                right_frame,
                top_frame,
                bottom_frame,
                title: &pane.title,
                selected: !pane.is_plugin && selected == Some(pane.id),
                viewport: snapshot.viewports.get(&pane.key()).map(Vec::as_slice),
                has_viewport: pane.has_viewport(),
            }
        })
        .collect();

    let mut owners = vec![None; columns];
    for y in 0..lines {
        owners.fill(None);
        for (index, tile) in tiles.iter().enumerate() {
            if (tile.top..tile.bottom).contains(&y) {
                owners[tile.left..tile.right].fill(Some(index));
            }
        }
        let mut x = 0;
        while x < columns {
            let owner = owners[x];
            let end = owners[x..]
                .iter()
                .position(|&next| next != owner)
                .map_or(columns, |length| x + length);
            if let Some(index) = owner {
                tiles[index].write_row(&mut output, y, x, end);
            } else {
                output.push_str(&" ".repeat(end - x));
            }
            x = end;
        }
        output.push('\n');
    }
    output
}

fn frames(size: usize, before: bool, after: bool) -> (usize, usize) {
    let before = usize::from(before && size > 2);
    let after = usize::from(after && size > before + 1);
    (before, after)
}

impl Tile<'_> {
    fn write_row(&self, output: &mut String, y: usize, start: usize, end: usize) {
        let inner_left = self.left + self.left_frame;
        let inner_right = self.right - self.right_frame;
        let mut row = String::new();
        if y < self.top + self.top_frame || y >= self.bottom - self.bottom_frame {
            let upper = y == self.top;
            if self.left_frame != 0 {
                row.push(if upper { '┌' } else { '└' });
            }
            let width = inner_right - inner_left;
            if upper && !self.title.is_empty() && width > 4 {
                let marker = if self.selected { '›' } else { '─' };
                let title = format!("{marker} {} ", self.title.escape_debug());
                let _ = write!(row, "{}{}", title, "─".repeat(width));
                row = styled_slice(&row, 0, width + self.left_frame);
            } else {
                row.push_str(&"─".repeat(width));
            }
            if self.right_frame != 0 {
                row.push(if upper { '┐' } else { '┘' });
            }
        } else {
            if self.left_frame != 0 {
                row.push('│');
            }
            let line_index = y - self.top - self.top_frame;
            let line = match self.viewport {
                Some(viewport) => viewport.get(line_index).map_or("", String::as_str),
                None if line_index == 0 && self.has_viewport => "Screen unavailable",
                None if line_index == 0 => self.title,
                None => "",
            };
            row.push_str(&styled_slice(line, 0, inner_right - inner_left));
            if self.right_frame != 0 {
                row.push('│');
            }
        }
        if start == self.left && end == self.right {
            output.push_str(&row);
        } else {
            // A floating pane can cover the middle of this row, including half of a wide glyph.
            output.push_str(&styled_slice(&row, start - self.left, end - self.left));
        }
    }
}

#[derive(Default)]
struct StyledLine {
    text: String,
    styles: Vec<(usize, String)>,
}

impl vte::Perform for StyledLine {
    fn print(&mut self, c: char) {
        if !c.is_control() {
            self.text.push(c);
        }
    }

    fn csi_dispatch(
        &mut self,
        params: &vte::Params,
        intermediates: &[u8],
        ignore: bool,
        action: char,
    ) {
        if ignore || !intermediates.is_empty() || action != 'm' {
            return;
        }
        let mut escape = String::from("\x1b[");
        for (index, group) in params.iter().enumerate() {
            if index != 0 {
                escape.push(';');
            }
            for (index, value) in group.iter().enumerate() {
                if index != 0 {
                    escape.push(':');
                }
                let _ = write!(escape, "{value}");
            }
        }
        escape.push('m');
        self.styles.push((self.text.len(), escape));
    }
}

fn styled_slice(input: &str, start: usize, end: usize) -> String {
    let mut line = StyledLine::default();
    vte::Parser::new().advance(&mut line, input.as_bytes());
    let mut output = String::new();
    let mut styles = line.styles.iter().peekable();
    let mut column = 0;
    let mut written = start;
    for (byte, text) in line.text.grapheme_indices(true) {
        let width = text.width();
        if column + width > end {
            break;
        }
        if column >= start && width > 0 {
            output.push_str(&" ".repeat(column - written));
            while let Some((_, escape)) = styles.next_if(|(offset, _)| *offset <= byte) {
                output.push_str(escape);
            }
            output.push_str(text);
            written = column + width;
        }
        column += width;
    }
    if !line.styles.is_empty() {
        output.push_str("\x1b[m");
    }
    output.push_str(&" ".repeat(end - written));
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crops_terminal_cells_and_replays_only_style_at_a_clipped_edge() {
        let line = "\x1b]52;c;payload\x07\x1b[2J\x1b[31m한A👩‍💻B";
        assert_eq!(styled_slice(line, 1, 5), " \x1b[31mA👩‍💻\x1b[m");
        assert_eq!(styled_slice("e\u{301}한", 0, 2), "e\u{301} ");
    }

    #[test]
    fn renders_split_viewport_contents_in_the_same_row() {
        let pane = |id, x| {
            serde_json::from_value::<Pane>(serde_json::json!({
                "id": id, "is_plugin": false, "is_floating": false, "is_focused": false,
                "is_selectable": true, "is_fullscreen": false,
                "is_suppressed": false, "is_collapsed": false, "title": "shell",
                "pane_x": x, "pane_y": 0, "pane_columns": 20, "pane_rows": 4,
                "pane_content_x": x, "pane_content_y": 0, "pane_content_columns": 19,
                "pane_content_rows": 4,
            }))
            .unwrap()
        };
        let snapshot = TabSnapshot {
            panes: vec![pane(1, 0), pane(2, 20)],
            viewports: HashMap::from([
                ("terminal_1".into(), vec!["LEFT".into()]),
                ("terminal_2".into(), vec!["RIGHT".into()]),
            ]),
        };
        let screen = render(snapshot, "work", 24, 3, None);
        assert!(screen.contains("LEFT       │RIGHT"));
        assert_eq!(screen.lines().count(), 3);
    }
}

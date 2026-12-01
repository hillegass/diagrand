//! `sketch`: a canvas drawn roughly in characters.
//!
//! Enough to see the arrangement without paying for a picture: each shape
//! is a box with its number and its text, each line a run of strokes with
//! an arrowhead, on a grid whose edges say where on the canvas it is.
//! Nothing is to scale beyond the grid, and outlines are all boxes.

use std::fmt::Write as _;
use std::path::Path;

use diagrand_geom::{Frame, route};
use diagrand_model::{Canvas, Graphic, GraphicKind, Rect};
use diagrand_text::rtf::plain_text;

use crate::text::{is_plain, number};
use crate::{Failure, canvas_heading, choose_canvas, display_name, open_document};

/// The fewest and the most columns a sketch may have.
const COLUMNS: (usize, usize) = (20, 400);

/// The most rows. A canvas taller than this for its width is drawn
/// narrower.
const ROWS: usize = 200;

/// The fewest points a column stands for.
const FINEST: f64 = 5.0;

/// How much taller a character cell is than it is wide.
const CELL: f64 = 2.0;

/// What is in one cell of the grid.
#[derive(Clone, Copy, PartialEq)]
enum Cell {
    Blank,
    /// The inside of a shape: blank, but in front of what is behind it.
    Inside,
    /// Part of a line, with the line's number and whether it runs across.
    Line(char, i64),
    /// The edge of a shape, or text. Lines stop at these.
    Solid(char),
    /// The second half of a character two cells wide.
    Taken,
}

struct Grid {
    cells: Vec<Vec<Cell>>,
    /// The canvas point at the middle of the top left cell.
    origin: (f64, f64),
    /// Cells to a point, across and down.
    scale: (f64, f64),
}

impl Grid {
    fn columns(&self) -> usize {
        self.cells.first().map_or(0, Vec::len)
    }

    fn rows(&self) -> usize {
        self.cells.len()
    }

    /// The cell a canvas point is in. It may be off the grid.
    fn cell(&self, x: f64, y: f64) -> (i64, i64) {
        (
            ((x - self.origin.0) * self.scale.0).round() as i64,
            ((y - self.origin.1) * self.scale.1).round() as i64,
        )
    }

    fn get(&self, column: i64, row: i64) -> Option<Cell> {
        let row = self.cells.get(usize::try_from(row).ok()?)?;
        row.get(usize::try_from(column).ok()?).copied()
    }

    fn put(&mut self, column: i64, row: i64, cell: Cell) {
        if let (Ok(column), Ok(row)) = (usize::try_from(column), usize::try_from(row))
            && let Some(place) = self.cells.get_mut(row).and_then(|row| row.get_mut(column))
        {
            *place = cell;
        }
    }

    /// Writes text along a row from a column, over whatever `may` allows.
    /// A character two cells wide takes two.
    fn write(&mut self, column: i64, row: i64, text: &str, may: impl Fn(Cell) -> bool) {
        let mut at = column;
        for c in text.chars() {
            let wide = is_wide(c);
            let room = |grid: &Self, column: i64| grid.get(column, row).is_some_and(&may);
            if !room(self, at) || (wide && !room(self, at + 1)) {
                at += if wide { 2 } else { 1 };
                continue;
            }
            self.put(at, row, Cell::Solid(c));
            if wide {
                self.put(at + 1, row, Cell::Taken);
            }
            at += if wide { 2 } else { 1 };
        }
    }
}

/// Whether a character takes two cells in a terminal: Chinese, Japanese and
/// Korean writing, and the full-width forms.
fn is_wide(c: char) -> bool {
    matches!(
        u32::from(c),
        0x1100..=0x115F
            | 0x2E80..=0xA4CF
            | 0xAC00..=0xD7A3
            | 0xF900..=0xFAFF
            | 0xFE30..=0xFE4F
            | 0xFF00..=0xFF60
            | 0xFFE0..=0xFFE6
            | 0x1F300..=0x1FAFF
            | 0x20000..=0x3FFFD
    )
}

fn width_of(text: &str) -> usize {
    text.chars().map(|c| if is_wide(c) { 2 } else { 1 }).sum()
}

/// Text from the document made fit to stand in a drawing: on one line, and
/// with nothing in it that would act on a terminal or disguise what is
/// around it.
fn tame(text: &str) -> String {
    let mut out = String::new();
    for word in text.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        for c in word.chars() {
            let mut buffer = [0; 4];
            out.push(if is_plain(c.encode_utf8(&mut buffer)) {
                c
            } else {
                '?'
            });
        }
    }
    out
}

/// Cuts text to a width in cells, with a mark where it was cut.
fn fitted(text: &str, width: usize) -> String {
    if width_of(text) <= width {
        return text.to_owned();
    }
    let mut out = String::new();
    let mut used = 0;
    for c in text.chars() {
        let takes = if is_wide(c) { 2 } else { 1 };
        if used + takes + 1 > width {
            break;
        }
        out.push(c);
        used += takes;
    }
    let mut out = out.trim_end().to_owned();
    if width > 0 {
        out.push('…');
    }
    out
}

/// Breaks text into lines no wider than `width` cells, at spaces where it
/// can. No more than `most` lines: the last is cut if there is more.
fn wrapped(text: &str, width: usize, most: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    if width == 0 || most == 0 {
        return lines;
    }
    let mut rest: Vec<&str> = text.split(' ').filter(|word| !word.is_empty()).collect();
    rest.reverse();
    let mut line = String::new();
    while let Some(word) = rest.pop() {
        let space = usize::from(!line.is_empty());
        if width_of(&line) + space + width_of(word) <= width {
            if space == 1 {
                line.push(' ');
            }
            line.push_str(word);
            continue;
        }
        if lines.len() + 1 == most {
            // No more lines: what is left goes on this one, cut.
            let mut all = line;
            for word in std::iter::once(word).chain(rest.iter().rev().copied()) {
                if !all.is_empty() {
                    all.push(' ');
                }
                all.push_str(word);
            }
            lines.push(fitted(&all, width));
            return lines;
        }
        if line.is_empty() {
            // One word wider than the line: it is cut.
            lines.push(fitted(word, width));
        } else {
            lines.push(std::mem::take(&mut line));
            rest.push(word);
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

fn is_label(graphic: &Graphic) -> bool {
    graphic
        .as_shape()
        .is_some_and(|shape| shape.label_of.is_some())
}

/// Draws a shape: a box with its number in its top edge and its text
/// inside, or on one row where there is no room for a box.
fn draw_shape(grid: &mut Grid, graphic: &Graphic, extent: &Rect) {
    let Some(shape) = graphic.as_shape() else {
        return;
    };
    let (left, top) = grid.cell(extent.x, extent.y);
    let (right, bottom) = grid.cell(extent.max_x(), extent.max_y());
    let text = tame(
        &shape
            .text
            .rtf
            .as_deref()
            .map(plain_text)
            .unwrap_or_default(),
    );
    let tag = format!("#{}", graphic.id);
    let style = &graphic.style;
    let edged = style.stroke.draws || style.fill.draws;
    let anywhere = |_: Cell| true;

    // Text with no box round it: the words alone, where they are.
    if !edged {
        let width = usize::try_from(right - left + 1).unwrap_or(0);
        let rows = usize::try_from(bottom - top + 1).unwrap_or(0).max(1);
        let lines = wrapped(&format!("{tag} {text}"), width.max(tag.len()), rows);
        let first = top + (bottom - top + 1 - lines.len() as i64).max(0) / 2;
        for (index, line) in lines.iter().enumerate() {
            grid.write(left, first + index as i64, line, anywhere);
        }
        return;
    }

    // Too flat for a box: one row, in brackets.
    if bottom - top < 2 {
        let row = (top + bottom) / 2;
        let width = usize::try_from(right - left - 1).unwrap_or(0);
        for column in left..=right {
            grid.put(column, row, Cell::Inside);
        }
        grid.put(left, row, Cell::Solid('['));
        grid.put(right, row, Cell::Solid(']'));
        let inside = if text.is_empty() {
            tag
        } else {
            format!("{tag} {text}")
        };
        grid.write(left + 1, row, &fitted(&inside, width), anywhere);
        return;
    }

    let round = shape.shape != "Rectangle";
    let corners = if round {
        ['╭', '╮', '╰', '╯']
    } else {
        ['┌', '┐', '└', '┘']
    };
    for row in top..=bottom {
        for column in left..=right {
            let edge_row = row == top || row == bottom;
            let edge_column = column == left || column == right;
            let cell = match (edge_row, edge_column) {
                (true, true) => {
                    let corner = usize::from(row == bottom) * 2 + usize::from(column == right);
                    Cell::Solid(corners[corner])
                }
                (true, false) => Cell::Solid('─'),
                (false, true) => Cell::Solid('│'),
                // A shape with no fill shows what is behind it.
                (false, false) if !style.fill.draws => continue,
                (false, false) => Cell::Inside,
            };
            grid.put(column, row, cell);
        }
    }
    let inner = usize::try_from(right - left - 1).unwrap_or(0);
    if tag.len() <= inner {
        grid.write(left + 1, top, &tag, anywhere);
    }
    let rows = usize::try_from(bottom - top - 1).unwrap_or(0);
    let lines = wrapped(&text, inner, rows);
    let first = top + 1 + (rows as i64 - lines.len() as i64) / 2;
    for (index, line) in lines.iter().enumerate() {
        let indent = (inner as i64 - width_of(line) as i64) / 2;
        grid.write(left + 1 + indent, first + index as i64, line, anywhere);
    }
}

/// Draws a line: strokes along what shows of it, and an arrowhead at an end
/// that has one. It goes over what is blank and over other lines, and stops
/// at the edges of shapes.
fn draw_line(grid: &mut Grid, graphic: &Graphic, canvas: &Canvas) {
    let Some(routed) = route(graphic, canvas) else {
        return;
    };
    // The cells it passes through, in order.
    let mut cells: Vec<(i64, i64)> = Vec::new();
    let mut last = None;
    kurbo::flatten(&routed.path, 0.25, |element| {
        let point = match element {
            kurbo::PathEl::MoveTo(point) => {
                last = Some(point);
                return;
            }
            kurbo::PathEl::LineTo(point) => point,
            _ => return,
        };
        let Some(from) = last.replace(point) else {
            return;
        };
        let (a, b) = (grid.cell(from.x, from.y), grid.cell(point.x, point.y));
        let steps = (b.0 - a.0).abs().max((b.1 - a.1).abs()).max(1);
        for step in 0..=steps {
            let along = step as f64 / steps as f64;
            let cell = (
                (a.0 as f64 + (b.0 - a.0) as f64 * along).round() as i64,
                (a.1 as f64 + (b.1 - a.1) as f64 * along).round() as i64,
            );
            if cells.last() != Some(&cell) {
                cells.push(cell);
            }
        }
    });
    if cells.is_empty() {
        return;
    }
    let free = |grid: &Grid, cell: (i64, i64)| {
        matches!(
            grid.get(cell.0, cell.1),
            Some(Cell::Blank | Cell::Inside | Cell::Line(..))
        )
    };
    let stroke_between = |a: (i64, i64), b: (i64, i64)| match (b.0 - a.0, b.1 - a.1) {
        (_, 0) => '─',
        (0, _) => '│',
        (across, down) if (across > 0) == (down > 0) => '╲',
        _ => '╱',
    };
    for (index, cell) in cells.iter().enumerate() {
        if !free(grid, *cell) {
            continue;
        }
        let before = index.checked_sub(1).map(|index| cells[index]);
        let after = cells.get(index + 1).copied();
        let stroke = match (before, after) {
            (Some(before), Some(after)) => {
                let (arriving, leaving) =
                    (stroke_between(before, *cell), stroke_between(*cell, after));
                // A square corner is marked; any other turn is drawn as
                // the line goes on.
                match (arriving, leaving) {
                    ('─', '│') | ('│', '─') => '+',
                    _ => leaving,
                }
            }
            (Some(other), None) | (None, Some(other)) => stroke_between(other, *cell),
            (None, None) => '─',
        };
        let stroke = match grid.get(cell.0, cell.1) {
            // Where two lines cross.
            Some(Cell::Line(other, line))
                if line != graphic.id && other != stroke && stroke != '+' =>
            {
                '┼'
            }
            _ => stroke,
        };
        grid.put(cell.0, cell.1, Cell::Line(stroke, graphic.id));
    }
    // An arrowhead goes on the last cell of the line that is its own.
    let stroke = &graphic.style.stroke;
    let ends = [
        (stroke.head_arrow.is_some(), true),
        (stroke.tail_arrow.is_some(), false),
    ];
    for (has, at_head) in ends {
        if !has || cells.len() < 2 {
            continue;
        }
        let order: Vec<(i64, i64)> = if at_head {
            cells.iter().rev().copied().collect()
        } else {
            cells.clone()
        };
        let Some(place) = order.iter().position(|cell| {
            grid.get(cell.0, cell.1) == Some(Cell::Line('─', graphic.id))
                || matches!(grid.get(cell.0, cell.1), Some(Cell::Line(_, id)) if id == graphic.id)
        }) else {
            continue;
        };
        let tip = order[place];
        // Which way it points: from the cell before it along the line.
        let from = order.get(place + 1).copied().unwrap_or(tip);
        let (across, down) = (tip.0 - from.0, tip.1 - from.1);
        let head = if across.abs() >= down.abs() && across != 0 {
            if across > 0 { '▶' } else { '◀' }
        } else if down > 0 {
            '▼'
        } else if down < 0 {
            '▲'
        } else {
            continue;
        };
        grid.put(tip.0, tip.1, Cell::Line(head, graphic.id));
    }
}

/// Draws a label: its text, centred where it is drawn, over its line.
fn draw_label(grid: &mut Grid, graphic: &Graphic, canvas: &Canvas) {
    let Some(shape) = graphic.as_shape() else {
        return;
    };
    let Some(label) = shape.label_of.as_ref() else {
        return;
    };
    let text = tame(
        &shape
            .text
            .rtf
            .as_deref()
            .map(plain_text)
            .unwrap_or_default(),
    );
    if text.is_empty() {
        return;
    }
    // Where the document says, if it also says where the line runs;
    // otherwise where the line carries it.
    let line = canvas.find(label.line);
    let believed = line
        .and_then(Graphic::as_line)
        .is_some_and(|line| line.stored_path.is_some());
    let carried = line
        .and_then(|line| route(line, canvas))
        .and_then(|routed| routed.label_center(label.position, label.offset));
    let center = match carried {
        Some(carried) if !believed => carried,
        _ => shape.bounds.center(),
    };
    let (column, row) = grid.cell(center.x, center.y);
    let start = column - width_of(&text) as i64 / 2;
    grid.write(start, row, &text, |cell| {
        matches!(cell, Cell::Blank | Cell::Inside | Cell::Line(..))
    });
}

/// `sketch`: one canvas, in characters.
pub(crate) fn run(
    file: &Path,
    canvas: Option<&str>,
    columns: usize,
    out: &mut String,
) -> Result<(), Failure> {
    if columns < COLUMNS.0 || columns > COLUMNS.1 {
        return Err(
            Failure::new(format!("a sketch cannot be {columns} columns wide")).hint(format!(
                "give --cols a number from {} to {}",
                COLUMNS.0, COLUMNS.1
            )),
        );
    }
    let (_, loaded) = open_document(file)?;
    let index = choose_canvas(&loaded.document, canvas)?;
    let canvas = &loaded.document.canvases[index];
    writeln!(
        out,
        "{} — {}",
        display_name(file),
        canvas_heading(index, canvas)
    )?;

    // What shows, back to front, and the room it takes.
    let mut drawn: Vec<&Graphic> = Vec::new();
    for layer in canvas.layers.iter().rev().filter(|layer| layer.visible) {
        for top in &layer.graphics {
            top.walk(0, &mut |graphic: &Graphic, _| {
                if matches!(graphic.kind, GraphicKind::Shape(_) | GraphicKind::Line(_)) {
                    drawn.push(graphic);
                }
            });
        }
    }
    let mut extent: Option<Rect> = None;
    for graphic in &drawn {
        let Some(bounds) = Frame::of(graphic).map(|frame| frame.extent()) else {
            continue;
        };
        extent = Some(match extent {
            None => bounds,
            Some(so_far) => {
                let x = so_far.x.min(bounds.x);
                let y = so_far.y.min(bounds.y);
                Rect::new(
                    x,
                    y,
                    so_far.max_x().max(bounds.max_x()) - x,
                    so_far.max_y().max(bounds.max_y()) - y,
                )
            }
        });
    }
    let Some(extent) = extent.filter(|extent| {
        extent.x.is_finite()
            && extent.y.is_finite()
            && extent.width.is_finite()
            && extent.height.is_finite()
    }) else {
        writeln!(out, "nothing on this canvas shows")?;
        return Ok(());
    };

    // As wide as asked, unless that would make it too tall.
    let width = extent.width.max(1.0);
    let height = extent.height.max(1.0);
    // And no bigger than it need be: a small diagram is not blown up to
    // fill the width.
    let mut across = ((columns - 1) as f64 / width).min(1.0 / FINEST);
    let most_rows = (ROWS - 1) as f64;
    if height * across / CELL > most_rows {
        across = most_rows * CELL / height;
    }
    let down = across / CELL;
    let grid_columns = (width * across).round() as usize + 1;
    let grid_rows = (height * down).round() as usize + 1;
    let mut grid = Grid {
        cells: vec![vec![Cell::Blank; grid_columns]; grid_rows],
        origin: (extent.x, extent.y),
        scale: (across, down),
    };
    for graphic in &drawn {
        match &graphic.kind {
            GraphicKind::Shape(_) if is_label(graphic) => {}
            GraphicKind::Shape(_) => {
                if let Some(frame) = Frame::of(graphic) {
                    draw_shape(&mut grid, graphic, &frame.extent());
                }
            }
            GraphicKind::Line(_) => draw_line(&mut grid, graphic, canvas),
            _ => {}
        }
    }
    // Labels last: they are read, and lines are only followed.
    for graphic in drawn.iter().filter(|graphic| is_label(graphic)) {
        draw_label(&mut grid, graphic, canvas);
    }

    writeln!(
        out,
        "a rough drawing, {} columns by {} rows: a column is {} pt and a row {} pt; the numbers \
         round the edge are x and y on the canvas",
        grid.columns(),
        grid.rows(),
        number(1.0 / across),
        number(1.0 / down)
    )?;
    // The rule along the top: x every ten columns.
    const GUTTER: usize = 7;
    const EVERY: usize = 10;
    let mut rule = " ".repeat(GUTTER + 1);
    let mut ticks = " ".repeat(GUTTER);
    ticks.push('┌');
    for column in 0..grid.columns() {
        if column % EVERY == 0 {
            let x = number((extent.x + column as f64 / across).round());
            while rule.chars().count() < GUTTER + 1 + column {
                rule.push(' ');
            }
            if rule.chars().count() == GUTTER + 1 + column {
                rule.push_str(&x);
            }
            ticks.push('┬');
        } else {
            ticks.push('─');
        }
    }
    writeln!(out, "{}", rule.trim_end())?;
    writeln!(out, "{ticks}")?;
    for (row, cells) in grid.cells.iter().enumerate() {
        // y every five rows, down the side.
        let mut line = if row % 5 == 0 {
            let y = number((extent.y + row as f64 / down).round());
            format!("{y:>width$} ┤", width = GUTTER - 1)
        } else {
            format!("{}│", " ".repeat(GUTTER))
        };
        for cell in cells {
            match cell {
                Cell::Blank | Cell::Inside => line.push(' '),
                Cell::Line(c, _) | Cell::Solid(c) => line.push(*c),
                Cell::Taken => {}
            }
        }
        writeln!(out, "{}", line.trim_end())?;
    }
    writeln!(
        out,
        "each shape has its #ID in its top edge; diagrand describe says the rest"
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_broken_at_spaces_and_cut_where_it_must_be() {
        assert_eq!(wrapped("Save record", 12, 2), ["Save record"]);
        assert_eq!(wrapped("Save record", 6, 2), ["Save", "record"]);
        assert_eq!(
            wrapped("Save the record now", 8, 2),
            ["Save the", "record…"]
        );
        assert_eq!(wrapped("Incomprehensible", 6, 3), ["Incom…"]);
        assert_eq!(wrapped("anything", 0, 3), Vec::<String>::new());
        assert_eq!(wrapped("anything", 5, 0), Vec::<String>::new());
        assert_eq!(wrapped("", 5, 2), Vec::<String>::new());
        assert_eq!(fitted("Start", 5), "Start");
        assert_eq!(fitted("Starting", 5), "Star…");
    }

    #[test]
    fn text_from_a_document_is_made_fit_for_a_drawing() {
        assert_eq!(tame("two\nlines\tand  spaces"), "two lines and spaces");
        assert_eq!(tame("a\u{1b}[2Jb\u{202e}c"), "a?[2Jb?c");
        // Characters two cells wide are counted as two.
        assert_eq!(width_of("トピック"), 8);
        assert_eq!(fitted("トピック", 5), "トピ…");
    }
}

//! What the window of the terminal looks like. Only rows that changed get drawn
//! again, because it scrolls a lot.

use super::lines::{Lines, REST};
use alloc::string::String;
use alloc::vec::Vec;
use core::ops::RangeInclusive;
use uno::drawing::{Area, Canvas, mix};
use uno::text::{self, Style};
use uno::widgets::Ui;

pub const PADDING: i32 = 14;
/// Characters that fill a part of their place.
const BLOCKS: [char; 3] = ['▀', '▄', '█'];

/// The width of a character and the height of a row.
pub fn cell() -> (i32, i32) {
    let (width, height) = text::cell(Style::CODE);
    (width.max(1), height.max(1))
}

pub fn columns(window: Area) -> usize {
    ((window.width - 2 * PADDING) / cell().0).max(1) as usize
}

pub fn rows(window: Area) -> usize {
    ((window.height - 2 * PADDING) / cell().1).max(1) as usize
}

pub fn row_at(window: Area, y: i32) -> usize {
    let row = (y.saturating_sub(PADDING) / cell().1).max(0) as usize;
    row.min(rows(window) - 1)
}

/// A bit darker than the header of the window.
fn background(ui: &Ui) -> u32 {
    if ui.scheme.is_dark {
        mix(ui.scheme.surface, 0, 80)
    } else {
        ui.scheme.container_low
    }
}

/// What one row of the window looks like.
#[derive(Clone, PartialEq, Eq, Default)]
struct Row {
    text: String,
    is_marked: bool,
    cursor: Option<usize>,
}

/// What is in the window now.
#[derive(Default)]
pub struct Shown {
    rows: Vec<Row>,
}

impl Shown {
    /// The next `draw` draws everything.
    pub fn forget(&mut self) {
        self.rows.clear();
    }

    /// Draws what is different from before into a picture that keeps the rest,
    /// and returns the part that changed.
    pub fn draw(
        &mut self,
        canvas: &mut Canvas,
        ui: &Ui,
        lines: &mut Lines,
        marked: Option<RangeInclusive<usize>>,
        has_cursor: bool,
    ) -> Area {
        let window = canvas.area();
        let (columns, count) = (columns(window), rows(window));
        let visible = lines.visible(columns, count);
        let visible: Vec<Vec<char>> = visible.iter().map(|row| row.to_vec()).collect();
        let visible: Vec<&[char]> = visible.iter().map(Vec::as_slice).collect();
        let cursor = lines.cursor(&visible, columns);
        // Someone who has gone up does not see where the typing happens.
        let has_cursor = has_cursor && lines.scrolled == 0;

        let is_new = self.rows.len() != count;
        let mut changed = Area::default();
        if is_new {
            canvas.fill(window, background(ui));
            changed = window;
            self.rows.clear();
            self.rows.resize(count, Row::default());
        }
        for (number, shown) in self.rows.iter_mut().enumerate() {
            let characters = visible.get(number).copied().unwrap_or(&[]);
            let row = Row {
                text: characters.iter().collect(),
                is_marked: marked.as_ref().is_some_and(|m| m.contains(&number)),
                cursor: (has_cursor && number == cursor.0).then_some(cursor.1),
            };
            if *shown == row && !is_new {
                continue;
            }
            let y = PADDING + number as i32 * cell().1;
            let area = Area::new(0, y, window.width, cell().1);
            draw_row(canvas, ui, area, &row);
            changed = changed.around(&area);
            *shown = row;
        }
        changed
    }
}

fn draw_row(canvas: &mut Canvas, ui: &Ui, area: Area, row: &Row) {
    let scheme = &ui.scheme;
    let (width, height) = cell();
    let clip = canvas.clip;
    canvas.clip = clip.overlap(&area);
    canvas.fill(area, background(ui));
    let mut color = scheme.on_surface;
    if row.is_marked {
        let mark = Area::new(PADDING - 6, area.y, area.width - 2 * PADDING + 12, height);
        canvas.fill(mark, scheme.primary_container);
        color = scheme.on_primary_container;
    }
    if row.text.contains(BLOCKS) {
        // No font has these the way they should be, without any gaps.
        for (column, block) in row.text.chars().enumerate() {
            let (top, bottom) = match block {
                '▀' => (0, height / 2),
                '▄' => (height / 2, height),
                '█' => (0, height),
                _ => continue,
            };
            let x = PADDING + column as i32 * width;
            canvas.fill(Area::new(x, area.y + top, width, bottom - top), color);
        }
    }
    let shown = row.text.replace(REST, "").replace(BLOCKS, " ");
    canvas.write(PADDING, area.y, Style::CODE, &shown, color);
    if let Some(column) = row.cursor {
        // Some characters take more room than others.
        let before = row.text.chars().take(column).filter(|&c| c != REST);
        let x = PADDING + text::cursor(Style::CODE, &shown, before.count());
        let cursor = Area::new(x, area.y + 1, 2, height - 2);
        canvas.round(cursor, 1, scheme.primary, 256);
    }
    canvas.clip = clip;
}

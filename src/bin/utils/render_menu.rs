use embedded_graphics::{
    geometry::Point,
    mono_font::{MonoTextStyle, ascii::FONT_6X10},
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{PrimitiveStyleBuilder, Rectangle},
    text::Text,
};

use crate::game::GameManifest;

const BG: Rgb565 = Rgb565::new(2, 4, 8);
const VISIBLE_ROWS: usize = 3;
const LIST_X: i32 = 62;
const LIST_WIDTH: u32 = 196;
const ROW_HEIGHT: u32 = 30;
const FIRST_ROW_Y: i32 = 78;
const ROW_STEP_Y: i32 = 42;

fn calc_scroll_offset(total: usize, selected: usize) -> usize {
    if total <= VISIBLE_ROWS {
        return 0;
    }
    let clamped_selected = selected.min(total - 1);
    let max_offset = total - VISIBLE_ROWS;
    let half_window = VISIBLE_ROWS / 2;

    clamped_selected.saturating_sub(half_window).min(max_offset)
}

pub fn init_menu<D>(
    display: &mut D,
    entries: &[GameManifest],
    selected: usize,
    network_status: &str,
) where
    D: DrawTarget<Color = Rgb565>,
{
    let _ = display.clear(BG);

    let title_style = MonoTextStyle::new(&FONT_6X10, Rgb565::CYAN);
    let normal_style = MonoTextStyle::new(&FONT_6X10, Rgb565::WHITE);
    let hint_style = MonoTextStyle::new(&FONT_6X10, Rgb565::new(18, 42, 24));

    let _ = Text::new("RUST CONSOLE", Point::new(110, 30), title_style).draw(display);
    let _ = Text::new("GAMES", Point::new(146, 48), normal_style).draw(display);

    let _ = Text::new("UP/DOWN: move", Point::new(12, 200), hint_style).draw(display);
    let _ = Text::new("SELECT: open", Point::new(12, 214), hint_style).draw(display);

    draw_menu_entry(display, entries, selected, network_status);
}

pub fn draw_menu_entry<D>(
    display: &mut D,
    entries: &[GameManifest],
    selected: usize,
    network_status: &str,
) where
    D: DrawTarget<Color = Rgb565>,
{
    let title_style = MonoTextStyle::new(&FONT_6X10, Rgb565::CYAN);
    let normal_style = MonoTextStyle::new(&FONT_6X10, Rgb565::WHITE);
    let list_bg_style = PrimitiveStyleBuilder::new().fill_color(BG).build();

    // Очищаем только область списка (от 1-й карточки до конца 3-й), не трогая подсказки снизу
    let list_top = FIRST_ROW_Y - 18;
    let list_bottom = FIRST_ROW_Y + (VISIBLE_ROWS as i32 - 1) * ROW_STEP_Y + 12;
    let list_height = (list_bottom - list_top) as u32;
    let _ = Rectangle::new(
        Point::new(LIST_X, list_top),
        Size::new(LIST_WIDTH, list_height),
    )
    .into_styled(list_bg_style)
    .draw(display);

    let scroll_offset = calc_scroll_offset(entries.len(), selected);

    for (row, (index, entry)) in entries
        .iter()
        .enumerate()
        .skip(scroll_offset)
        .take(VISIBLE_ROWS)
        .enumerate()
    {
        let y = FIRST_ROW_Y + row as i32 * ROW_STEP_Y;
        let selected_row = index == selected;

        let fill = if selected_row {
            Rgb565::new(5, 35, 24)
        } else {
            Rgb565::new(5, 12, 18)
        };
        let stroke = if selected_row {
            Rgb565::CYAN
        } else {
            Rgb565::new(12, 26, 30)
        };

        let primitive_style = PrimitiveStyleBuilder::new()
            .fill_color(fill)
            .stroke_color(stroke)
            .stroke_width(1)
            .build();
        let _ = Rectangle::new(
            Point::new(LIST_X, y - 18),
            Size::new(LIST_WIDTH, ROW_HEIGHT),
        )
        .into_styled(primitive_style)
        .draw(display);

        let text_style = if selected_row {
            title_style
        } else {
            normal_style
        };
        if selected_row {
            let _ = Text::new(">", Point::new(92, y), text_style).draw(display);
        }
        let _ = Text::new(entry.title.as_str(), Point::new(104, y), text_style).draw(display);
    }

    let mut network = heapless::String::<28>::new();
    let _ = core::fmt::Write::write_fmt(&mut network, format_args!("Network: {}", network_status));
    let _ = Text::new(network.as_str(), Point::new(12, 234), normal_style).draw(display);
}

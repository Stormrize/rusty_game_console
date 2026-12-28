//! Minesweeper as a `wasm32-unknown-unknown` game module (320x240).
//!
//! Only cells whose appearance changed are repainted.

#![no_std]

use console_api::{Button, Color, Control, Game, Input, draw_text, fill_rect, stroke_rect};

const BG: Color = 0x1088;
const HIDDEN: Color = 0x6499;
const OPENED: Color = 0x212D;
const RED: Color = 0xF968;
const YELLOW: Color = 0xFFE0;
const CYAN: Color = 0x07FF;
const WHITE: Color = 0xFFFF;
const HINT: Color = 0x849A;

const W: usize = 12;
const H: usize = 10;
const N: usize = W * H;
const MINES: usize = 15;
const CELL: i32 = 20;
const OX: i32 = 8;
const OY: i32 = 30;
const PANEL_X: i32 = 254;

// Cell bits
const MINE: u8 = 1;
const OPEN: u8 = 2;
const FLAG: u8 = 4;

// Look of a cell on screen (0..=8 is an opened cell with that number)
const V_HIDDEN: u8 = 9;
const V_FLAG: u8 = 10;
const V_MINE: u8 = 11;
const V_CURSOR: u8 = 0x80;
const V_NONE: u8 = 0xFF;

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Ready,
    Playing,
    Won,
    Lost,
}

struct Mines {
    cells: [u8; N],
    cursor: (usize, usize),
    state: State,
    seed: u32,
    last_dir: (i32, i32),
    repeat: u8,

    // What is currently on the screen
    needs_init: bool,
    drawn: [u8; N],
    drawn_left: Option<usize>,
    drawn_state: Option<State>,
}

impl Mines {
    const fn new() -> Self {
        Self {
            cells: [0; N],
            cursor: (W / 2, H / 2),
            state: State::Ready,
            seed: 0x51A7_2026,
            last_dir: (0, 0),
            repeat: 0,
            needs_init: true,
            drawn: [V_NONE; N],
            drawn_left: None,
            drawn_state: None,
        }
    }

    fn reset(&mut self) {
        let seed = self.seed;
        *self = Self::new();
        self.seed = seed;
    }

    /// Mines are placed on the first move, never around the opened cell.
    fn place_mines(&mut self, safe: usize) {
        let mut placed = 0;
        while placed < MINES {
            self.seed = self
                .seed
                .wrapping_mul(1_664_525)
                .wrapping_add(1_013_904_223);
            let j = (self.seed >> 16) as usize % N;
            let near = (j % W).abs_diff(safe % W) <= 1 && (j / W).abs_diff(safe / W) <= 1;
            if !near && self.cells[j] & MINE == 0 {
                self.cells[j] |= MINE;
                placed += 1;
            }
        }
    }

    fn count(&self, i: usize) -> u8 {
        let mut n = 0;
        for_neighbors(i, |j| n += self.cells[j] & MINE);
        n
    }

    fn open(&mut self, start: usize) {
        if self.cells[start] & (OPEN | FLAG) != 0 {
            return;
        }
        if self.state == State::Ready {
            self.place_mines(start);
            self.state = State::Playing;
        }
        if self.cells[start] & MINE != 0 {
            self.state = State::Lost;
            return;
        }

        // Flood fill without recursion: each cell is pushed at most once.
        let mut stack = [0u8; N];
        let mut len = 1;
        stack[0] = start as u8;
        self.cells[start] |= OPEN;
        while len > 0 {
            len -= 1;
            let i = stack[len] as usize;
            if self.count(i) != 0 {
                continue;
            }
            for_neighbors(i, |j| {
                if self.cells[j] & (OPEN | FLAG | MINE) == 0 {
                    self.cells[j] |= OPEN;
                    stack[len] = j as u8;
                    len += 1;
                }
            });
        }

        if self.cells.iter().all(|&c| c & (MINE | OPEN) != 0) {
            self.state = State::Won;
        }
    }

    fn look(&self, i: usize) -> u8 {
        let c = self.cells[i];
        if c & FLAG != 0 {
            V_FLAG
        } else if self.state == State::Lost && c & MINE != 0 {
            V_MINE
        } else if c & OPEN != 0 {
            self.count(i)
        } else {
            V_HIDDEN
        }
    }

    fn move_cursor(&mut self, input: &Input) {
        const DEAD: i32 = 1000;
        let axis = |v: i32, neg: bool, pos: bool| -> i32 {
            if neg || v < -DEAD {
                -1
            } else if pos || v > DEAD {
                1
            } else {
                0
            }
        };
        let dir = (
            axis(
                input.joy_x - console_api::JOY_CENTER,
                input.held(Button::Left),
                input.held(Button::Right),
            ),
            axis(
                input.joy_y - console_api::JOY_CENTER,
                input.held(Button::Up),
                input.held(Button::Down),
            ),
        );

        // Move at once, then auto-repeat while held.
        let step = if dir != self.last_dir {
            self.last_dir = dir;
            self.repeat = 0;
            true
        } else {
            self.repeat += 1;
            if self.repeat >= 8 {
                self.repeat = 4;
                true
            } else {
                false
            }
        };
        if step {
            self.cursor.0 = (self.cursor.0 as i32 + dir.0).clamp(0, W as i32 - 1) as usize;
            self.cursor.1 = (self.cursor.1 as i32 + dir.1).clamp(0, H as i32 - 1) as usize;
        }
    }
}

impl Game for Mines {
    fn init(&mut self) {
        self.reset();
    }

    fn update(&mut self) -> Control {
        let input = Input::read();
        // The time the player takes makes every board different.
        self.seed = self.seed.wrapping_add(1);

        if input.just_pressed(Button::Back) {
            return Control::Exit;
        }
        if matches!(self.state, State::Won | State::Lost) {
            if input.just_pressed(Button::Select) {
                self.reset();
            }
            return Control::Continue;
        }

        self.move_cursor(&input);
        let i = self.cursor.1 * W + self.cursor.0;
        if input.just_pressed(Button::Menu) && self.cells[i] & OPEN == 0 {
            self.cells[i] ^= FLAG;
        }
        if input.just_pressed(Button::Select) {
            self.open(i);
        }
        Control::Continue
    }

    fn render(&mut self) {
        if self.needs_init {
            console_api::clear(BG);
            draw_text(8, 18, "MINESWEEPER", CYAN);
            draw_text(PANEL_X, 46, "Mines:", HINT);
            draw_text(PANEL_X, 180, "SEL open", HINT);
            draw_text(PANEL_X, 196, "MENU flag", HINT);
            draw_text(PANEL_X, 212, "BACK exit", HINT);
            self.needs_init = false;
        }

        let cursor = self.cursor.1 * W + self.cursor.0;
        for i in 0..N {
            let mut v = self.look(i);
            if i == cursor {
                v |= V_CURSOR;
            }
            if self.drawn[i] != v {
                self.drawn[i] = v;
                draw_cell(i, v);
            }
        }

        let flags = self.cells.iter().filter(|&&c| c & FLAG != 0).count();
        let left = MINES.saturating_sub(flags);
        if self.drawn_left != Some(left) {
            fill_rect(PANEL_X, 52, 320 - PANEL_X, 16, BG);
            let buf = [b'0' + (left / 10) as u8, b'0' + (left % 10) as u8];
            draw_text(PANEL_X, 64, core::str::from_utf8(&buf).unwrap_or(""), WHITE);
            self.drawn_left = Some(left);
        }

        if self.drawn_state != Some(self.state) {
            fill_rect(PANEL_X, 98, 320 - PANEL_X, 40, BG);
            let result = match self.state {
                State::Won => Some(("YOU WIN!", CYAN)),
                State::Lost => Some(("BOOM!", RED)),
                _ => None,
            };
            if let Some((text, color)) = result {
                draw_text(PANEL_X, 110, text, color);
                draw_text(PANEL_X, 128, "SEL again", HINT);
            }
            self.drawn_state = Some(self.state);
        }
    }
}

console_api::game!(Mines = Mines::new());
console_api::panic_handler!();

fn for_neighbors(i: usize, mut f: impl FnMut(usize)) {
    let (c, r) = ((i % W) as i32, (i / W) as i32);
    for nr in (r - 1).max(0)..=(r + 1).min(H as i32 - 1) {
        for nc in (c - 1).max(0)..=(c + 1).min(W as i32 - 1) {
            if (nc, nr) != (c, r) {
                f(nr as usize * W + nc as usize);
            }
        }
    }
}

fn draw_cell(i: usize, v: u8) {
    let x = OX + (i % W) as i32 * CELL;
    let y = OY + (i / W) as i32 * CELL;
    let look = v & !V_CURSOR;

    let base = match look {
        V_HIDDEN | V_FLAG => HIDDEN,
        V_MINE => RED,
        _ => OPENED,
    };
    fill_rect(x, y, CELL - 1, CELL - 1, base);

    let (text, color) = match look {
        1 => ("1", CYAN),
        2 => ("2", 0x07E0),
        3 => ("3", RED),
        4 => ("4", YELLOW),
        5 => ("5", WHITE),
        6 => ("6", WHITE),
        7 => ("7", WHITE),
        8 => ("8", WHITE),
        V_FLAG => ("F", YELLOW),
        V_MINE => ("*", WHITE),
        _ => ("", WHITE),
    };
    if !text.is_empty() {
        draw_text(x + 6, y + 14, text, color);
    }

    if v & V_CURSOR != 0 {
        stroke_rect(x, y, CELL - 1, CELL - 1, WHITE);
        stroke_rect(x + 1, y + 1, CELL - 3, CELL - 3, YELLOW);
    }
}

//! Online chess as a `wasm32-unknown-unknown` game module.
//!
//! The board is rendered with text pieces (no bitmaps) through the host drawing
//! API. Chess networking lives on the host (`chess_*` host functions); this
//! module only reads the resulting state and submits moves.
//!
//! Rendering is incremental: the display keeps its contents between frames, so
//! only what changed since the last frame is redrawn (see `Chess::render`).

#![no_std]

use console_api::{Button, Color, Control, Game, Input};

const BG: Color = 0x1088;
const BAR_BG: Color = 0x212D;
const LIGHT: Color = 0xFFBB;
const DARK: Color = 0x3A13;
const MUTED: Color = 0x849A;
const GRID: Color = 0x6499;
const SELECT: Color = 0xFF04;
const CURSOR_COLOR: Color = 0x07FF;
const WHITE: Color = 0xFFFF;
const BLACK: Color = 0x0000;
const YELLOW: Color = 0xFFE0;
const CYAN: Color = 0x07FF;

const CELL: i32 = 24;
const BOARD_X: i32 = 16;
const BOARD_Y: i32 = 12;
const BOARD_SIZE: i32 = CELL * 8;
const PANEL_X: i32 = 216;
const PANEL_W: i32 = 320 - PANEL_X;
const BAR_Y: i32 = 222;

/// Marker for "this square was never drawn" (real states are < 0x400).
const SQ_INVALID: u16 = 0xFFFF;
/// Max cached text length.
const TXT_MAX: usize = 48;

#[cfg(target_arch = "wasm32")]
#[allow(dead_code)]
mod sys {
    #[link(wasm_import_module = "env")]
    unsafe extern "C" {
        pub fn chess_fen(ptr: i32, max: i32) -> i32;
        pub fn chess_turn() -> i32;
        pub fn chess_your_color() -> i32;
        pub fn chess_status(ptr: i32, max: i32) -> i32;
        pub fn chess_last_move(ptr: i32, max: i32) -> i32;
        pub fn chess_bar(ptr: i32, max: i32) -> i32;
        pub fn chess_submit_move(
            from_file: i32,
            from_row: i32,
            to_file: i32,
            to_row: i32,
            promo: i32,
        ) -> i32;
    }
}

/// Stubs so the crate also type-checks outside `wasm32` (IDE, tests).
#[cfg(not(target_arch = "wasm32"))]
#[allow(dead_code)]
mod sys {
    pub unsafe fn chess_fen(_ptr: i32, _max: i32) -> i32 {
        0
    }
    pub unsafe fn chess_turn() -> i32 {
        0
    }
    pub unsafe fn chess_your_color() -> i32 {
        0
    }
    pub unsafe fn chess_status(_ptr: i32, _max: i32) -> i32 {
        0
    }
    pub unsafe fn chess_last_move(_ptr: i32, _max: i32) -> i32 {
        0
    }
    pub unsafe fn chess_bar(_ptr: i32, _max: i32) -> i32 {
        0
    }
    pub unsafe fn chess_submit_move(
        _from_file: i32,
        _from_row: i32,
        _to_file: i32,
        _to_row: i32,
        _promo: i32,
    ) -> i32 {
        0
    }
}

/// Copy of a text that is currently on screen, used to detect changes.
struct TextCache {
    buf: [u8; TXT_MAX],
    len: usize,
    valid: bool,
}

impl TextCache {
    const fn new() -> Self {
        Self {
            buf: [0; TXT_MAX],
            len: 0,
            valid: false,
        }
    }

    fn invalidate(&mut self) {
        self.valid = false;
    }

    /// Stores `s`; returns `true` if it differs from what was drawn
    /// (or nothing was drawn yet) and therefore must be redrawn.
    fn update(&mut self, s: &str) -> bool {
        let b = s.as_bytes();
        let n = b.len().min(TXT_MAX);
        if self.valid && self.len == n && self.buf[..n] == b[..n] {
            return false;
        }
        self.buf[..n].copy_from_slice(&b[..n]);
        self.len = n;
        self.valid = true;
        true
    }
}

struct Chess {
    cursor: (usize, usize),
    selected: Option<(usize, usize)>,
    promotion: usize,
    nav_ticks: u8,

    // --- what is currently on the screen ---
    /// Full redraw needed (first frame / after `init`).
    full: bool,
    /// Per square: piece | selected << 8 | cursor << 9.
    squares: [[u16; 8]; 8],
    turn_drawn: Option<i32>,
    status_drawn: TextCache,
    last_drawn: TextCache,
    bar_drawn: TextCache,
    promo_drawn: Option<usize>,
}

impl Chess {
    const fn new() -> Self {
        Self {
            cursor: (4, 6),
            selected: None,
            promotion: 0,
            nav_ticks: 0,
            full: true,
            squares: [[SQ_INVALID; 8]; 8],
            turn_drawn: None,
            status_drawn: TextCache::new(),
            last_drawn: TextCache::new(),
            bar_drawn: TextCache::new(),
            promo_drawn: None,
        }
    }

    /// Forget everything that is on the screen; next `render` repaints all.
    /// Call this if the host may have drawn over the screen (menu, overlay...).
    #[allow(dead_code)]
    fn invalidate(&mut self) {
        self.full = true;
    }

    fn nav_movement(&mut self, input: &Input) -> bool {
        let any_pressed = input.just_pressed(Button::Up)
            || input.just_pressed(Button::Down)
            || input.just_pressed(Button::Left)
            || input.just_pressed(Button::Right);
        let any_held = input.held(Button::Up)
            || input.held(Button::Down)
            || input.held(Button::Left)
            || input.held(Button::Right);

        if any_pressed {
            self.nav_ticks = 0;
            true
        } else if any_held {
            self.nav_ticks = self.nav_ticks.saturating_add(1);
            if self.nav_ticks >= 5 {
                self.nav_ticks = 0;
                true
            } else {
                false
            }
        } else {
            self.nav_ticks = 0;
            false
        }
    }
}

impl Game for Chess {
    fn init(&mut self) {
        self.cursor = (4, 6);
        self.selected = None;
        self.promotion = 0;
        self.nav_ticks = 0;
        self.full = true;
    }

    fn update(&mut self) -> Control {
        let input = Input::reёad();

        if self.nav_movement(&input) {
            if input.held(Button::Up) {
                self.cursor.1 = self.cursor.1.saturating_sub(1);
            }
            if input.held(Button::Down) {
                self.cursor.1 = (self.cursor.1 + 1).min(7);
            }
            if input.held(Button::Left) {
                self.cursor.0 = self.cursor.0.saturating_sub(1);
            }
            if input.held(Button::Right) {
                self.cursor.0 = (self.cursor.0 + 1).min(7);
            }
        }

        if input.just_pressed(Button::Back) {
            if self.selected.is_some() {
                self.selected = None;
            } else {
                return Control::Exit;
            }
        }

        if input.just_pressed(Button::Menu) {
            self.promotion = (self.promotion + 1) % 4;
        }

        if input.just_pressed(Button::Select) {
            if let Some(from) = self.selected {
                if from == self.cursor {
                    self.selected = None;
                } else {
                    let mut fen_buf = [0u8; 128];
                    let fen = read_fen(&mut fen_buf);
                    let promo = if is_promotion_move(fen, from.0, from.1, self.cursor.1) {
                        (self.promotion % 4) as i32
                    } else {
                        -1
                    };
                    unsafe {
                        sys::chess_submit_move(
                            from.0 as i32,
                            from.1 as i32,
                            self.cursor.0 as i32,
                            self.cursor.1 as i32,
                            promo,
                        );
                    }
                    self.selected = None;
                }
            } else {
                self.selected = Some(self.cursor);
            }
        }

        Control::Continue
    }

    fn render(&mut self) {
        // Read the current state from the host (cheap: no drawing involved).
        let mut fen_buf = [0u8; 128];
        let fen = read_fen(&mut fen_buf);
        let grid = fen_to_grid(fen);

        let mut status_buf = [0u8; TXT_MAX];
        let status = read_status(&mut status_buf);
        let mut last_buf = [0u8; TXT_MAX];
        let last = read_last_move(&mut last_buf);
        let mut bar_buf = [0u8; TXT_MAX];
        let bar = read_bar(&mut bar_buf);
        let turn = unsafe { sys::chess_turn() };

        // First frame: draw the static layout once and invalidate all caches.
        if self.full {
            draw_static();
            self.squares = [[SQ_INVALID; 8]; 8];
            self.turn_drawn = None;
            self.status_drawn.invalidate();
            self.last_drawn.invalidate();
            self.bar_drawn.invalidate();
            self.promo_drawn = None;
            self.full = false;
        }

        // Board: redraw only squares whose piece / selection / cursor changed.
        for row in 0..8 {
            for col in 0..8 {
                let pos = (col, row);
                let is_selected = self.selected == Some(pos);
                let is_cursor = self.cursor == pos;
                let state =
                    grid[row][col] as u16 | ((is_selected as u16) << 8) | ((is_cursor as u16) << 9);
                if self.squares[row][col] != state {
                    self.squares[row][col] = state;
                    draw_square(col, row, grid[row][col], is_selected, is_cursor);
                }
            }
        }

        // Side panel: each element is redrawn only when its value changed.
        if self.turn_drawn != Some(turn) {
            self.turn_drawn = Some(turn);
            draw_turn(turn);
        }
        if self.status_drawn.update(status) {
            draw_status(status);
        }
        if self.last_drawn.update(last) {
            draw_last(last);
        }

        // Promotion selector: only the old and the new button.
        let promo = self.promotion % 4;
        if self.promo_drawn != Some(promo) {
            match self.promo_drawn {
                Some(old) => draw_promo_button(old, false),
                None => {
                    for i in 0..4 {
                        draw_promo_button(i, false);
                    }
                }
            }
            draw_promo_button(promo, true);
            self.promo_drawn = Some(promo);
        }

        if self.bar_drawn.update(bar) {
            draw_bar(bar);
        }
    }
}

console_api::game!(Chess = Chess::new());
console_api::panic_handler!();

fn read_fen(buf: &mut [u8]) -> &str {
    let n = unsafe { sys::chess_fen(buf.as_ptr() as i32, buf.len() as i32) };
    let n = (n.max(0) as usize).min(buf.len());
    core::str::from_utf8(&buf[..n]).unwrap_or("")
}

fn read_status(buf: &mut [u8]) -> &str {
    let n = unsafe { sys::chess_status(buf.as_ptr() as i32, buf.len() as i32) };
    let n = (n.max(0) as usize).min(buf.len());
    core::str::from_utf8(&buf[..n]).unwrap_or("")
}

fn read_last_move(buf: &mut [u8]) -> &str {
    let n = unsafe { sys::chess_last_move(buf.as_ptr() as i32, buf.len() as i32) };
    let n = (n.max(0) as usize).min(buf.len());
    core::str::from_utf8(&buf[..n]).unwrap_or("")
}

fn read_bar(buf: &mut [u8]) -> &str {
    let n = unsafe { sys::chess_bar(buf.as_ptr() as i32, buf.len() as i32) };
    let n = (n.max(0) as usize).min(buf.len());
    core::str::from_utf8(&buf[..n]).unwrap_or("")
}

fn fen_to_grid(fen: &str) -> [[u8; 8]; 8] {
    let mut grid = [[b' '; 8]; 8];
    let Some(placement) = fen.split_whitespace().next() else {
        return grid;
    };
    let mut row = 0usize;
    let mut col = 0usize;
    for b in placement.bytes() {
        match b {
            b'/' => {
                row = row.saturating_add(1);
                col = 0;
            }
            b'1'..=b'8' => {
                col = col.saturating_add((b - b'0') as usize);
            }
            b'A'..=b'Z' | b'a'..=b'z' => {
                if row < 8 && col < 8 {
                    grid[row][col] = b;
                }
                col = col.saturating_add(1);
            }
            _ => {}
        }
    }
    grid
}

fn is_promotion_move(fen: &str, from_file: usize, from_row: usize, to_row: usize) -> bool {
    let grid = fen_to_grid(fen);
    if from_file >= 8 || from_row >= 8 || to_row >= 8 {
        return false;
    }
    let piece = grid[from_row][from_file];
    (piece == b'P' && to_row == 0) || (piece == b'p' && to_row == 7)
}

fn fill(x: i32, y: i32, w: i32, h: i32, color: Color) {
    console_api::fill_rect(x, y, w, h, color);
}

fn frame(x: i32, y: i32, w: i32, h: i32, color: Color) {
    console_api::stroke_rect(x, y, w, h, color);
}

fn draw_char(x: i32, y: i32, c: u8, color: Color) {
    let buffer = [c];
    if let Ok(s) = core::str::from_utf8(&buffer) {
        console_api::draw_text(x, y, s, color);
    }
}

fn piece_letter(p: u8) -> &'static str {
    match p {
        b'P' => "P",
        b'N' => "N",
        b'B' => "B",
        b'R' => "R",
        b'Q' => "Q",
        b'K' => "K",
        b'p' => "p",
        b'n' => "n",
        b'b' => "b",
        b'r' => "r",
        b'q' => "q",
        b'k' => "k",
        _ => "",
    }
}

/// Everything that never changes: drawn once per (re)start.
fn draw_static() {
    console_api::clear(BG);

    frame(
        BOARD_X - 1,
        BOARD_Y - 1,
        BOARD_SIZE + 2,
        BOARD_SIZE + 2,
        GRID,
    );

    for i in 0..8i32 {
        draw_char(
            BOARD_X + i * CELL + 9,
            BOARD_Y + 8 * CELL + 14,
            b'a' + i as u8,
            MUTED,
        );
        draw_char(BOARD_X - 11, BOARD_Y + i * CELL + 17, b'8' - i as u8, MUTED);
    }

    console_api::draw_text(PANEL_X, 22, "CHESS / LAN", CYAN);
    fill(PANEL_X, 26, 100, 1, GRID);
    fill(PANEL_X, 150, 100, 1, GRID);
    console_api::draw_text(PANEL_X, 110, "Promote to:", MUTED);
    console_api::draw_text(PANEL_X, 168, "A    select/move", MUTED);
    console_api::draw_text(PANEL_X, 182, "B    cancel", MUTED);
    console_api::draw_text(PANEL_X, 196, "MENU promotion", MUTED);

    fill(0, BAR_Y, 320, 18, BAR_BG);
}

fn draw_square(col: usize, row: usize, piece: u8, is_selected: bool, is_cursor: bool) {
    let x = BOARD_X + col as i32 * CELL;
    let y = BOARD_Y + row as i32 * CELL;
    let base = if (row + col).is_multiple_of(2) {
        LIGHT
    } else {
        DARK
    };

    fill(x, y, CELL, CELL, base);

    let letter = piece_letter(piece);
    if !letter.is_empty() {
        let color = if piece.is_ascii_uppercase() {
            WHITE
        } else {
            BLACK
        };
        console_api::draw_text(x + 9, y + 18, letter, color);
    }

    if is_selected && is_cursor {
        frame(x, y, CELL, CELL, CURSOR_COLOR);
        frame(x + 1, y + 1, CELL - 2, CELL - 2, SELECT);
    } else if is_selected {
        frame(x, y, CELL, CELL, SELECT);
    } else if is_cursor {
        frame(x, y, CELL, CELL, CURSOR_COLOR);
    }
}

/// "White/Black to move" row. Clears its own area first (text is transparent).
fn draw_turn(turn: i32) {
    let white = turn == 0;
    fill(PANEL_X, 32, PANEL_W, 16, BG);
    fill(PANEL_X, 34, 12, 12, if white { WHITE } else { BLACK });
    frame(PANEL_X, 34, 12, 12, WHITE);
    console_api::draw_text(
        PANEL_X + 18,
        46,
        if white {
            "White to move"
        } else {
            "Black to move"
        },
        WHITE,
    );
}

fn draw_status(status: &str) {
    fill(PANEL_X, 55, PANEL_W, 14, BG);
    console_api::draw_text(PANEL_X, 66, status, YELLOW);
}

fn draw_last(last: &str) {
    fill(PANEL_X, 73, PANEL_W, 14, BG);

    let mut buffer = [0u8; 32];
    let mut n = 0;
    for &b in b"Last: " {
        buffer[n] = b;
        n += 1;
    }
    for &b in last.as_bytes() {
        if n < buffer.len() {
            buffer[n] = b;
            n += 1;
        }
    }
    let text = core::str::from_utf8(&buffer[..n]).unwrap_or("Last: --");
    console_api::draw_text(PANEL_X, 84, text, WHITE);
}

fn draw_bar(bar: &str) {
    fill(0, BAR_Y, 320, 18, BAR_BG);
    console_api::draw_text(8, BAR_Y + 14, bar, CYAN);
}

fn draw_promo_button(i: usize, active: bool) {
    const LETTERS: [&str; 4] = ["Q", "R", "B", "N"];
    let x = PANEL_X + i as i32 * 25;
    fill(x, 124, 22, 20, if active { CYAN } else { BG });
    frame(x, 124, 22, 20, if active { CYAN } else { GRID });
    console_api::draw_text(x + 8, 138, LETTERS[i], if active { BG } else { WHITE });
}

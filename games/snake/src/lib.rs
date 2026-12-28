//! Snake as a `wasm32-unknown-unknown` game module.
//!
//! Exports `init`, `update` and `render`; imports the host drawing/input API
//! from `console-api`. Uses fixed-size arrays so it needs no allocator.

#![no_std]

use console_api::{Button, Color, Control, Game, fill_circle, fill_rect, stroke_rect};

const WIDTH: i32 = 20;
const HEIGHT: i32 = 16;
const CELL: i32 = 12;
const ORIGIN_X: i32 = 40;
const ORIGIN_Y: i32 = 24;
const MAX_LEN: usize = 192;

// RGB565 palette
const BG: Color = 0x1088; // Rgb565::new(2, 4, 8)
const BORDER: Color = 0x6499; // Rgb565::new(12, 36, 25)
const FOOD: Color = 0xF968; // Rgb565::new(31, 12, 8)
const HEAD: Color = 0x07FF;
const BODY: Color = 0x561A; // Rgb565::new(10, 48, 26)
const HINT: Color = 0x849A; // Rgb565::new(16, 36, 26)
const WHITE: Color = 0xFFFF;
const CYAN: Color = 0x07FF;

type Pos = (i32, i32);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Direction {
    Up,
    Down,
    Left,
    Right,
}

struct SnakeGame {
    body: [(u8, u8); MAX_LEN],
    len: usize,
    direction: Direction,
    moving: Direction,
    food: (u8, u8),
    over: bool,
    score: u16,
    seed: u32,
}

impl SnakeGame {
    const fn new() -> Self {
        let mut body = [(0u8, 0u8); MAX_LEN];
        body[0] = (10, 8);
        body[1] = (9, 8);
        body[2] = (8, 8);
        Self {
            body,
            len: 3,
            direction: Direction::Right,
            moving: Direction::Right,
            food: (14, 8),
            over: false,
            score: 0,
            seed: 0x51A7_2026,
        }
    }

    fn reset(&mut self) {
        let seed = self.seed.wrapping_add(0x9E37_79B9);
        *self = Self::new();
        self.seed = seed;
        self.place_food();
    }

    fn set_direction(&mut self, direction: Direction) -> bool {
        let is_reverse = matches!(
            (self.moving, direction),
            (Direction::Up, Direction::Down)
                | (Direction::Down, Direction::Up)
                | (Direction::Left, Direction::Right)
                | (Direction::Right, Direction::Left)
        );
        if is_reverse || self.over {
            return false;
        }
        self.direction = direction;
        true
    }

    fn tick(&mut self) {
        if self.over {
            return;
        }
        self.moving = self.direction;

        let (x, y) = self.body[0];
        let next = match self.direction {
            Direction::Up if y > 0 => (x, y - 1),
            Direction::Down if (y as i32) + 1 < HEIGHT => (x, y + 1),
            Direction::Left if x > 0 => (x - 1, y),
            Direction::Right if (x as i32) + 1 < WIDTH => (x + 1, y),
            _ => {
                self.over = true;
                return;
            }
        };

        let eating = next == self.food;
        let collision_len = if eating {
            self.len
        } else {
            self.len.saturating_sub(1)
        };
        if self.body[..collision_len].contains(&next) {
            self.over = true;
            return;
        }

        if eating {
            if self.len >= MAX_LEN {
                self.over = true;
                return;
            }
            self.len += 1;
            self.score = self.score.saturating_add(1);
        }

        for index in (1..self.len).rev() {
            self.body[index] = self.body[index - 1];
        }
        self.body[0] = next;

        if eating {
            self.place_food();
        }
    }

    fn place_food(&mut self) {
        for _ in 0..640 {
            self.seed = self
                .seed
                .wrapping_mul(1_664_525)
                .wrapping_add(1_013_904_223);
            let r = self.seed >> 8;
            let candidate = (
                (r % WIDTH as u32) as u8,
                ((r / WIDTH as u32) % HEIGHT as u32) as u8,
            );
            if !self.body[..self.len].contains(&candidate) {
                self.food = candidate;
                return;
            }
        }
        self.over = true;
    }

    fn body(&self) -> &[(u8, u8)] {
        &self.body[..self.len]
    }

    fn food(&self) -> (u8, u8) {
        self.food
    }

    fn score(&self) -> u16 {
        self.score
    }

    fn is_over(&self) -> bool {
        self.over
    }
}

/// Cached view state so only changed cells are repainted.
struct View {
    needs_init: bool,
    body: [Pos; 512],
    body_len: usize,
    food: Option<Pos>,
    score: Option<u32>,
    over: Option<bool>,
}

impl View {
    const fn new() -> Self {
        Self {
            needs_init: true,
            body: [(0, 0); 512],
            body_len: 0,
            food: None,
            score: None,
            over: None,
        }
    }
}

/// All mutable game state lives here; the console API owns the `static`.
struct Snake {
    game: SnakeGame,
    view: View,
    tick: u8,
}

impl Snake {
    const fn new() -> Self {
        Self {
            game: SnakeGame::new(),
            view: View::new(),
            tick: 0,
        }
    }
}

impl Game for Snake {
    fn init(&mut self) {
        self.game.reset();
        self.tick = 0;
        self.view.needs_init = true;
    }

    fn update(&mut self) -> Control {
        let input = console_api::Input::read();

        const DEAD: i32 = 1000;
        let dx = input.joy_x - console_api::JOY_CENTER;
        let dy = input.joy_y - console_api::JOY_CENTER;

        let horiz = if dx < -DEAD {
            Some(Direction::Right)
        } else if dx > DEAD {
            Some(Direction::Left)
        } else {
            None
        };
        let vert = if dy < -DEAD {
            Some(Direction::Down)
        } else if dy > DEAD {
            Some(Direction::Up)
        } else {
            None
        };

        let (primary, secondary) = if dx.abs() >= dy.abs() {
            (horiz, vert)
        } else {
            (vert, horiz)
        };

        if let Some(direction) = primary
            && !self.game.set_direction(direction)
            && let Some(fallback) = secondary
        {
            self.game.set_direction(fallback);
        }

        if input.just_pressed(Button::Back) {
            return Control::Exit;
        }
        if input.just_pressed(Button::Select) && self.game.is_over() {
            self.game.reset();
            self.tick = 0;
            self.view.needs_init = true;
        }

        if !self.game.is_over() {
            self.tick = self.tick.saturating_add(1);
            if self.tick >= 6 {
                self.tick = 0;
                self.game.tick();
            }
        }

        Control::Continue
    }

    fn render(&mut self) {
        draw(&self.game, &mut self.view);
    }
}

console_api::game!(Snake = Snake::new());
console_api::panic_handler!();

fn cell_point(x: i32, y: i32) -> (i32, i32) {
    (ORIGIN_X + x * CELL + 1, ORIGIN_Y + y * CELL + 1)
}

fn erase_cell(x: i32, y: i32) {
    let (px, py) = cell_point(x, y);
    fill_rect(px, py, CELL - 1, CELL - 1, BG);
}

fn contains(slice: &[Pos], p: Pos) -> bool {
    slice.iter().any(|&q| q == p)
}

fn write_u32(buf: &mut [u8], mut value: u32) -> usize {
    if value == 0 {
        buf[0] = b'0';
        return 1;
    }
    let mut digits = [0u8; 10];
    let mut i = 0;
    while value > 0 {
        digits[i] = b'0' + (value % 10) as u8;
        value /= 10;
        i += 1;
    }
    let mut n = 0;
    while i > 0 {
        i -= 1;
        buf[n] = digits[i];
        n += 1;
    }
    n
}

fn init_screen() {
    console_api::clear(BG);
    console_api::draw_text(8, 14, "SNAKE", CYAN);
    stroke_rect(
        ORIGIN_X - 1,
        ORIGIN_Y - 1,
        WIDTH * CELL + 2,
        HEIGHT * CELL + 2,
        BORDER,
    );
}

fn draw(game: &SnakeGame, view: &mut View) {
    if view.needs_init {
        init_screen();
        view.body_len = 0;
        view.food = None;
        view.score = None;
        view.over = None;
        view.needs_init = false;
    }

    let food: Pos = (game.food().0 as i32, game.food().1 as i32);

    let mut new_body = [(0i32, 0i32); 512];
    let mut new_len = 0;
    for &(x, y) in game.body() {
        new_body[new_len] = (x as i32, y as i32);
        new_len += 1;
    }

    for i in 0..view.body_len {
        let p = view.body[i];
        if !contains(&new_body[..new_len], p) {
            erase_cell(p.0, p.1);
        }
    }
    if let Some(p) = view.food {
        if p != food && !contains(&new_body[..new_len], p) {
            erase_cell(p.0, p.1);
        }
    }

    fill_circle(
        ORIGIN_X + food.0 * CELL + 2,
        ORIGIN_Y + food.1 * CELL + 2,
        8,
        FOOD,
    );

    for i in 0..new_len {
        let (x, y) = new_body[i];
        let (px, py) = cell_point(x, y);
        let color = if i == 0 { HEAD } else { BODY };
        fill_rect(px, py, CELL - 1, CELL - 1, color);
    }

    let score = game.score() as u32;
    if view.score != Some(score) {
        fill_rect(244, 10, 76, 14, BG);
        let mut buf = [0u8; 32];
        let mut n = 0;
        for &b in b"Score: " {
            buf[n] = b;
            n += 1;
        }
        n += write_u32(&mut buf[n..], score);
        let text = core::str::from_utf8(&buf[..n]).unwrap_or("Score: 0");
        console_api::draw_text(245, 14, text, WHITE);
        view.score = Some(score);
    }

    let over = game.is_over();
    if view.over != Some(over) {
        fill_rect(0, 232, 320, 14, BG);
        let (text, color) = if over {
            ("GAME OVER: SELECT retry, BACK menu", CYAN)
        } else {
            ("Joystick: direction  BACK: menu   ", HINT)
        };
        console_api::draw_text(8, 236, text, color);
        view.over = Some(over);
    }

    view.body[..new_len].copy_from_slice(&new_body[..new_len]);
    view.body_len = new_len;
    view.food = Some(food);
}

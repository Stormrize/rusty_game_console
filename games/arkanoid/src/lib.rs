//! Arkanoid as a `wasm32-unknown-unknown` game module (320x240).
//!
//! The screen is cleared once; afterwards only changed areas are repainted.

#![no_std]

use console_api::{Button, Color, Control, Game, Input, fill_rect};

const BG: Color = 0x1088;
const WHITE: Color = 0xFFFF;
const CYAN: Color = 0x07FF;
const HINT: Color = 0x849A;
const ROW_COLORS: [Color; ROWS] = [0xF968, 0xFD20, 0xFFE0, 0x07E0, 0x561A];

const SCREEN_W: i32 = 320;
const SCREEN_H: i32 = 240;
const TOP: i32 = 20;
const ROWS: usize = 5;
const COLS: usize = 10;
const FULL_ROW: u16 = (1 << COLS) - 1;
const BRICK_W: i32 = 32;
const BRICK_H: i32 = 10;
const BRICK_Y: i32 = 34;
const PADDLE_W: i32 = 48;
const PADDLE_H: i32 = 6;
const PADDLE_Y: i32 = 224;
const BALL: i32 = 6;
/// Fixed point: ball position and speed are in 1/16 px.
const FP: i32 = 16;

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Ready,
    Playing,
    Over,
}

/// What is currently on the screen.
struct Drawn {
    bricks: [u16; ROWS],
    paddle: Option<i32>,
    ball: Option<(i32, i32)>,
    score: Option<u32>,
    lives: Option<u32>,
    state: Option<State>,
}

impl Drawn {
    const EMPTY: Self = Self {
        bricks: [0; ROWS],
        paddle: None,
        ball: None,
        score: None,
        lives: None,
        state: None,
    };
}

struct Arkanoid {
    paddle_x: i32,
    ball: (i32, i32),
    vel: (i32, i32),
    bricks: [u16; ROWS],
    state: State,
    score: u32,
    lives: u32,
    level: u32,
    needs_init: bool,
    drawn: Drawn,
}

impl Arkanoid {
    const fn new() -> Self {
        let paddle_x = (SCREEN_W - PADDLE_W) / 2;
        Self {
            paddle_x,
            ball: (
                (paddle_x + (PADDLE_W - BALL) / 2) * FP,
                (PADDLE_Y - BALL) * FP,
            ),
            vel: (0, 0),
            bricks: [FULL_ROW; ROWS],
            state: State::Ready,
            score: 0,
            lives: 3,
            level: 0,
            needs_init: true,
            drawn: Drawn::EMPTY,
        }
    }

    fn stick_ball(&mut self) {
        self.ball = (
            (self.paddle_x + (PADDLE_W - BALL) / 2) * FP,
            (PADDLE_Y - BALL) * FP,
        );
    }

    fn launch(&mut self) {
        let speed = (40 + self.level as i32 * 6).min(70);
        let side = if self.paddle_x + PADDLE_W / 2 <= SCREEN_W / 2 {
            1
        } else {
            -1
        };
        self.vel = (side * speed / 2, -speed);
        self.state = State::Playing;
    }

    /// Removes the brick under any ball corner. Coordinates are in pixels.
    fn hit_brick(&mut self, x: i32, y: i32) -> bool {
        let far = BALL - 1;
        for (cx, cy) in [(x, y), (x + far, y), (x, y + far), (x + far, y + far)] {
            if cy < BRICK_Y {
                continue;
            }
            let row = ((cy - BRICK_Y) / BRICK_H) as usize;
            let col = (cx / BRICK_W) as usize;
            if row < ROWS && col < COLS && self.bricks[row] & (1 << col) != 0 {
                self.bricks[row] &= !(1 << col);
                self.score += 10;
                return true;
            }
        }
        false
    }

    fn step_ball(&mut self) {
        let (x, y) = self.ball;
        let (mut vx, mut vy) = self.vel;

        let mut nx = x + vx;
        if nx < 0 || nx > (SCREEN_W - BALL) * FP || self.hit_brick(nx / FP, y / FP) {
            vx = -vx;
            nx = x;
        }

        let mut ny = y + vy;
        if ny < TOP * FP || self.hit_brick(nx / FP, ny / FP) {
            vy = -vy;
            ny = y;
        }

        let line = (PADDLE_Y - BALL) * FP;
        if vy > 0 && y <= line && ny >= line {
            let bx = nx / FP;
            if bx + BALL > self.paddle_x && bx < self.paddle_x + PADDLE_W {
                // The further from the paddle center, the steeper the angle.
                let offset = bx + BALL / 2 - (self.paddle_x + PADDLE_W / 2);
                vx = offset * 64 / ((PADDLE_W + BALL) / 2);
                if vx.abs() < 8 {
                    vx = if offset < 0 { -8 } else { 8 };
                }
                vy = -vy;
                ny = line;
            }
        }

        self.ball = (nx, ny);
        self.vel = (vx, vy);

        if ny > (SCREEN_H - BALL) * FP {
            self.lives = self.lives.saturating_sub(1);
            self.state = if self.lives == 0 {
                State::Over
            } else {
                State::Ready
            };
            self.stick_ball();
        } else if self.bricks == [0; ROWS] {
            self.level += 1;
            self.bricks = [FULL_ROW; ROWS];
            self.state = State::Ready;
            self.stick_ball();
        }
    }
}

impl Game for Arkanoid {
    fn init(&mut self) {
        *self = Self::new();
    }

    fn update(&mut self) -> Control {
        let input = Input::read();
        if input.just_pressed(Button::Back) {
            return Control::Exit;
        }
        if self.state == State::Over {
            if input.just_pressed(Button::Select) {
                *self = Self::new();
            }
            return Control::Continue;
        }

        let dx = input.joy_x - console_api::JOY_CENTER;
        let mut step = match dx.abs() {
            0..=500 => 0,
            501..=1500 => 3,
            _ => 7,
        } * dx.signum();
        if input.held(Button::Left) {
            step = -6;
        }
        if input.held(Button::Right) {
            step = 6;
        }
        self.paddle_x = (self.paddle_x + step).clamp(0, SCREEN_W - PADDLE_W);

        if self.state == State::Ready {
            self.stick_ball();
            if input.just_pressed(Button::Select) {
                self.launch();
            }
        } else {
            self.step_ball();
        }
        Control::Continue
    }

    fn render(&mut self) {
        if self.needs_init {
            console_api::clear(BG);
            console_api::draw_text(8, 14, "Score:", HINT);
            console_api::draw_text(250, 14, "Lives:", HINT);
            self.drawn = Drawn::EMPTY;
            self.needs_init = false;
        }

        // 1. Erase the old ball first, so later layers can't be damaged by it.
        let ball = (self.ball.0 / FP, self.ball.1 / FP);
        let old_ball = self.drawn.ball;
        let ball_moved = old_ball != Some(ball);
        let mut paddle_damaged = false;
        if ball_moved && let Some(old) = old_ball {
            erase_trail(old, ball);
            paddle_damaged = old.1 + BALL > PADDLE_Y;
        }

        // 2. Only the bricks whose bit changed.
        for (row, &color) in ROW_COLORS.iter().enumerate() {
            let changed = self.drawn.bricks[row] ^ self.bricks[row];
            if changed == 0 {
                continue;
            }
            for col in 0..COLS {
                if changed & (1 << col) != 0 {
                    let alive = self.bricks[row] & (1 << col) != 0;
                    fill_rect(
                        col as i32 * BRICK_W + 1,
                        BRICK_Y + row as i32 * BRICK_H + 1,
                        BRICK_W - 2,
                        BRICK_H - 2,
                        if alive { color } else { BG },
                    );
                }
            }
            self.drawn.bricks[row] = self.bricks[row];
        }

        // 3. Paddle: repaint just the strips that changed.
        let x = self.paddle_x;
        match self.drawn.paddle {
            Some(old) if !paddle_damaged && (x - old).abs() < PADDLE_W => {
                let d = x - old;
                if d > 0 {
                    paddle_part(old, d, BG);
                    paddle_part(old + PADDLE_W, d, CYAN);
                } else if d < 0 {
                    paddle_part(x, -d, CYAN);
                    paddle_part(x + PADDLE_W, -d, BG);
                }
            }
            old => {
                if let Some(old) = old {
                    paddle_part(old, PADDLE_W, BG);
                }
                paddle_part(x, PADDLE_W, CYAN);
            }
        }
        self.drawn.paddle = Some(x);

        // 4. New ball.
        if ball_moved {
            fill_rect(ball.0, ball.1, BALL, BALL, WHITE);
            self.drawn.ball = Some(ball);
        }

        // HUD and message: only on change.
        if self.drawn.score != Some(self.score) {
            draw_number(56, self.score);
            self.drawn.score = Some(self.score);
        }
        if self.drawn.lives != Some(self.lives) {
            draw_number(296, self.lives);
            self.drawn.lives = Some(self.lives);
        }
        if self.drawn.state != Some(self.state) {
            fill_rect(0, 126, SCREEN_W, 20, BG);
            match self.state {
                State::Ready => console_api::draw_text(70, 140, "SELECT: launch  BACK: menu", HINT),
                State::Over => console_api::draw_text(76, 140, "GAME OVER  SELECT: retry", CYAN),
                State::Playing => {}
            }
            self.drawn.state = Some(self.state);
        }
    }
}

console_api::game!(Arkanoid = Arkanoid::new());
console_api::panic_handler!();

fn paddle_part(x: i32, w: i32, color: Color) {
    fill_rect(x, PADDLE_Y, w, PADDLE_H, color);
}

/// Clears only the pixels of the old ball that the new one does not cover.
fn erase_trail((ox, oy): (i32, i32), (nx, ny): (i32, i32)) {
    let (dx, dy) = (nx - ox, ny - oy);
    if dx.abs() >= BALL || dy.abs() >= BALL {
        fill_rect(ox, oy, BALL, BALL, BG);
        return;
    }
    if dx > 0 {
        fill_rect(ox, oy, dx, BALL, BG);
    } else if dx < 0 {
        fill_rect(nx + BALL, oy, -dx, BALL, BG);
    }
    if dy > 0 {
        fill_rect(ox, oy, BALL, dy, BG);
    } else if dy < 0 {
        fill_rect(ox, ny + BALL, BALL, -dy, BG);
    }
}

fn draw_number(x: i32, mut value: u32) {
    let mut buf = [0u8; 10];
    let mut start = buf.len();
    loop {
        start -= 1;
        buf[start] = b'0' + (value % 10) as u8;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    fill_rect(x, 3, if x > 250 { 16 } else { 56 }, 15, BG);
    if let Ok(text) = core::str::from_utf8(&buf[start..]) {
        console_api::draw_text(x, 14, text, WHITE);
    }
}

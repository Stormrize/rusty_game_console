//! Host API shared between the console firmware and its WebAssembly games.
//!
//! The firmware implements every function listed in [`sys`] under the import
//! module [`MODULE`]. Games import those functions and export `init`, `update`
//! and `render`. Keeping the names, bit-layouts and calling convention in this
//! crate is what prevents the two sides from drifting apart.
//!
//! # Writing a game
//!
//! Implement [`Game`] on a type and hand it to [`game!`]:
//!
//! ```ignore
//! use console_api::{Control, Game, Rect};
//!
//! struct Pong {
//!     x: i32,
//! }
//!
//! impl Game for Pong {
//!     fn update(&mut self) -> Control {
//!         let input = console_api::Input::read();
//!         if input.held(console_api::Button::Left) {
//!             self.x -= 4;
//!         }
//!         if input.just_pressed(console_api::Button::Back) {
//!             return Control::Exit;
//!         }
//!         Control::Continue
//!     }
//!
//!     fn render(&mut self) {
//!         console_api::clear(console_api::color::BLACK);
//!         Rect::new(self.x, 100, 16, 16).fill(console_api::color::WHITE);
//!     }
//! }
//!
//! console_api::game!(Pong = Pong { x: 10 });
//! console_api::panic_handler!();
//! ```
//!
//! Drawing/input helpers are available on every target. When the crate is
//! compiled for a non-`wasm32` target (for example by rust-analyzer or unit
//! tests) they are inert stubs, so the code still type-checks in the IDE.

#![no_std]

/// Import module name used by both sides.
pub const MODULE: &str = "env";

/// RGB565 color as a raw `u16`, matching the firmware's display color type.
pub type Color = u16;

/// Display geometry of the console.
pub mod screen {
    /// Display width in pixels.
    pub const WIDTH: i32 = 320;
    /// Display height in pixels.
    pub const HEIGHT: i32 = 240;
}

// Host function names (drawing)
pub const FN_CLEAR: &str = "clear";
pub const FN_FILL_RECT: &str = "fill_rect";
pub const FN_STROKE_RECT: &str = "stroke_rect";
pub const FN_FILL_CIRCLE: &str = "fill_circle";
pub const FN_DRAW_TEXT: &str = "draw_text";

// Host function names (input)
pub const FN_BUTTONS: &str = "buttons";
pub const FN_PRESSED: &str = "pressed";
pub const FN_JOY_X: &str = "joy_x";
pub const FN_JOY_Y: &str = "joy_y";

// Host function names (time)
pub const FN_TICKS: &str = "ticks";

// Host function names (network, host-side service)
pub const FN_NET_REQUEST: &str = "net_request";
pub const FN_NET_STATUS: &str = "net_status";
pub const FN_NET_RESPONSE_LEN: &str = "net_response_len";
pub const FN_NET_READ_RESPONSE: &str = "net_read_response";
pub const FN_NET_ABORT: &str = "net_abort";

// Button bits, as returned by `buttons` / `pressed`
pub const BTN_UP: i32 = 1 << 0;
pub const BTN_DOWN: i32 = 1 << 1;
pub const BTN_LEFT: i32 = 1 << 2;
pub const BTN_RIGHT: i32 = 1 << 3;
pub const BTN_SELECT: i32 = 1 << 4;
pub const BTN_BACK: i32 = 1 << 5;
pub const BTN_MENU: i32 = 1 << 6;

// Game control result, returned by the `update` export
pub const CONTROL_CONTINUE: i32 = 0;
pub const CONTROL_EXIT: i32 = 1;

/// Center value reported by the joystick axes.
pub const JOY_CENTER: i32 = 2048;

/// Common RGB565 colors and a constructor for arbitrary ones.
pub mod color {
    use super::Color;

    pub const BLACK: Color = 0x0000;
    pub const WHITE: Color = 0xFFFF;
    pub const RED: Color = 0xF800;
    pub const GREEN: Color = 0x07E0;
    pub const BLUE: Color = 0x001F;
    pub const CYAN: Color = 0x07FF;
    pub const MAGENTA: Color = 0xF81F;
    pub const YELLOW: Color = 0xFFE0;
    pub const ORANGE: Color = 0xFD20;
    pub const GRAY: Color = 0x8410;

    /// Builds an RGB565 color from 8-bit components.
    pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
        (((r as u16) & 0xF8) << 8) | (((g as u16) & 0xFC) << 3) | (((b as u16) & 0xF8) >> 3)
    }
}

/// A point in display coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// A size in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub w: i32,
    pub h: i32,
}

impl Size {
    pub const fn new(w: i32, h: i32) -> Self {
        Self { w, h }
    }
}

/// An axis-aligned rectangle in display coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    /// Fills the rectangle with `color`.
    pub fn fill(self, color: Color) {
        fill_rect(self.x, self.y, self.w, self.h, color);
    }

    /// Draws a one-pixel outline around the rectangle.
    pub fn stroke(self, color: Color) {
        stroke_rect(self.x, self.y, self.w, self.h, color);
    }

    /// Shrinks the rectangle by `amount` pixels on every side.
    pub const fn inset(self, amount: i32) -> Self {
        Self {
            x: self.x + amount,
            y: self.y + amount,
            w: self.w - amount * 2,
            h: self.h - amount * 2,
        }
    }

    pub const fn contains(self, point: Point) -> bool {
        point.x >= self.x
            && point.y >= self.y
            && point.x < self.x + self.w
            && point.y < self.y + self.h
    }
}

/// A button on the console.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Up,
    Down,
    Left,
    Right,
    Select,
    Back,
    Menu,
}

impl Button {
    /// Raw bit used by the host ABI.
    pub const fn bit(self) -> i32 {
        match self {
            Button::Up => BTN_UP,
            Button::Down => BTN_DOWN,
            Button::Left => BTN_LEFT,
            Button::Right => BTN_RIGHT,
            Button::Select => BTN_SELECT,
            Button::Back => BTN_BACK,
            Button::Menu => BTN_MENU,
        }
    }
}

/// A set of buttons returned by the host.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Buttons(i32);

impl Buttons {
    pub const fn from_bits(bits: i32) -> Self {
        Self(bits)
    }

    pub const fn bits(self) -> i32 {
        self.0
    }

    pub const fn contains(self, bit: i32) -> bool {
        self.0 & bit != 0
    }

    pub const fn contains_button(self, button: Button) -> bool {
        self.contains(button.bit())
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

impl core::ops::BitOr for Buttons {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

impl core::ops::BitAnd for Buttons {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self {
        Self(self.0 & rhs.0)
    }
}

/// One input frame: currently held buttons, freshly pressed buttons and the
/// raw joystick axes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Input {
    /// Buttons held down during this frame.
    pub buttons: Buttons,
    /// Buttons that transitioned from released to held this frame.
    pub pressed: Buttons,
    /// Raw joystick X axis (`0..=4095`, center is [`JOY_CENTER`]).
    pub joy_x: i32,
    /// Raw joystick Y axis (`0..=4095`, center is [`JOY_CENTER`]).
    pub joy_y: i32,
}

impl Input {
    /// Samples the host input state.
    pub fn read() -> Self {
        Self {
            buttons: Buttons::from_bits(buttons()),
            pressed: Buttons::from_bits(pressed()),
            joy_x: joy_x(),
            joy_y: joy_y(),
        }
    }

    /// Whether the button is currently held.
    pub const fn held(&self, button: Button) -> bool {
        self.buttons.contains_button(button)
    }

    /// Whether the button was pressed during this frame.
    pub const fn just_pressed(&self, button: Button) -> bool {
        self.pressed.contains_button(button)
    }

    /// Joystick position as a signed offset from the center in `-2048..=2047`.
    pub const fn joystick(&self) -> (i32, i32) {
        (self.joy_x - JOY_CENTER, self.joy_y - JOY_CENTER)
    }

    /// Edge-triggered + repeat navigation helper for menus.
    ///
    /// Returns the direction that should move the cursor this frame. A fresh
    /// press fires immediately, then repeats every `repeat` frames while held.
    pub fn navigation(&self, state: &mut Navigation, repeat: u8) -> Option<Direction> {
        let direction = if self.just_pressed(Button::Up) || self.held(Button::Up) {
            Direction::Up
        } else if self.just_pressed(Button::Down) || self.held(Button::Down) {
            Direction::Down
        } else if self.just_pressed(Button::Left) || self.held(Button::Left) {
            Direction::Left
        } else if self.just_pressed(Button::Right) || self.held(Button::Right) {
            Direction::Right
        } else {
            state.ticks = 0;
            return None;
        };

        let edge = match direction {
            Direction::Up => self.just_pressed(Button::Up),
            Direction::Down => self.just_pressed(Button::Down),
            Direction::Left => self.just_pressed(Button::Left),
            Direction::Right => self.just_pressed(Button::Right),
        };

        if edge {
            state.ticks = 0;
            Some(direction)
        } else {
            state.ticks = state.ticks.saturating_add(1);
            if state.ticks >= repeat.max(1) {
                state.ticks = 0;
                Some(direction)
            } else {
                None
            }
        }
    }
}

/// Cursor movement direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

impl Direction {
    pub const fn button(self) -> Button {
        match self {
            Direction::Up => Button::Up,
            Direction::Down => Button::Down,
            Direction::Left => Button::Left,
            Direction::Right => Button::Right,
        }
    }

    /// Unit movement on the X axis.
    pub const fn dx(self) -> i32 {
        match self {
            Direction::Left => -1,
            Direction::Right => 1,
            _ => 0,
        }
    }

    /// Unit movement on the Y axis.
    pub const fn dy(self) -> i32 {
        match self {
            Direction::Up => -1,
            Direction::Down => 1,
            _ => 0,
        }
    }
}

/// Repeat state for [`Input::navigation`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Navigation {
    ticks: u8,
}

/// Result of a game's `update` tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Control {
    Continue = CONTROL_CONTINUE,
    /// Leave the game and return to the launcher menu.
    Exit = CONTROL_EXIT,
}

/// Interface implemented by a WASM game.
pub trait Game {
    /// Called once before a session starts. The default does nothing.
    fn init(&mut self) {}

    /// Called once per frame. Return [`Control::Exit`] to go back to the menu.
    fn update(&mut self) -> Control;

    /// Called after `update` to draw the current frame.
    fn render(&mut self);
}

/// Storage for a game instance in a `static`.
///
/// The console runs exactly one game on a single thread, so this is our
/// building block for a `static mut`-free game entry point.
pub struct GameState<T> {
    value: core::cell::UnsafeCell<T>,
}

// SAFETY: WASM modules are instantiated once and their exports are called
// sequentially from the single-threaded firmware.
unsafe impl<T> Sync for GameState<T> {}

impl<T> GameState<T> {
    pub const fn new(value: T) -> Self {
        Self {
            value: core::cell::UnsafeCell::new(value),
        }
    }

    /// # Safety
    ///
    /// Callers must guarantee exclusive access, as with `&mut static`.
    #[allow(clippy::mut_from_ref)]
    pub unsafe fn get_mut(&self) -> &mut T {
        unsafe { &mut *self.value.get() }
    }
}

/// Aborts the current game, used by [`panic_handler!`].
#[cfg(target_arch = "wasm32")]
pub fn abort() -> ! {
    core::arch::wasm32::unreachable()
}

/// Aborts the current game, used by [`panic_handler!`].
#[cfg(not(target_arch = "wasm32"))]
pub fn abort() -> ! {
    panic!("console-api game aborted")
}

/// Installs the panic handler a `no_std` game needs.
#[macro_export]
macro_rules! panic_handler {
    () => {
        #[panic_handler]
        fn __console_api_panic(_info: &core::panic::PanicInfo) -> ! {
            $crate::abort()
        }
    };
}

/// Implements the `init`/`update`/`render` WASM exports for a [`Game`] type.
///
/// ```ignore
/// console_api::game!(Snake = Snake::new());
/// ```
#[macro_export]
macro_rules! game {
    ($ty:ty = $init:expr) => {
        static __CONSOLE_GAME: $crate::GameState<$ty> = $crate::GameState::new($init);

        #[unsafe(no_mangle)]
        pub extern "C" fn init() {
            // SAFETY: the host calls game exports sequentially on one thread.
            unsafe { <$ty as $crate::Game>::init(__CONSOLE_GAME.get_mut()) }
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn update() -> i32 {
            // SAFETY: the host calls game exports sequentially on one thread.
            unsafe { <$ty as $crate::Game>::update(__CONSOLE_GAME.get_mut()) as i32 }
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn render() {
            // SAFETY: the host calls game exports sequentially on one thread.
            unsafe { <$ty as $crate::Game>::render(__CONSOLE_GAME.get_mut()) }
        }
    };
}

/// Raw host imports, available only when compiling for `wasm32`.
///
/// All coordinate/size/color arguments are `i32`; colors are RGB565 values
/// (the upper 16 bits of the `i32` are ignored by the firmware).
#[cfg(target_arch = "wasm32")]
pub mod sys {
    #[link(wasm_import_module = "env")]
    unsafe extern "C" {
        // Drawing
        pub fn clear(color: i32);
        pub fn fill_rect(x: i32, y: i32, w: i32, h: i32, color: i32);
        pub fn stroke_rect(x: i32, y: i32, w: i32, h: i32, color: i32);
        pub fn fill_circle(x: i32, y: i32, radius: i32, color: i32);
        pub fn draw_text(x: i32, y: i32, text_ptr: i32, text_len: i32, color: i32);

        // Input
        pub fn buttons() -> i32;
        pub fn pressed() -> i32;
        pub fn joy_x() -> i32;
        pub fn joy_y() -> i32;

        // Time
        pub fn ticks() -> i32;

        // Network
        pub fn net_request(
            method_ptr: i32,
            method_len: i32,
            url_ptr: i32,
            url_len: i32,
            body_ptr: i32,
            body_len: i32,
        ) -> i32;
        pub fn net_status(id: i32) -> i32;
        pub fn net_response_len(id: i32) -> i32;
        pub fn net_read_response(id: i32, out_ptr: i32, max: i32) -> i32;
        pub fn net_abort(id: i32) -> i32;
    }
}

// ---------------------------------------------------------------------------
// Drawing
// ---------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
pub fn clear(color: Color) {
    unsafe { sys::clear(color as i32) }
}

#[cfg(target_arch = "wasm32")]
pub fn fill_rect(x: i32, y: i32, w: i32, h: i32, color: Color) {
    unsafe { sys::fill_rect(x, y, w, h, color as i32) }
}

#[cfg(target_arch = "wasm32")]
pub fn stroke_rect(x: i32, y: i32, w: i32, h: i32, color: Color) {
    unsafe { sys::stroke_rect(x, y, w, h, color as i32) }
}

#[cfg(target_arch = "wasm32")]
pub fn fill_circle(x: i32, y: i32, radius: i32, color: Color) {
    unsafe { sys::fill_circle(x, y, radius, color as i32) }
}

#[cfg(target_arch = "wasm32")]
pub fn draw_text(x: i32, y: i32, text: &str, color: Color) {
    unsafe { sys::draw_text(x, y, text.as_ptr() as i32, text.len() as i32, color as i32) }
}

/// No-op stub for non-WASM builds (IDE, tests).
#[cfg(not(target_arch = "wasm32"))]
pub fn clear(_color: Color) {}

/// No-op stub for non-WASM builds (IDE, tests).
#[cfg(not(target_arch = "wasm32"))]
pub fn fill_rect(_x: i32, _y: i32, _w: i32, _h: i32, _color: Color) {}

/// No-op stub for non-WASM builds (IDE, tests).
#[cfg(not(target_arch = "wasm32"))]
pub fn stroke_rect(_x: i32, _y: i32, _w: i32, _h: i32, _color: Color) {}

/// No-op stub for non-WASM builds (IDE, tests).
#[cfg(not(target_arch = "wasm32"))]
pub fn fill_circle(_x: i32, _y: i32, _radius: i32, _color: Color) {}

/// No-op stub for non-WASM builds (IDE, tests).
#[cfg(not(target_arch = "wasm32"))]
pub fn draw_text(_x: i32, _y: i32, _text: &str, _color: Color) {}

// ---------------------------------------------------------------------------
// Input
// ---------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
pub fn buttons() -> i32 {
    unsafe { sys::buttons() }
}

#[cfg(target_arch = "wasm32")]
pub fn pressed() -> i32 {
    unsafe { sys::pressed() }
}

#[cfg(target_arch = "wasm32")]
pub fn joy_x() -> i32 {
    unsafe { sys::joy_x() }
}

#[cfg(target_arch = "wasm32")]
pub fn joy_y() -> i32 {
    unsafe { sys::joy_y() }
}

#[cfg(target_arch = "wasm32")]
pub fn ticks() -> i32 {
    unsafe { sys::ticks() }
}

/// Stub for non-WASM builds: no buttons are held.
#[cfg(not(target_arch = "wasm32"))]
pub fn buttons() -> i32 {
    0
}

/// Stub for non-WASM builds: no buttons are pressed.
#[cfg(not(target_arch = "wasm32"))]
pub fn pressed() -> i32 {
    0
}

/// Stub for non-WASM builds: joystick centered.
#[cfg(not(target_arch = "wasm32"))]
pub fn joy_x() -> i32 {
    JOY_CENTER
}

/// Stub for non-WASM builds: joystick centered.
#[cfg(not(target_arch = "wasm32"))]
pub fn joy_y() -> i32 {
    JOY_CENTER
}

/// Stub for non-WASM builds: clock does not advance.
#[cfg(not(target_arch = "wasm32"))]
pub fn ticks() -> i32 {
    0
}

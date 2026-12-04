use mako_render::{Ui, rgb, rgba};

use crate::font::BitmapFont;
use crate::widgets::Rect;

pub const HEIGHT: f32 = 28.0;
pub const GAP: f32 = 6.0;
pub const GOLD: u32 = 0xf5c542;
const COIN: f32 = 16.0;
const PAD_LEFT: f32 = 6.0;
const PAD_RIGHT: f32 = 10.0;
const GOLD_DARK: u32 = 0xa8780a;
const GOLD_LIGHT: u32 = 0xffe58a;
const TEXT: u32 = 0xffe9a8;
const TOAST_PAD: f32 = 8.0;

pub fn rect(right: f32, y: f32, text_w: f32) -> Rect {
    let w = PAD_LEFT + COIN + GAP + text_w + PAD_RIGHT;
    Rect::new((right - w).max(0.0), y, w, HEIGHT)
}

fn coin(ui: &mut Ui, x: f32, y: f32) {
    let radius = COIN / 2.0;
    ui.rect(x, y, COIN, COIN, rgb(GOLD), radius);
    ui.stroke(x, y, COIN, COIN, rgb(GOLD_DARK), radius, 1.0);
    ui.rect(
        x + 4.0,
        y + 4.0,
        COIN - 8.0,
        COIN - 8.0,
        rgb(GOLD_LIGHT),
        2.0,
    );
}

pub fn draw(ui: &mut Ui, font: &BitmapFont, rect: Rect, text: &str) {
    ui.rect(
        rect.x,
        rect.y,
        rect.w,
        HEIGHT,
        rgba(0x111317, 0.72),
        HEIGHT / 2.0,
    );
    ui.stroke(
        rect.x,
        rect.y,
        rect.w,
        HEIGHT,
        rgba(GOLD, 0.55),
        HEIGHT / 2.0,
        1.0,
    );
    coin(ui, rect.x + PAD_LEFT, rect.y + (HEIGHT - COIN) / 2.0);
    let text_x = rect.x + PAD_LEFT + COIN + GAP;
    font.draw(ui, text_x, rect.y + (HEIGHT - 8.0) / 2.0, text, rgb(TEXT));
}

pub fn toast_rect(right: f32, y: f32, text_w: f32) -> Rect {
    let w = text_w + TOAST_PAD * 2.0;
    Rect::new((right - w).max(0.0), y, w, 20.0)
}

pub fn draw_toast(ui: &mut Ui, font: &BitmapFont, rect: Rect, text: &str) {
    ui.rect(rect.x, rect.y, rect.w, rect.h, rgba(0x111317, 0.85), 4.0);
    ui.stroke(rect.x, rect.y, rect.w, rect.h, rgba(GOLD, 0.8), 4.0, 1.0);
    font.draw(
        ui,
        rect.x + TOAST_PAD,
        rect.y + (rect.h - 8.0) / 2.0,
        text,
        rgb(TEXT),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pill_ends_at_the_right_edge_it_is_given() {
        let pill = rect(300.0, 4.0, 30.0);
        assert_eq!(pill.x + pill.w, 300.0);
        assert_eq!(pill.y, 4.0);
        assert_eq!(pill.h, HEIGHT);
    }

    #[test]
    fn a_narrow_screen_keeps_the_pill_and_toast_on_screen() {
        assert_eq!(rect(10.0, 4.0, 60.0).x, 0.0);
        assert_eq!(toast_rect(10.0, 4.0, 200.0).x, 0.0);
    }

    #[test]
    fn the_toast_is_wider_than_its_text() {
        let toast = toast_rect(400.0, 40.0, 120.0);
        assert_eq!(toast.x + toast.w, 400.0);
        assert!(toast.w > 120.0);
    }
}

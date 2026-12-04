use mako_render::{Color, Ui, Weight, rgb};

use super::locker::CapeRow;
use super::{GAP, Hit, ModMenu, STORE_CLAIM_H, STORE_CLAIM_W, STORE_SIDE_W, TEXT, alpha, fit};
use crate::cosmetics::CapeChoice;
use crate::store::{Item, Offer};
use crate::widgets::Rect;

const BAR_H: f32 = 14.0;
const ROW_HEIGHT: f32 = 30.0;
const HERO_MIN_H: f32 = 48.0;
const HERO_MAX_H: f32 = 90.0;
const HERO_SHARE: f32 = 0.27;
const COIN: u32 = 0xf5c542;
const COIN_RIM: u32 = 0xc98f12;
const CORNER: f32 = 11.0;

pub(super) fn corner_accents(ui: &mut Ui, rect: Rect, color: Color) {
    for (width, glow) in [(2.6, 0.16), (0.8, 0.9)] {
        let c = alpha(color, glow);
        ui.rect(rect.x, rect.y, CORNER, width, c, 0.0);
        ui.rect(rect.x, rect.y, width, CORNER, c, 0.0);
        ui.rect(
            rect.x + rect.w - CORNER,
            rect.y + rect.h - width,
            CORNER,
            width,
            c,
            0.0,
        );
        ui.rect(
            rect.x + rect.w - width,
            rect.y + rect.h - CORNER,
            width,
            CORNER,
            c,
            0.0,
        );
    }
}

impl ModMenu {
    pub(super) fn draw_store(&mut self, ui: &mut Ui, body: Rect, gui_scale: f32) {
        let items = crate::store::items();
        self.draw_store_bar(ui, Rect::new(body.x, body.y, body.w, BAR_H));
        let mut y = body.y + BAR_H + 7.0;
        let hero_h = (body.h * HERO_SHARE).clamp(HERO_MIN_H, HERO_MAX_H);
        self.draw_store_hero(ui, Rect::new(body.x, y, body.w, hero_h), &items, gui_scale);
        y += hero_h + 9.0;

        ui.text(
            body.x + 1.0,
            y,
            "Redeem a code",
            5.8,
            Weight::SemiBold,
            rgb(TEXT),
        );
        y += ui.line_height(5.8) + 2.0;
        let claim = Rect::new(body.x, y, body.w.min(STORE_CLAIM_W), STORE_CLAIM_H);
        y = self.draw_claim(ui, claim) + 5.0;

        ui.text(body.x + 1.0, y, "Capes", 5.8, Weight::SemiBold, rgb(TEXT));
        y += ui.line_height(5.8) + 3.0;

        let picked = self.store_pick.filter(|&i| i < items.len());
        let list_w = if picked.is_some() {
            (body.w - STORE_SIDE_W - GAP).max(100.0)
        } else {
            body.w
        };
        let list = Rect::new(body.x, y, list_w, (body.y + body.h - y).max(0.0));
        let content = (items.len() as f32 * ROW_HEIGHT - 2.0).max(0.0);
        self.list_scroll.set_max(content - list.h);
        let offset = self.list_scroll.offset();
        self.set_clip(ui, Some(list));
        for (n, item) in items.iter().enumerate() {
            let row = Rect::new(
                list.x,
                list.y + n as f32 * ROW_HEIGHT - offset,
                list.w - 4.0,
                ROW_HEIGHT - 2.0,
            );
            if row.y + row.h < list.y || row.y > list.y + list.h {
                continue;
            }
            self.draw_store_row(ui, row, list, n, item, picked == Some(n), gui_scale);
        }
        self.set_clip(ui, None);
        self.scrollbar(
            ui,
            Rect::new(list.x + list.w - 2.5, list.y, 2.5, list.h),
            self.list_scroll,
            content,
        );
        if let Some(index) = picked {
            let side = Rect::new(
                body.x + body.w - STORE_SIDE_W,
                y,
                STORE_SIDE_W,
                (body.y + body.h - y).max(ROW_HEIGHT * 3.0),
            );
            self.draw_store_side(ui, side, index);
        }
        ui.split_for_models();
    }

    fn draw_store_bar(&self, ui: &mut Ui, bar: Rect) {
        let size = 5.8;
        let ty = bar.y + (bar.h - ui.line_height(size)) / 2.0;
        let mut x = bar.x + 1.0;
        for (i, label) in ["Home", "Explore", "Collections", "Creators"]
            .into_iter()
            .enumerate()
        {
            let w = ui.text_width(label, size, Weight::SemiBold);
            let color = if i == 0 {
                rgb(TEXT)
            } else {
                alpha(self.palette.muted, 0.5)
            };
            ui.text(x, ty, label, size, Weight::SemiBold, color);
            if i == 0 {
                ui.rect(x, bar.y + bar.h - 1.0, w, 1.0, self.palette.accent, 0.5);
            }
            x += w + 14.0;
        }
        let balance = "0";
        let text_w = ui.text_width(balance, size, Weight::SemiBold);
        let coin = 8.0;
        let pill_w = coin + text_w + 15.0;
        let pill = Rect::new(bar.x + bar.w - pill_w, bar.y, pill_w, bar.h);
        ui.rect(
            pill.x,
            pill.y,
            pill.w,
            pill.h,
            self.palette.control,
            pill.h / 2.0,
        );
        let cy = pill.y + pill.h / 2.0;
        ui.rect(
            pill.x + 5.0,
            cy - coin / 2.0,
            coin,
            coin,
            rgb(COIN),
            coin / 2.0,
        );
        let inner = coin * 0.5;
        ui.rect(
            pill.x + 5.0 + (coin - inner) / 2.0,
            cy - inner / 2.0,
            inner,
            inner,
            rgb(COIN_RIM),
            inner / 2.0,
        );
        ui.text(
            pill.x + 5.0 + coin + 3.0,
            pill.y + (pill.h - ui.line_height(size)) / 2.0,
            balance,
            size,
            Weight::SemiBold,
            rgb(TEXT),
        );
    }

    fn draw_store_hero(&mut self, ui: &mut Ui, hero: Rect, items: &[Item], gui_scale: f32) {
        ui.rect(hero.x, hero.y, hero.w, hero.h, self.palette.card, 8.0);
        let tint_w = hero.w * 0.5;
        ui.rect(
            hero.x + hero.w - tint_w,
            hero.y,
            tint_w,
            hero.h,
            alpha(self.palette.accent, 0.08),
            8.0,
        );
        corner_accents(ui, hero, self.palette.accent);
        let Some(item) = items.iter().rev().find(|item| item.cape.is_some()) else {
            return;
        };
        let pad = 12.0;
        let text_w = hero.w * 0.52 - pad;
        let block = ui.line_height(4.4) + ui.line_height(10.0) + ui.line_height(4.8) + 2.0;
        let mut y = hero.y + (hero.h - block) / 2.0;
        ui.text(
            hero.x + pad,
            y,
            "NEW",
            4.4,
            Weight::SemiBold,
            self.palette.accent_text,
        );
        y += ui.line_height(4.4) + 1.0;
        let title = fit(ui, &item.name, 10.0, Weight::SemiBold, text_w);
        ui.text(hero.x + pad, y, &title, 10.0, Weight::SemiBold, rgb(TEXT));
        y += ui.line_height(10.0) + 1.0;
        let about = fit(ui, &item.about, 4.8, Weight::Regular, text_w);
        ui.text(
            hero.x + pad,
            y,
            &about,
            4.8,
            Weight::Regular,
            self.palette.muted,
        );
        if let Some(cape) = item.cape {
            let center = (hero.x + hero.w * 0.77, hero.y + hero.h / 2.0);
            self.float_cape(ui, cape, center, hero.h * 0.86, 0.6, gui_scale);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_store_row(
        &mut self,
        ui: &mut Ui,
        row: Rect,
        view: Rect,
        index: usize,
        item: &Item,
        picked: bool,
        gui_scale: f32,
    ) {
        let owned = item.owned();
        let equipped = owned && item.cape.is_some_and(|c| crate::cosmetics::current() == c);
        let (state, color) = self.store_state(item);
        let price;
        let note: &str = if owned {
            state
        } else {
            match item.offer {
                Offer::Code => "Code",
                Offer::Free => "Free",
                Offer::Coins(amount) => {
                    price = format!("{amount} coins");
                    &price
                }
            }
        };
        let spec = CapeRow {
            hit: Hit::StoreCard(index),
            choice: item.cape.unwrap_or(CapeChoice::NONE),
            name: &item.name,
            status: &item.about,
            status_color: alpha(self.palette.muted, 0.8),
            note: Some((note, color)),
            selected: picked,
            equipped,
            open: owned,
            phase: index as f32 * 1.7,
        };
        self.draw_cape_row(ui, row, view, &spec, gui_scale);
    }
}

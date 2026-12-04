use std::borrow::Cow;
use std::sync::Arc;

use mako_render::{Color, Ui, Weight, rgb};

use super::locker::{
    COIN, COIN_RIM, CapeRow, Pill, PillIcon, ROW_HEIGHT, category_icon, pill_width,
};
use super::{
    Hit, ModMenu, STORE_BUTTON_H, STORE_CLAIM_H, STORE_CLAIM_W, StoreView, TEXT, alpha, fit, wrap,
};
use crate::cosmetics::{CapeChoice, ItemMeta, Source};
use crate::mod_preview::LockerPreview;
use crate::store::{Item, Offer};
use crate::widgets::Rect;

struct Entry {
    name: Arc<str>,
    about: Arc<str>,
    offer: Offer,
    cape: Option<CapeChoice>,
    hat: Option<Arc<str>>,
    owned: bool,
    equipped: bool,
    meta: Option<ItemMeta>,
    short: Arc<str>,
}

fn entry_total(items: &[Item]) -> usize {
    items.len() + crate::model_cosmetics::items().len()
}

fn entry_at(items: &[Item], index: usize) -> Option<Entry> {
    if let Some(item) = items.get(index) {
        let owned = item.owned();
        let short = match item.cape {
            Some(cape) if owned => cape.hint(),
            Some(cape) => cape.locked_hint(),
            None => Arc::from(item.note()),
        };
        return Some(Entry {
            name: item.name.clone(),
            about: item.about.clone(),
            offer: item.offer,
            cape: item.cape,
            hat: None,
            owned,
            equipped: owned && item.cape.is_some_and(|c| crate::cosmetics::current() == c),
            meta: item.cape.and_then(|cape| cape.meta()),
            short,
        });
    }
    let hats = crate::model_cosmetics::items();
    let hat = hats.get(index.checked_sub(items.len())?)?;
    let owned = crate::cosmetics::owned().is_some_and(|owned| owned.has(&hat.item));
    let offer = match (hat.meta.source, hat.meta.price_coins) {
        (Source::Coins, Some(price)) => Offer::Coins(price),
        (Source::Free, _) => Offer::Free,
        _ => Offer::Code,
    };
    Some(Entry {
        name: hat.label.clone(),
        about: hat.about.clone(),
        offer,
        cape: None,
        hat: Some(hat.item.clone()),
        owned,
        equipped: crate::model_cosmetics::effective_hat().as_deref() == Some(&*hat.item),
        meta: Some(hat.meta.clone()),
        short: if owned {
            hat.hint.clone()
        } else {
            hat.locked.clone()
        },
    })
}

const BAR_H: f32 = 14.0;
const ROW_GAP: f32 = 4.0;
const TWO_COLUMNS_W: f32 = 270.0;
const HERO_MIN_H: f32 = 64.0;
const HERO_MAX_H: f32 = 96.0;
const CORNER: f32 = 11.0;
const CORNER_INSET: f32 = 3.0;
const CELL_W: f32 = 58.0;
const CELL_THUMB: f32 = 32.0;
const TABS: [&str; 4] = ["Home", "Explore", "Collections", "Creators"];
const SOON: [(&str, usize); 5] = [
    ("Wings", 1),
    ("Bodywear", 5),
    ("Pets", 4),
    ("Emotes", 3),
    ("Auras", 4),
];
const EARN: [(&str, &str); 5] = [
    (
        "Daily reward",
        "Open Mako every day. Your streak grows, and so does the reward.",
    ),
    (
        "Playing time",
        "Earn coins while you play. A daily cap keeps it fair for everyone.",
    ),
    (
        "Bug reports",
        "Report a bug on GitHub or Discord and we send you coins.",
    ),
    (
        "Creator codes",
        "Use the code of a creator you like to get coins and support them.",
    ),
    (
        "Events",
        "Join Mako events for bonus coins and limited capes.",
    ),
];

pub(super) fn corner_accents(ui: &mut Ui, rect: Rect, color: Color) {
    let rect = Rect::new(
        rect.x + CORNER_INSET,
        rect.y + CORNER_INSET,
        rect.w - 2.0 * CORNER_INSET,
        rect.h - 2.0 * CORNER_INSET,
    );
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

fn coin(ui: &mut Ui, (cx, cy): (f32, f32), d: f32) {
    ui.rect(cx - d / 2.0, cy - d / 2.0, d, d, rgb(COIN), d / 2.0);
    let inner = d * 0.5;
    ui.rect(
        cx - inner / 2.0,
        cy - inner / 2.0,
        inner,
        inner,
        rgb(COIN_RIM),
        inner / 2.0,
    );
}

impl ModMenu {
    pub(super) fn draw_store(&mut self, ui: &mut Ui, body: Rect, gui_scale: f32) {
        let items = crate::store::items();
        self.draw_store_bar(ui, Rect::new(body.x, body.y, body.w, BAR_H));
        let view = Rect::new(
            body.x,
            body.y + BAR_H + 7.0,
            body.w,
            (body.h - BAR_H - 7.0).max(0.0),
        );
        match self.store_view {
            StoreView::Home => self.draw_store_home(ui, view, &items, gui_scale),
            StoreView::Explore => self.draw_store_explore(ui, view, &items, gui_scale),
            StoreView::Collections => self.draw_store_empty(
                ui,
                view,
                "No collections yet",
                "Themed sets of capes will show up here.",
            ),
            StoreView::Creators => self.draw_store_empty(
                ui,
                view,
                "No creators yet",
                "Creators who make capes for Mako will show up here.",
            ),
            StoreView::Detail(index) => {
                self.draw_store_detail(ui, view, &items, index, gui_scale);
            }
            StoreView::Coins => self.draw_store_coins(ui, view),
        }
        ui.split_for_models();
    }

    fn draw_store_bar(&mut self, ui: &mut Ui, bar: Rect) {
        let size = 5.8;
        let ty = bar.y + (bar.h - ui.line_height(size)) / 2.0;
        let mut x = bar.x + 1.0;
        let active = match self.store_view {
            StoreView::Home => Some(0),
            StoreView::Explore => Some(1),
            StoreView::Collections => Some(2),
            StoreView::Creators => Some(3),
            _ => None,
        };
        for (i, label) in TABS.into_iter().enumerate() {
            let hit = Hit::StoreTab(i);
            let w = ui.text_width(label, size, Weight::SemiBold);
            let rect = Rect::new(x - 3.0, bar.y, w + 6.0, bar.h);
            let on = active == Some(i);
            let color = if on || self.is_hovered(hit) {
                rgb(TEXT)
            } else {
                self.palette.muted
            };
            ui.text(x, ty, label, size, Weight::SemiBold, color);
            if on {
                ui.rect(x, bar.y + bar.h - 1.0, w, 1.0, self.palette.accent, 0.5);
            }
            if self.is_focused(hit) {
                super::outline(ui, rect, self.palette.accent, 3.0);
            }
            self.push(rect, hit);
            x += w + 14.0;
        }
        let balance = "0";
        let text_w = ui.text_width(balance, size, Weight::SemiBold);
        let d = 8.0;
        let pill_w = d + text_w + 15.0;
        let pill = Rect::new(bar.x + bar.w - pill_w, bar.y, pill_w, bar.h);
        let hit = Hit::StoreCoins;
        let fill = if self.is_hovered(hit) {
            self.palette.control_hover
        } else {
            self.palette.control
        };
        ui.rect(pill.x, pill.y, pill.w, pill.h, fill, pill.h / 2.0);
        coin(ui, (pill.x + 5.0 + d / 2.0, pill.y + pill.h / 2.0), d);
        ui.text(
            pill.x + 8.0 + d,
            pill.y + (pill.h - ui.line_height(size)) / 2.0,
            balance,
            size,
            Weight::SemiBold,
            rgb(TEXT),
        );
        if self.is_focused(hit) {
            super::outline(ui, pill, self.palette.accent, pill.h / 2.0);
        }
        self.push(pill, hit);
    }

    fn section_label(&self, ui: &mut Ui, x: f32, y: f32, text: &str) -> f32 {
        ui.text(x + 1.0, y, text, 5.8, Weight::SemiBold, rgb(TEXT));
        y + ui.line_height(5.8) + 4.0
    }

    fn finish_scroll(&mut self, ui: &mut Ui, view: Rect, end: f32, offset: f32) {
        self.set_clip(ui, None);
        let content = end + offset - view.y;
        self.list_scroll.set_max(content - view.h);
        self.scrollbar(
            ui,
            Rect::new(view.x + view.w - 2.5, view.y, 2.5, view.h),
            self.list_scroll,
            content,
        );
    }

    fn draw_store_home(&mut self, ui: &mut Ui, view: Rect, items: &[Item], gui_scale: f32) {
        let offset = self.list_scroll.offset();
        let top = view.y - offset;
        self.set_clip(ui, Some(view));
        let hero_h = (view.h * 0.4).clamp(HERO_MIN_H, HERO_MAX_H);
        let hero = Rect::new(view.x, top, view.w - 4.0, hero_h);
        self.draw_store_hero(ui, hero, view, items, gui_scale);
        let mut y = top + hero_h + 12.0;
        y = self.section_label(ui, view.x, y, "Categories");
        y = self.draw_store_categories(ui, view, y, items, gui_scale) + 12.0;
        y = self.section_label(ui, view.x, y, "Redeem a code");
        let claim = Rect::new(view.x, y, (view.w - 4.0).min(STORE_CLAIM_W), STORE_CLAIM_H);
        let message_h = ui.line_height(5.0) + 2.0;
        if claim.y >= view.y && claim.y + claim.h + message_h <= view.y + view.h {
            y = self.draw_claim(ui, claim);
            self.set_clip(ui, Some(view));
        } else {
            y = claim.y + claim.h + message_h;
        }
        y += 12.0;
        let label_h = ui.line_height(5.8) + 4.0;
        if offset >= 0.5 || y + label_h + ROW_HEIGHT <= view.y + view.h {
            self.section_label(ui, view.x, y, "All capes");
        }
        y += label_h;
        y = self.draw_store_rows(ui, view, y, items, gui_scale);
        self.finish_scroll(ui, view, y, offset);
    }

    fn draw_store_explore(&mut self, ui: &mut Ui, view: Rect, items: &[Item], gui_scale: f32) {
        let offset = self.list_scroll.offset();
        let top = view.y - offset;
        self.set_clip(ui, Some(view));
        let size = 5.8;
        let mut x = view.x + 1.0;
        ui.text(x, top, "Capes", size, Weight::SemiBold, rgb(TEXT));
        let w = ui.text_width("Capes", size, Weight::SemiBold);
        ui.rect(
            x,
            top + ui.line_height(size),
            w,
            1.0,
            self.palette.accent,
            0.5,
        );
        x += w + 14.0;
        ui.text(x, top, "Hats", size, Weight::SemiBold, rgb(TEXT));
        x += ui.text_width("Hats", size, Weight::SemiBold) + 14.0;
        for (label, _) in SOON {
            ui.text(
                x,
                top,
                label,
                size,
                Weight::SemiBold,
                alpha(self.palette.muted, 0.4),
            );
            x += ui.text_width(label, size, Weight::SemiBold) + 14.0;
        }
        let y = top + ui.line_height(size) + 9.0;
        let end = self.draw_store_rows(ui, view, y, items, gui_scale);
        self.finish_scroll(ui, view, end, offset);
    }

    fn draw_store_empty(&self, ui: &mut Ui, view: Rect, title: &str, text: &str) {
        let cx = view.x + view.w / 2.0;
        let mut y = view.y + view.h * 0.3;
        for (line, size, weight, color) in [
            (title, 7.4, Weight::SemiBold, rgb(TEXT)),
            (text, 5.2, Weight::Regular, self.palette.muted),
        ] {
            let line = fit(ui, line, size, weight, view.w);
            let w = ui.text_width(&line, size, weight);
            ui.text(cx - w / 2.0, y, &line, size, weight, color);
            y += ui.line_height(size) + 3.0;
        }
    }

    fn draw_store_hero(
        &mut self,
        ui: &mut Ui,
        hero: Rect,
        view: Rect,
        items: &[Item],
        gui_scale: f32,
    ) {
        let visible = hero.y + hero.h > view.y && hero.y < view.y + view.h;
        if !visible {
            return;
        }
        ui.rect(hero.x, hero.y, hero.w, hero.h, self.palette.card, 8.0);
        let tint_w = hero.w * 0.46;
        ui.rect(
            hero.x + hero.w - tint_w,
            hero.y,
            tint_w,
            hero.h,
            alpha(self.palette.accent, 0.09),
            8.0,
        );
        corner_accents(ui, hero, self.palette.accent);
        let Some((index, item)) = items
            .iter()
            .enumerate()
            .rev()
            .find(|(_, item)| item.cape.is_some())
        else {
            return;
        };
        let hit = Hit::StoreCard(index);
        if self.is_hovered(hit) {
            ui.stroke(
                hero.x,
                hero.y,
                hero.w,
                hero.h,
                self.palette.accent,
                8.0,
                0.8,
            );
        }
        let pad = 16.0;
        let text_w = hero.w * 0.5 - pad;
        let (tag, title, body) = (4.6, 12.0, 5.0);
        let lines = wrap(ui, &item.about, body, text_w);
        let shown = lines.len().min(2);
        let block =
            ui.line_height(tag) + ui.line_height(title) + 3.0 + shown as f32 * ui.line_height(body);
        let mut y = hero.y + (hero.h - block) / 2.0;
        ui.text(
            hero.x + pad,
            y,
            "NEW",
            tag,
            Weight::SemiBold,
            self.palette.accent_text,
        );
        y += ui.line_height(tag);
        let name = fit(ui, &item.name, title, Weight::SemiBold, text_w);
        ui.text(hero.x + pad, y, &name, title, Weight::SemiBold, rgb(TEXT));
        y += ui.line_height(title) + 3.0;
        for (n, line) in lines.iter().take(2).enumerate() {
            let line = if n == 1 && lines.len() > 2 {
                fit(ui, &format!("{line}..."), body, Weight::Regular, text_w)
            } else {
                line.clone()
            };
            ui.text(
                hero.x + pad,
                y,
                &line,
                body,
                Weight::Regular,
                self.palette.muted,
            );
            y += ui.line_height(body);
        }
        if let Some(cape) = item.cape {
            let h = hero.h * 0.9;
            let rect = Rect::new(
                hero.x + hero.w * 0.74 - h * 0.4,
                hero.y + (hero.h - h) / 2.0,
                h * 0.8,
                h,
            );
            self.cape_thumb(ui, cape, rect, view, 0.6, gui_scale, true);
        }
        self.push(hero, hit);
    }

    fn draw_store_categories(
        &mut self,
        ui: &mut Ui,
        view: Rect,
        y: f32,
        items: &[Item],
        gui_scale: f32,
    ) -> f32 {
        let (name_size, sub_size) = (5.4, 4.2);
        let height = CELL_THUMB + 4.0 + ui.line_height(name_size) + ui.line_height(sub_size);
        let cape = items.iter().rev().find_map(|item| item.cape);
        let hats = crate::model_cosmetics::items();
        let mut x = view.x;
        let ty = y + CELL_THUMB + 4.0;
        for (n, label) in ["Capes", "Hats"].into_iter().enumerate() {
            let live = Rect::new(x, y, CELL_W, height);
            let thumb = Rect::new(
                x + (CELL_W - CELL_THUMB * 0.8) / 2.0,
                y,
                CELL_THUMB * 0.8,
                CELL_THUMB,
            );
            if n == 0 {
                if let Some(cape) = cape {
                    self.cape_thumb(ui, cape, thumb, view, 1.3, gui_scale, true);
                }
            } else if let Some(hat) = hats.first() {
                let key = hat.item.clone();
                let big = Rect::new(thumb.x - 8.0, thumb.y - 8.0, thumb.w + 16.0, thumb.h + 16.0);
                self.hat_thumb(ui, &key, big, view, (2.2, false), gui_scale);
            }
            let hit = Hit::StoreTab(if n == 0 { 1 } else { 4 });
            let color = if self.is_hovered(hit) {
                self.palette.accent_text
            } else {
                rgb(TEXT)
            };
            let label_w = ui.text_width(label, name_size, Weight::SemiBold);
            ui.text(
                x + (CELL_W - label_w) / 2.0,
                ty,
                label,
                name_size,
                Weight::SemiBold,
                color,
            );
            let count = if n == 0 { items.len() } else { hats.len() };
            let sub = format!("{count} items");
            let sub_w = ui.text_width(&sub, sub_size, Weight::Regular);
            ui.text(
                x + (CELL_W - sub_w) / 2.0,
                ty + ui.line_height(name_size),
                &sub,
                sub_size,
                Weight::Regular,
                self.palette.muted,
            );
            self.push(live, hit);
            x += CELL_W;
        }
        let dim = alpha(self.palette.muted, 0.45);
        for (label, kind) in SOON {
            category_icon(ui, kind, (x + CELL_W / 2.0, y + CELL_THUMB / 2.0), 9.0, dim);
            let label_w = ui.text_width(label, name_size, Weight::SemiBold);
            ui.text(
                x + (CELL_W - label_w) / 2.0,
                ty,
                label,
                name_size,
                Weight::SemiBold,
                dim,
            );
            let sub_w = ui.text_width("soon", sub_size, Weight::Regular);
            ui.text(
                x + (CELL_W - sub_w) / 2.0,
                ty + ui.line_height(name_size),
                "soon",
                sub_size,
                Weight::Regular,
                alpha(self.palette.muted, 0.35),
            );
            x += CELL_W;
        }
        y + height
    }

    fn offer_pill(&self, entry: &Entry) -> (Cow<'static, str>, Color, PillIcon) {
        let accent = self.palette.accent_text;
        if entry.equipped {
            return (Cow::Borrowed("Equipped"), accent, PillIcon::Check);
        }
        if entry.owned {
            return (Cow::Borrowed("Owned"), accent, PillIcon::Check);
        }
        match entry.offer {
            Offer::Code => (Cow::Borrowed("Code"), self.palette.muted, PillIcon::Lock),
            Offer::Free => (Cow::Borrowed("Free"), accent, PillIcon::Check),
            Offer::Coins(amount) => (Cow::Owned(amount.to_string()), rgb(COIN), PillIcon::Coin),
        }
    }

    fn draw_store_rows(
        &mut self,
        ui: &mut Ui,
        view: Rect,
        y: f32,
        items: &[Item],
        gui_scale: f32,
    ) -> f32 {
        let columns = if view.w >= TWO_COLUMNS_W { 2 } else { 1 };
        let row_w = (view.w - 4.0 - (columns - 1) as f32 * ROW_GAP) / columns as f32;
        let total = entry_total(items);
        for n in 0..total {
            let row = Rect::new(
                view.x + (n % columns) as f32 * (row_w + ROW_GAP),
                y + (n / columns) as f32 * (ROW_HEIGHT + ROW_GAP),
                row_w,
                ROW_HEIGHT,
            );
            let cut = self.list_scroll.offset() < 0.5 && row.y + row.h > view.y + view.h;
            if cut || row.y + row.h < view.y || row.y > view.y + view.h {
                continue;
            }
            let Some(entry) = entry_at(items, n) else {
                continue;
            };
            let (text, color, icon) = self.offer_pill(&entry);
            let spec = CapeRow {
                hit: Hit::StoreCard(n),
                choice: entry.cape.unwrap_or(CapeChoice::NONE),
                name: &entry.name,
                status: &entry.short,
                status_color: alpha(self.palette.muted, 0.8),
                pill: Some(Pill {
                    text: &text,
                    color,
                    icon,
                }),
                hat: entry.hat.clone(),
                selected: false,
                equipped: entry.equipped,
                open: entry.owned,
                phase: n as f32 * 1.7,
            };
            self.draw_cape_row(ui, row, view, &spec, gui_scale);
        }
        y + total.div_ceil(columns) as f32 * (ROW_HEIGHT + ROW_GAP) - ROW_GAP
    }

    fn back_link(&mut self, ui: &mut Ui, x: f32, y: f32) {
        let hit = Hit::StoreBack;
        let size = 5.4;
        let w = ui.text_width("< Back", size, Weight::SemiBold);
        let rect = Rect::new(x - 2.0, y - 1.0, w + 4.0, ui.line_height(size) + 2.0);
        let color = if self.is_hovered(hit) {
            rgb(TEXT)
        } else {
            self.palette.muted
        };
        ui.text(x, y, "< Back", size, Weight::SemiBold, color);
        if self.is_focused(hit) {
            super::outline(ui, rect, self.palette.accent, 3.0);
        }
        self.push(rect, hit);
    }

    fn draw_store_detail(
        &mut self,
        ui: &mut Ui,
        view: Rect,
        items: &[Item],
        index: usize,
        gui_scale: f32,
    ) {
        self.back_link(ui, view.x + 1.0, view.y);
        let Some(item) = entry_at(items, index) else {
            return;
        };
        let top = view.y + ui.line_height(5.4) + 6.0;
        let left_w = (view.w * 0.42).floor();
        let toolbar_h = 12.0;
        let model = Rect::new(
            view.x,
            top,
            left_w,
            (view.y + view.h - top - toolbar_h - 6.0).max(0.0),
        );
        if item.cape.is_some() || item.hat.is_some() {
            let hatted = item.hat.is_some() || crate::model_cosmetics::effective_hat().is_some();
            let room = if hatted { 0.78 } else { 0.9 };
            let model_h = (model.h * room).min(model.w * 1.6) * self.store_zoom;
            self.push(model, Hit::LockerStage);
            self.locker_preview = Some(LockerPreview::new(
                ui,
                (model.x + model.w / 2.0, model.y + model.h * 0.96),
                model_h,
                self.locker_yaw,
                item.cape.unwrap_or_else(crate::cosmetics::effective),
                gui_scale,
            ));
            self.preview_hat = item
                .hat
                .clone()
                .or_else(crate::model_cosmetics::effective_hat);
        }
        let buttons = [
            (Hit::PreviewZoom(-1), "-", 14.0),
            (Hit::PreviewZoom(1), "+", 14.0),
            (Hit::PreviewReset, "Reset", 30.0),
        ];
        let total: f32 =
            buttons.iter().map(|b| b.2).sum::<f32>() + 4.0 * (buttons.len() - 1) as f32;
        let mut bx = model.x + (model.w - total) / 2.0;
        let by = model.y + model.h + 6.0;
        for (hit, label, w) in buttons {
            self.button(ui, Rect::new(bx, by, w, toolbar_h), hit, label, false);
            bx += w + 4.0;
        }

        let x = view.x + left_w + 18.0;
        let w = (view.w - left_w - 18.0 - 4.0).max(60.0);
        let mut y = top;
        let owned = item.owned;
        if !owned {
            let strip = Rect::new(x, y, w, 13.0);
            let hit = Hit::StoreCoins;
            let tint = if self.is_hovered(hit) { 0.2 } else { 0.12 };
            ui.rect(
                strip.x,
                strip.y,
                strip.w,
                strip.h,
                alpha(self.palette.accent, tint),
                5.0,
            );
            let text = fit(
                ui,
                "Want it free? Here is how",
                5.0,
                Weight::SemiBold,
                w - 10.0,
            );
            ui.text(
                strip.x + 6.0,
                strip.y + (strip.h - ui.line_height(5.0)) / 2.0,
                &text,
                5.0,
                Weight::SemiBold,
                self.palette.accent_text,
            );
            if self.is_focused(hit) {
                super::outline(ui, strip, self.palette.accent, 5.0);
            }
            self.push(strip, hit);
            y += strip.h + 8.0;
        }
        let meta = item.meta.clone();
        let by = meta
            .as_ref()
            .and_then(|meta| meta.creator.clone())
            .map(|id| {
                crate::cosmetics::creators()
                    .iter()
                    .find(|creator| creator.id == id)
                    .map(|creator| creator.name.clone())
                    .unwrap_or(id)
            });
        let by = by.as_deref().unwrap_or("Mako");
        let name = fit(ui, &item.name, 12.0, Weight::SemiBold, w);
        ui.text(x, y, &name, 12.0, Weight::SemiBold, rgb(TEXT));
        y += ui.line_height(12.0) + 2.0;
        let d = 9.0;
        ui.rect(x, y, d, d, self.palette.accent_soft, d / 2.0);
        let mut initial = [0u8; 4];
        let initial = by
            .chars()
            .next()
            .unwrap_or('M')
            .to_uppercase()
            .next()
            .unwrap_or('M')
            .encode_utf8(&mut initial);
        let initial_w = ui.text_width(initial, 4.6, Weight::SemiBold);
        ui.text(
            x + (d - initial_w) / 2.0,
            y + (d - ui.line_height(4.6)) / 2.0,
            initial,
            4.6,
            Weight::SemiBold,
            self.palette.accent_text,
        );
        let by_y = y + (d - ui.line_height(5.0)) / 2.0;
        ui.text(
            x + d + 4.0,
            by_y,
            "By",
            5.0,
            Weight::Regular,
            self.palette.muted,
        );
        let by_x = x + d + 4.0 + ui.text_width("By ", 5.0, Weight::Regular);
        let by_name = fit(ui, by, 5.0, Weight::SemiBold, (w - d - 20.0).max(20.0));
        ui.text(by_x, by_y, &by_name, 5.0, Weight::SemiBold, rgb(TEXT));
        y += d + 6.0;
        let (text, color, icon) = self.offer_pill(&item);
        let price = match (owned, item.offer) {
            (false, Offer::Code) => "Code only",
            _ => text.as_ref(),
        };
        let price_pill = Pill {
            text: price,
            color,
            icon,
        };
        let pill_right = x + pill_width(ui, &price_pill);
        self.draw_pill(ui, pill_right, y + 5.5, &price_pill);
        y += 11.0 + 7.0;

        let foot = view.y + view.h - STORE_BUTTON_H;
        let line = ui.line_height(5.0);
        let about = wrap(ui, &item.about, 5.0, w);
        for text in about.iter().take(4) {
            ui.text(x, y, text, 5.0, Weight::Regular, self.palette.muted);
            y += line;
        }
        y += 8.0;

        let how = match item.offer {
            Offer::Code => Cow::Borrowed("With a code"),
            Offer::Free => Cow::Borrowed("Free"),
            Offer::Coins(amount) => Cow::Owned(format!("{amount} coins")),
        };
        let category = if item.hat.is_some() { "Hat" } else { "Cape" };
        y = self.detail_row(ui, x, y, "Category", category);
        if let Some(added) = meta.as_ref().and_then(|meta| meta.added.as_deref()) {
            y = self.detail_row(ui, x, y, "Released", added);
        }
        y = self.detail_row(ui, x, y, "How to get", &how);
        let hd = item.cape.is_some_and(|cape| cape.hd().is_some());
        let tags = meta.as_ref().map_or(&[][..], |meta| &meta.tags[..]);
        let muted = self.palette.muted;
        let mut px = x;
        let animated = hd.then_some("Animated");
        let high = hd.then_some("HD");
        let tag_texts = animated
            .into_iter()
            .chain(high)
            .chain(tags.iter().map(|tag| &**tag));
        for tag in tag_texts.take(6) {
            let pill = Pill {
                text: tag,
                color: muted,
                icon: PillIcon::None,
            };
            let width = pill_width(ui, &pill);
            if px + width > x + w {
                break;
            }
            self.draw_pill(ui, px + width, y + 6.0, &pill);
            px += width + 4.0;
        }
        if px > x {
            y += 11.0 + 6.0;
        }
        y += 6.0;

        let more_h = 14.0 + 26.0;
        let mut shown = 0;
        for other in 0..entry_total(items) {
            if shown >= 4 || y + more_h > foot - 4.0 {
                break;
            }
            if other == index {
                continue;
            }
            let Some(entry) = entry_at(items, other) else {
                continue;
            };
            if entry.hat.is_some() != item.hat.is_some() {
                continue;
            }
            if shown == 0 {
                ui.text(x, y, "More like this", 5.4, Weight::SemiBold, rgb(TEXT));
            }
            let cell = Rect::new(x + shown as f32 * 34.0, y + 14.0, 22.0, 26.0);
            let zone = Rect::new(cell.x - 4.0, cell.y - 1.0, cell.w + 8.0, cell.h + 2.0);
            let hit = Hit::StoreCard(other);
            if self.is_hovered(hit) {
                ui.rect(zone.x, zone.y, zone.w, zone.h, alpha(rgb(TEXT), 0.06), 5.0);
            }
            let phase = 2.1 + shown as f32;
            if let Some(hat) = &entry.hat {
                self.hat_thumb(ui, hat, cell, view, (phase, false), gui_scale);
            } else if let Some(cape) = entry.cape {
                self.cape_thumb(ui, cape, cell, view, phase, gui_scale, true);
            }
            self.push(zone, hit);
            shown += 1;
        }

        let button = Rect::new(x, foot, w, STORE_BUTTON_H);
        let equipped = item.equipped;
        if owned && (item.cape.is_some() || item.hat.is_some()) {
            let label = if equipped { "Take off" } else { "Equip" };
            self.button(ui, button, Hit::StoreEquip(index), label, !equipped);
        } else if item.offer == Offer::Code {
            self.button(ui, button, Hit::Redeem, "Redeem a code", true);
        } else {
            let label = match item.offer {
                Offer::Coins(amount) => format!("Get for {amount} coins soon"),
                _ => "Free".to_string(),
            };
            let label = fit(ui, &label, 5.0, Weight::Regular, w);
            let lw = ui.text_width(&label, 5.0, Weight::Regular);
            ui.text(
                button.x + (button.w - lw) / 2.0,
                button.y + (button.h - ui.line_height(5.0)) / 2.0,
                &label,
                5.0,
                Weight::Regular,
                self.palette.muted,
            );
        }
    }

    fn detail_row(&self, ui: &mut Ui, x: f32, y: f32, label: &str, value: &str) -> f32 {
        let size = 4.8;
        ui.text(x, y, label, size, Weight::Regular, self.palette.muted);
        ui.text(x + 46.0, y, value, size, Weight::SemiBold, rgb(TEXT));
        y + ui.line_height(size) + 3.0
    }

    fn draw_store_coins(&mut self, ui: &mut Ui, view: Rect) {
        self.back_link(ui, view.x + 1.0, view.y);
        let x = view.x + 1.0;
        let mut y = view.y + ui.line_height(5.4) + 8.0;
        coin(ui, (x + 6.0, y + 7.0), 12.0);
        ui.text(x + 18.0, y, "Mako Coins", 12.0, Weight::SemiBold, rgb(TEXT));
        y += ui.line_height(12.0) + 1.0;
        ui.text(
            x + 18.0,
            y,
            "Everything is free. Nothing is sold.",
            5.4,
            Weight::Regular,
            self.palette.muted,
        );
        y += ui.line_height(5.4) + 10.0;
        let text_w = (view.w - 20.0).max(60.0);
        for (title, text) in EARN {
            if y + 2.0 * ui.line_height(5.0) > view.y + view.h {
                break;
            }
            ui.rect(x, y + 2.0, 2.0, 11.0, self.palette.accent, 1.0);
            ui.text(x + 8.0, y, title, 6.0, Weight::SemiBold, rgb(TEXT));
            y += ui.line_height(6.0);
            let line = fit(ui, text, 5.0, Weight::Regular, text_w);
            ui.text(x + 8.0, y, &line, 5.0, Weight::Regular, self.palette.muted);
            y += ui.line_height(5.0) + 7.0;
        }
        if y + ui.line_height(5.0) <= view.y + view.h {
            ui.text(
                x,
                y + 2.0,
                "Your progress today and your streak will show here.",
                5.0,
                Weight::Regular,
                alpha(self.palette.muted, 0.7),
            );
        }
    }
}

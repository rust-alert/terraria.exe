//! HUD：底中快捷栏、右上生命/魔力、统一背包面板。


use tr_content::queries::{BlockQueries, ItemQueries, NpcQueries, WallQueries};

use spark_core::{Color, Rect, Vec2};
use spark_renderer::DrawList;
use spark_widget::{label, panel};
use tr_types::ItemId;

use crate::craft::{CraftStation, recipes};
use tr_world::{TILE, wrap_tx};

use crate::resources::TerrariaState;

/// 底栏与数字键对齐的前 N 格。
pub(crate) const HOTBAR_SLOTS: usize = 10;

/// HUD 指针命中（用于点击与遮挡世界交互）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HudPointer {
    None,
    /// 点在信息面板等非按钮区域：吞掉点击，不挖世界。
    Chrome,
    Hotbar(usize),
    BagSlot(usize),
    /// 木箱格子（按排序条目下标；末格可空用于存入）。
    ChestSlot(usize),
    /// 背包内配方行 → 配方表下标。
    BagCraft(usize),
    /// 商人商店货架行 → `MERCHANT_OFFERS` 下标。
    ShopRow(usize),
    ArmorSlot,
    AccessorySlot,
    /// 背包内住房查询按钮。
    HouseQuery,
}

const PANEL: Color = crate::palette::HUD_PANEL;
const PANEL_EDGE: Color = crate::palette::HUD_PANEL_EDGE;
const TEXT_MAIN: Color = crate::palette::HUD_TEXT_MAIN;
const TEXT_DIM: Color = crate::palette::HUD_TEXT_DIM;
const ACCENT: Color = crate::palette::HUD_ACCENT;

/// 背包网格列数。
const BAG_COLS: usize = 10;
const BAG_SLOT: f32 = 44.0;
const BAG_GAP: f32 = 4.0;
const CHEST_COLS: usize = 10;
const CHEST_SLOT: f32 = 40.0;
const CHEST_GAP: f32 = 4.0;
const EQUIP_SLOT: f32 = 48.0;
const CRAFT_COL_W: f32 = 220.0;

fn item_swatch(id: ItemId) -> Color {
    let [r, g, b] = id.color();
    Color::rgb(r, g, b)
}

fn clock_from_day_t(day_t: f32) -> (u32, u32) {
    let phase = (day_t / 180.0).rem_euclid(1.0);
    let hours = phase * 24.0;
    let h = hours.floor() as u32;
    let m = ((hours - h as f32) * 60.0).floor() as u32;
    (h % 24, m % 60)
}

fn hotbar_geom(screen_w: f32, screen_h: f32) -> (f32, f32, f32, f32, usize) {
    let slot = 44.0;
    let gap = 4.0;
    let n = HOTBAR_SLOTS;
    let total = n as f32 * slot + (n - 1) as f32 * gap;
    let base_x = (screen_w - total) * 0.5;
    let base_y = screen_h - slot - 18.0;
    (base_x, base_y, slot, gap, n)
}

fn vitals_rect(screen_w: f32) -> Rect {
    Rect::new(screen_w - 280.0, 12.0, 264.0, 100.0)
}

fn minimap_chip_rect() -> Rect {
    Rect::new(16.0, 16.0, 150.0, 64.0)
}

fn bag_rows(slot_count: usize) -> usize {
    slot_count.max(1).div_ceil(BAG_COLS)
}

fn visible_recipe_indices(station: CraftStation) -> Vec<usize> {
    recipes()
        .iter()
        .enumerate()
        .filter(|(_, r)| match r.station {
            CraftStation::Hand => true,
            CraftStation::Workbench => matches!(station, CraftStation::Workbench),
            CraftStation::Furnace => matches!(station, CraftStation::Furnace),
        })
        .map(|(i, _)| i)
        .collect()
}

fn inv_panel_rect(screen_w: f32, screen_h: f32, slot_count: usize, chest_open: bool) -> Rect {
    let rows = bag_rows(slot_count) as f32;
    let grid_w = BAG_COLS as f32 * (BAG_SLOT + BAG_GAP) - BAG_GAP;
    let grid_h = rows * (BAG_SLOT + BAG_GAP) - BAG_GAP;
    let chest_h = if chest_open {
        24.0 + 4.0 * (CHEST_SLOT + CHEST_GAP) + 12.0
    } else {
        0.0
    };
    let equip_w = EQUIP_SLOT + 24.0;
    let w = CRAFT_COL_W + 24.0 + grid_w + 24.0 + equip_w + 16.0;
    let h = 56.0 + chest_h + grid_h + 28.0;
    let x = (screen_w - w) * 0.5;
    let y = ((screen_h - h) * 0.5 - 40.0).max(24.0);
    Rect::new(x, y, w, h.min(screen_h - 100.0))
}

fn bag_grid_origin(panel: Rect, chest_open: bool) -> (f32, f32) {
    let chest_h = if chest_open {
        24.0 + 4.0 * (CHEST_SLOT + CHEST_GAP) + 12.0
    } else {
        0.0
    };
    (panel.x + CRAFT_COL_W + 20.0, panel.y + 48.0 + chest_h)
}

fn bag_slot_rect(
    screen_w: f32,
    screen_h: f32,
    slot_count: usize,
    chest_open: bool,
    index: usize,
) -> Rect {
    let panel = inv_panel_rect(screen_w, screen_h, slot_count, chest_open);
    let (x0, y0) = bag_grid_origin(panel, chest_open);
    let col = index % BAG_COLS;
    let row = index / BAG_COLS;
    Rect::new(
        x0 + col as f32 * (BAG_SLOT + BAG_GAP),
        y0 + row as f32 * (BAG_SLOT + BAG_GAP),
        BAG_SLOT,
        BAG_SLOT,
    )
}

fn craft_row_rect(
    screen_w: f32,
    screen_h: f32,
    slot_count: usize,
    chest_open: bool,
    row: usize,
) -> Rect {
    let panel = inv_panel_rect(screen_w, screen_h, slot_count, chest_open);
    Rect::new(
        panel.x + 12.0,
        panel.y + 56.0 + row as f32 * 28.0,
        CRAFT_COL_W - 8.0,
        26.0,
    )
}

fn equip_armor_rect(screen_w: f32, screen_h: f32, slot_count: usize, chest_open: bool) -> Rect {
    let panel = inv_panel_rect(screen_w, screen_h, slot_count, chest_open);
    let x = panel.x + panel.w - EQUIP_SLOT - 16.0;
    Rect::new(x, panel.y + 56.0, EQUIP_SLOT, EQUIP_SLOT)
}

fn equip_acc_rect(screen_w: f32, screen_h: f32, slot_count: usize, chest_open: bool) -> Rect {
    let panel = inv_panel_rect(screen_w, screen_h, slot_count, chest_open);
    let x = panel.x + panel.w - EQUIP_SLOT - 16.0;
    Rect::new(x, panel.y + 56.0 + EQUIP_SLOT + 12.0, EQUIP_SLOT, EQUIP_SLOT)
}

fn house_query_rect(screen_w: f32, screen_h: f32, slot_count: usize, chest_open: bool) -> Rect {
    let panel = inv_panel_rect(screen_w, screen_h, slot_count, chest_open);
    let x = panel.x + panel.w - EQUIP_SLOT - 16.0;
    Rect::new(x, panel.y + 56.0 + 2.0 * (EQUIP_SLOT + 12.0), EQUIP_SLOT, 28.0)
}

fn chest_slot_rect(
    screen_w: f32,
    screen_h: f32,
    slot_count: usize,
    index: usize,
) -> Rect {
    let panel = inv_panel_rect(screen_w, screen_h, slot_count, true);
    let (x0, _) = bag_grid_origin(panel, true);
    let y0 = panel.y + 48.0;
    let col = index % CHEST_COLS;
    let row = index / CHEST_COLS;
    Rect::new(
        x0 + col as f32 * (CHEST_SLOT + CHEST_GAP),
        y0 + row as f32 * (CHEST_SLOT + CHEST_GAP),
        CHEST_SLOT,
        CHEST_SLOT,
    )
}

fn map_panel_rect(screen_w: f32, screen_h: f32) -> Rect {
    let w = (screen_w * 0.62).clamp(420.0, 720.0);
    let h = (screen_h * 0.58).clamp(320.0, 480.0);
    Rect::new((screen_w - w) * 0.5, (screen_h - h) * 0.5 - 20.0, w, h)
}

fn shop_panel_rect(screen_w: f32) -> Rect {
    let n = crate::shop::MERCHANT_OFFERS.len() as f32;
    Rect::new(screen_w * 0.5 - 220.0, 88.0, 440.0, 64.0 + n * 40.0 + 36.0)
}

fn shop_row_rect(screen_w: f32, i: usize) -> Rect {
    let panel = shop_panel_rect(screen_w);
    Rect::new(
        panel.x + 16.0,
        panel.y + 56.0 + i as f32 * 40.0,
        panel.w - 32.0,
        34.0,
    )
}

fn brand_rect(screen_w: f32, screen_h: f32) -> Rect {
    let (base_x, base_y, slot, gap, n) = hotbar_geom(screen_w, screen_h);
    let total = n as f32 * slot + (n - 1) as f32 * gap;
    Rect::new(base_x + total + 12.0, base_y + 12.0, 80.0, 20.0)
}

impl TerrariaState {
    pub(crate) fn toggle_map(&mut self) {
        self.play.map_open = !self.play.map_open;
        if self.play.map_open {
            self.play.craft_open = false;
            self.play.bag_open = false;
            self.play.shop_open = false;
            self.flush_cursor_to_inv();
        }
    }

    pub(crate) fn toggle_bag(&mut self) {
        self.play.bag_open = !self.play.bag_open;
        if self.play.bag_open {
            self.play.craft_open = false;
            self.play.map_open = false;
            self.play.shop_open = false;
        } else {
            self.flush_cursor_to_inv();
            if self.play.chest_open.is_some() {
                self.play.chest_open = None;
            }
        }
    }

    pub(crate) fn toggle_shop(&mut self) {
        self.play.shop_open = !self.play.shop_open;
        if self.play.shop_open {
            self.play.craft_open = false;
            self.play.bag_open = false;
            self.play.map_open = false;
            self.play.chest_open = None;
            self.flush_cursor_to_inv();
        }
    }

    fn bag_n(&self) -> usize {
        self.play.player
            .as_ref()
            .map(|p| p.inv.bag.len())
            .unwrap_or(crate::player::BAG_POCKET_SLOTS)
    }

    fn station_now(&self) -> CraftStation {
        match (self.play.player.as_ref(), self.play.world.as_ref()) {
            (Some(p), Some(w)) => p.craft_station_now(w),
            _ => CraftStation::Hand,
        }
    }

    /// 指针落在哪块 HUD 上（含仅遮挡的信息面板）。
    pub(crate) fn hud_pointer_at(&self, mx: f32, my: f32) -> HudPointer {
        let p = Vec2::new(mx, my);

        if self.play.shop_open {
            let panel = shop_panel_rect(self.view.screen_w);
            if panel.contains(p) {
                for i in 0..crate::shop::MERCHANT_OFFERS.len() {
                    if shop_row_rect(self.view.screen_w, i).contains(p) {
                        return HudPointer::ShopRow(i);
                    }
                }
                return HudPointer::Chrome;
            }
        }
        if self.play.bag_open {
            let bag_n = self.bag_n();
            let chest = self.play.chest_open.is_some();
            let box_r = inv_panel_rect(self.view.screen_w, self.view.screen_h, bag_n, chest);
            if box_r.contains(p) {
                if equip_armor_rect(self.view.screen_w, self.view.screen_h, bag_n, chest).contains(p) {
                    return HudPointer::ArmorSlot;
                }
                if equip_acc_rect(self.view.screen_w, self.view.screen_h, bag_n, chest).contains(p) {
                    return HudPointer::AccessorySlot;
                }
                if house_query_rect(self.view.screen_w, self.view.screen_h, bag_n, chest).contains(p) {
                    return HudPointer::HouseQuery;
                }
                for i in 0..bag_n {
                    if bag_slot_rect(self.view.screen_w, self.view.screen_h, bag_n, chest, i).contains(p) {
                        return HudPointer::BagSlot(i);
                    }
                }
                let recipes_vis = visible_recipe_indices(self.station_now());
                for (row, &ri) in recipes_vis.iter().enumerate().take(14) {
                    if craft_row_rect(self.view.screen_w, self.view.screen_h, bag_n, chest, row).contains(p) {
                        return HudPointer::BagCraft(ri);
                    }
                }
                if chest {
                    let entries_n = self.play.world
                        .as_ref()
                        .and_then(|w| {
                            let (cx, cy) = self.play.chest_open?;
                            w.chests
                                .get(&(cx, cy))
                                .map(|m| m.values().filter(|n| **n > 0).count())
                        })
                        .unwrap_or(0);
                    let slots = (entries_n + 1).min(40);
                    for i in 0..slots {
                        if chest_slot_rect(self.view.screen_w, self.view.screen_h, bag_n, i).contains(p) {
                            return HudPointer::ChestSlot(i);
                        }
                    }
                }
                return HudPointer::Chrome;
            }
        }
        if self.play.map_open && map_panel_rect(self.view.screen_w, self.view.screen_h).contains(p) {
            return HudPointer::Chrome;
        }

        let (base_x, base_y, slot, gap, n) = hotbar_geom(self.view.screen_w, self.view.screen_h);
        for i in 0..n {
            let x = base_x + i as f32 * (slot + gap);
            if Rect::new(x - 2.0, base_y - 2.0, slot + 4.0, slot + 4.0).contains(p) {
                return HudPointer::Hotbar(i);
            }
        }

        if brand_rect(self.view.screen_w, self.view.screen_h).contains(p)
            || vitals_rect(self.view.screen_w).contains(p)
            || minimap_chip_rect().contains(p)
        {
            return HudPointer::Chrome;
        }

        HudPointer::None
    }

    /// `left`：左键；否则右键。`shift`：快速移动。
    pub(crate) fn handle_hud_button(
        &mut self,
        mx: f32,
        my: f32,
        left: bool,
        shift: bool,
    ) -> (bool, Option<String>) {
        let ptr = self.hud_pointer_at(mx, my);
        let container_open = self.play.bag_open || self.play.chest_open.is_some();
        match ptr {
            HudPointer::None => (false, None),
            HudPointer::Chrome => (true, None),
            HudPointer::Hotbar(i) => {
                if container_open {
                    self.container_click(crate::container::SlotRef::Hotbar(i), left, shift);
                    (true, None)
                } else if left {
                    if let Some(p) = self.play.player.as_mut() {
                        p.select_hotbar(i);
                    }
                    (true, None)
                } else {
                    (true, None)
                }
            }
            HudPointer::BagSlot(i) => {
                let equip_msg = if left && !shift {
                    if let Some(p) = self.play.player.as_mut() {
                        let bag_id = p.inv.bag.get(i).and_then(|s| s.as_ref()).map(|s| s.id);
                        if self.play.cursor_stack.is_none() {
                            if bag_id == Some(ItemId::WOOD_ARMOR) {
                                return (true, p.inv.equip_armor(ItemId::WOOD_ARMOR));
                            }
                            if bag_id.is_some_and(|id| id.is_accessory()) {
                                return (true, p.inv.equip_accessory(bag_id.unwrap()));
                            }
                        }
                    }
                    None
                } else {
                    None
                };
                self.container_click(crate::container::SlotRef::Bag(i), left, shift);
                (true, equip_msg)
            }
            HudPointer::ChestSlot(i) => {
                self.container_click(crate::container::SlotRef::Chest(i), left, shift);
                (true, None)
            }
            HudPointer::BagCraft(i) => {
                let msg = if left {
                    if let (Some(player), Some(world)) = (self.play.player.as_mut(), self.play.world.as_mut())
                    {
                        let out = player.try_craft(world, i);
                        if out.as_ref().is_some_and(|m| m.starts_with("制成")) {
                            crate::sfx::craft_ok(&self.audio.sfx, &self.audio.audio);
                        }
                        out
                    } else {
                        None
                    }
                } else {
                    None
                };
                (true, msg)
            }
            HudPointer::ShopRow(i) => {
                let msg = if left {
                    if let Some(player) = self.play.player.as_mut() {
                        match crate::shop::try_buy(&mut player.inv, i) {
                            Ok(m) => {
                                crate::sfx::coins(&self.audio.sfx, &self.audio.audio);
                                Some(m)
                            }
                            Err(e) => Some(e),
                        }
                    } else {
                        None
                    }
                } else {
                    None
                };
                (true, msg)
            }
            HudPointer::ArmorSlot => {
                if left {
                    if let Some(p) = self.play.player.as_mut() {
                        if let Some(stack) = p.inv.armor.take() {
                            let left = p.inv.add(stack.id, stack.count);
                            if left > 0 {
                                p.inv.armor = Some(crate::player::ItemStack::new(stack.id, left));
                            }
                            return (true, Some("已卸下护甲".into()));
                        }
                    }
                }
                (true, None)
            }
            HudPointer::AccessorySlot => {
                if left {
                    if let Some(p) = self.play.player.as_mut() {
                        if let Some(stack) = p.inv.accessory.take() {
                            let left = p.inv.add(stack.id, stack.count);
                            if left > 0 {
                                p.inv.accessory =
                                    Some(crate::player::ItemStack::new(stack.id, left));
                            }
                            return (true, Some("已卸下饰品".into()));
                        }
                    }
                }
                (true, None)
            }
            HudPointer::HouseQuery => {
                if left {
                    if let (Some(world), Some(player)) =
                        (self.play.world.as_ref(), self.play.player.as_ref())
                    {
                        let (px, py, pw, ph) = player.hitbox();
                        let cx = px + pw * 0.5;
                        let cy = py + ph * 0.5;
                        let (mut msg, tiles) = tr_world::query_near(world, cx, cy);
                        self.play.house_query_ok = msg.contains("合格");
                        self.play.house_query_tiles = tiles;
                        self.play.house_flash_t = 2.5;
                        if self.play.house_query_ok {
                            let _ = tr_world::try_register(
                                world,
                                &mut self.play.houses,
                                cx,
                                cy,
                            );
                            if let Some(toast) = crate::npc::assign_homes(
                                world,
                                &mut self.play.houses,
                                &mut self.play.town_npcs,
                            ) {
                                msg = toast;
                            } else if self.play.houses.iter().any(|h| h.occupied.is_some()) {
                                msg = format!("{msg} · 已有住客");
                            } else {
                                msg = format!("{msg} · 已登记，等待入住");
                            }
                        }
                        return (true, Some(msg));
                    }
                }
                (true, None)
            }
        }
    }

    fn container_click(&mut self, slot: crate::container::SlotRef, left: bool, shift: bool) {
        let chest = self.play.chest_open;
        let Some(player) = self.play.player.as_mut() else {
            return;
        };
        let Some(world) = self.play.world.as_mut() else {
            return;
        };
        if shift && left {
            crate::container::click_shift(&mut player.inv, world, chest, slot);
            return;
        }
        if left {
            crate::container::click_left(
                &mut player.inv,
                world,
                chest,
                slot,
                &mut self.play.cursor_stack,
            );
        } else {
            crate::container::click_right(
                &mut player.inv,
                world,
                chest,
                slot,
                &mut self.play.cursor_stack,
            );
        }
    }

    pub(crate) fn flush_cursor_to_inv(&mut self) {
        let Some(player) = self.play.player.as_mut() else {
            return;
        };
        if let Some(left) = crate::container::absorb_cursor(&mut player.inv, &mut self.play.cursor_stack)
        {
            if let Some(world) = self.play.world.as_mut() {
                let tx = world.wrap_tx(
                    ((player.x + crate::player::HIT_W * 0.5) / tr_world::TILE).floor() as i32,
                );
                let ty =
                    ((player.y + crate::player::HIT_H * 0.5) / tr_world::TILE).floor() as i32;
                world.spawn_drop_at_tile(tx, ty, left.id, left.count);
            } else {
                self.play.cursor_stack = Some(left);
            }
        }
    }

    pub(crate) fn paint_hud(&self, draw: &mut DrawList) {
        let Some(player) = self.play.player.as_ref() else {
            return;
        };
        let Some(world) = self.play.world.as_ref() else {
            return;
        };

        self.paint_hotbar(draw, player);
        self.paint_brand(draw);
        self.paint_vitals(draw, player);
        self.paint_minimap_chip(draw, player, world);

        if self.ui.toast_t > 0.0 {
            label(
                draw,
                16.0,
                self.view.screen_h - 72.0,
                13.0,
                Color::rgb(0.95, 0.85, 0.45),
                &self.ui.toast,
            );
        }

        if self.ui.debug_hud {
            self.paint_debug_overlay(draw, player, world);
        }

        if self.play.bag_open {
            self.paint_bag(draw);
        }
        if self.play.shop_open {
            self.paint_shop(draw);
        }
        if self.play.map_open {
            self.paint_map(draw);
        }

        // 光标物品跟鼠标。
        if let Some(stack) = &self.play.cursor_stack {
            let (mx, my) = self.view.mouse;
            let id = stack.id;
            if let Some(view) = self.render.icon_atlas.view(id) {
                draw.tex_rect(
                    view.tex,
                    Rect::new(mx - 14.0, my - 14.0, 28.0, 28.0),
                    view.uv,
                    Color::rgba(1.0, 1.0, 1.0, 0.95),
                );
            } else {
                draw.fill_rect(Rect::new(mx - 14.0, my - 14.0, 28.0, 28.0), item_swatch(id));
            }
            if stack.count > 1 {
                label(
                    draw,
                    mx + 4.0,
                    my + 6.0,
                    12.0,
                    TEXT_MAIN,
                    &format!("{}", stack.count),
                );
            }
        }
    }

    fn paint_brand(&self, draw: &mut DrawList) {
        let r = brand_rect(self.view.screen_w, self.view.screen_h);
        label(draw, r.x, r.y, 14.0, TEXT_DIM, "Terraria");
    }

    fn paint_vitals(&self, draw: &mut DrawList, player: &crate::player::Player) {
        // 右上生命心；魔力星排在心下方横向。
        let heart_n = ((player.max_hp / 20.0).ceil() as i32).clamp(1, 20);
        let filled = (player.hp / 20.0).clamp(0.0, heart_n as f32);
        let star_n = ((player.max_mp / 20.0).ceil() as i32).clamp(0, 20);
        let star_f = (player.mp / 20.0).clamp(0.0, star_n as f32);

        let right = self.view.screen_w - 16.0;
        let top = 16.0;
        let cols = 10i32;
        let heart_sz = 22.0;
        let mut heart_rows = 1i32;
        for i in 0..heart_n {
            let col = i % cols;
            let row = i / cols;
            heart_rows = heart_rows.max(row + 1);
            let x = right - (cols - col) as f32 * 26.0;
            let y = top + row as f32 * 24.0;
            let amt = (filled - i as f32).clamp(0.0, 1.0);
            self.render.hud_chrome.paint_heart(draw, x, y, heart_sz, amt);
        }
        let mana_top = top + heart_rows as f32 * 24.0 + 6.0;
        let mana_sz = 20.0;
        for i in 0..star_n {
            let x = right - (i + 1) as f32 * 22.0;
            let y = mana_top;
            let amt = (star_f - i as f32).clamp(0.0, 1.0);
            self.render.hud_chrome.paint_mana(draw, x, y, mana_sz, amt);
        }

        let coins = player.inv.get(ItemId::COPPER_COIN);
        let coin_y = mana_top + 26.0;
        if let Some(view) = self.render.icon_atlas.view(ItemId::COPPER_COIN) {
            draw.tex_rect(
                view.tex,
                Rect::new(right - 120.0, coin_y, 18.0, 18.0),
                view.uv,
                Color::rgba(1.0, 1.0, 1.0, 1.0),
            );
        } else {
            draw.fill_rect(
                Rect::new(right - 120.0, coin_y, 18.0, 18.0),
                item_swatch(ItemId::COPPER_COIN),
            );
        }
        label(
            draw,
            right - 98.0,
            coin_y + 2.0,
            13.0,
            Color::rgb(0.95, 0.78, 0.35),
            &format!("{coins}"),
        );
    }

    fn paint_minimap_chip(
        &self,
        draw: &mut DrawList,
        player: &crate::player::Player,
        world: &tr_world::World,
    ) {
        let chip = minimap_chip_rect();
        let w = chip.w;
        let h = chip.h;
        let x = chip.x;
        let y = chip.y;
        panel(
            draw,
            Rect::new(x, y, w, h),
            Color::rgba(PANEL.r, PANEL.g, PANEL.b, 0.55),
        );
        let tx = world.wrap_tx(((player.x + crate::player::HIT_W * 0.5) / TILE).floor() as i32);
        let ty = (player.y / TILE).floor() as i32;
        let (hh, mm) = clock_from_day_t(self.play.day_t);
        label(
            draw,
            x + 8.0,
            y + 6.0,
            12.0,
            TEXT_DIM,
            &format!("{}  {:02}:{:02}", world.biome_at_x(tx).name(), hh, mm),
        );
        label(
            draw,
            x + 8.0,
            y + 24.0,
            11.0,
            TEXT_DIM,
            &format!("X:{tx}  Y:{ty}"),
        );
        let mx = x + 8.0;
        let my = y + 40.0;
        let mw = w - 16.0;
        let mh = 18.0;
        draw.fill_rect(Rect::new(mx, my, mw, mh), Color::rgb(0.04, 0.06, 0.09));
        let scale = mw / world.width() as f32;
        for wx in 0..world.width() {
            let hgt = world.surface_at(wx);
            let col_h = ((world.height() as f32 - hgt as f32) / world.height() as f32 * mh)
                .clamp(1.0, mh);
            let c = match world.biome_at_x(wx) {
                tr_world::BiomeId::Meadow => Color::rgb(0.22, 0.42, 0.22),
                tr_world::BiomeId::Forest | tr_world::BiomeId::Jungle => Color::rgb(0.10, 0.32, 0.16),
                tr_world::BiomeId::Desert => Color::rgb(0.55, 0.42, 0.22),
                tr_world::BiomeId::Tundra => Color::rgb(0.35, 0.48, 0.58),
                tr_world::BiomeId::Underworld => Color::rgb(0.45, 0.12, 0.08),
            };
            draw.fill_rect(
                Rect::new(
                    mx + wx as f32 * scale,
                    my + mh - col_h,
                    scale.max(1.0),
                    col_h,
                ),
                c,
            );
        }
        let px = mx + (tx as f32 / world.width() as f32) * mw;
        draw.fill_rect(
            Rect::new(px - 1.0, my, 2.0, mh),
            Color::rgb(1.0, 0.85, 0.35),
        );
    }

    fn paint_hotbar(&self, draw: &mut DrawList, player: &crate::player::Player) {
        let (base_x, base_y, slot, gap, n) = hotbar_geom(self.view.screen_w, self.view.screen_h);

        for i in 0..n {
            let x = base_x + i as f32 * (slot + gap);
            let selected = player.inv.hotbar_sel % HOTBAR_SLOTS == i;
            self.render.hud_chrome.paint_slot(draw, x, base_y, slot, selected);
            if let Some(stack) = player.inv.hotbar[i].as_ref() {
                let id = stack.id;
                if let Some(view) = self.render.icon_atlas.view(id) {
                    draw.tex_rect(
                        view.tex,
                        Rect::new(x + 10.0, base_y + 10.0, 28.0, 28.0),
                        view.uv,
                        Color::rgba(1.0, 1.0, 1.0, 1.0),
                    );
                } else {
                    let icon = item_swatch(id);
                    draw.fill_rect(Rect::new(x + 10.0, base_y + 10.0, 28.0, 28.0), icon);
                }
                if let Some((cur, max)) = stack.tool_dur_left() {
                    let r = (cur as f32 / max.max(1) as f32).clamp(0.0, 1.0);
                    draw.fill_rect(
                        Rect::new(x + 4.0, base_y + slot - 6.0, (slot - 8.0) * r, 3.0),
                        Color::rgb(0.35, 0.85, 0.5),
                    );
                }
                if stack.count > 1 {
                    label(
                        draw,
                        x + 6.0,
                        base_y + slot - 16.0,
                        12.0,
                        TEXT_MAIN,
                        &format!("{}", stack.count),
                    );
                }
            }
            let key = if i + 1 >= 10 { 0 } else { i + 1 };
            label(
                draw,
                x + 4.0,
                base_y + 2.0,
                11.0,
                TEXT_DIM,
                &format!("{key}"),
            );
        }
    }

    fn paint_debug_overlay(
        &self,
        draw: &mut DrawList,
        player: &crate::player::Player,
        world: &tr_world::World,
    ) {
        let tx = world.wrap_tx(((player.x + crate::player::HIT_W * 0.5) / TILE).floor() as i32);
        let ty = (player.y / TILE).floor() as i32;
        let biome = world.biome_at_xy(tx, ty).name();
        let home = if player.home_spawn.is_some() {
            "有"
        } else {
            "无"
        };
        let hand = {
            let sel = player.selected_item();
            if let Some((c, m)) = player.inv.tool_dur_left(sel) {
                format!("{} {}/{}", sel.label(), c, m)
            } else {
                sel.label().to_string()
            }
        };
        panel(
            draw,
            Rect::new(72.0, 64.0, 520.0, 72.0),
            Color::rgba(0.02, 0.04, 0.08, 0.88),
        );
        label(
            draw,
            84.0,
            72.0,
            12.0,
            Color::rgb(0.55, 1.0, 0.7),
            "F3 调试",
        );
        label(
            draw,
            84.0,
            92.0,
            12.0,
            TEXT_DIM,
            &format!(
                "群系:{biome}  家园:{home}  站:{}  怪:{}  甲:{:.0}%  手:{hand}",
                match player.craft_station_now(world) {
                    CraftStation::Hand => "徒手",
                    CraftStation::Workbench => "工作台",
                    CraftStation::Furnace => "熔炉",
                },
                self.play.enemies.len(),
                player.defense() * 100.0,
            ),
        );
        label(
            draw,
            84.0,
            110.0,
            12.0,
            TEXT_DIM,
            "Esc 背包  M 地图  E 交互",
        );
    }

    fn paint_item_in_slot(
        &self,
        draw: &mut DrawList,
        slot: Rect,
        stack: &crate::player::ItemStack,
    ) {
        let id = stack.id;
        let icon = 28.0_f32.min(slot.w - 8.0);
        let ox = slot.x + (slot.w - icon) * 0.5;
        let oy = slot.y + (slot.h - icon) * 0.5 - 2.0;
        if let Some(view) = self.render.icon_atlas.view(id) {
            draw.tex_rect(
                view.tex,
                Rect::new(ox, oy, icon, icon),
                view.uv,
                Color::rgba(1.0, 1.0, 1.0, 1.0),
            );
        } else {
            draw.fill_rect(Rect::new(ox, oy, icon, icon), item_swatch(id));
        }
        if let Some((cur, max)) = stack.tool_dur_left() {
            let r = (cur as f32 / max.max(1) as f32).clamp(0.0, 1.0);
            draw.fill_rect(
                Rect::new(slot.x + 4.0, slot.y + slot.h - 6.0, (slot.w - 8.0) * r, 3.0),
                Color::rgb(0.35, 0.85, 0.5),
            );
        }
        if stack.count > 0 {
            label(
                draw,
                slot.x + 4.0,
                slot.y + slot.h - 16.0,
                11.0,
                TEXT_MAIN,
                &format!("{}", stack.count),
            );
        }
    }

    pub(crate) fn paint_shop(&self, draw: &mut DrawList) {
        let Some(player) = self.play.player.as_ref() else {
            return;
        };
        let box_r = shop_panel_rect(self.view.screen_w);
        panel(draw, box_r, PANEL);
        draw.fill_rect(Rect::new(box_r.x, box_r.y, box_r.w, 2.0), PANEL_EDGE);
        let coins = player.inv.get(ItemId::COPPER_COIN);
        label(
            draw,
            box_r.x + 20.0,
            box_r.y + 14.0,
            18.0,
            TEXT_MAIN,
            "商人商店",
        );
        label(
            draw,
            box_r.x + 120.0,
            box_r.y + 18.0,
            12.0,
            Color::rgb(0.95, 0.78, 0.35),
            &format!("铜币 {coins} · 点击购买 · Esc"),
        );
        for (i, offer) in crate::shop::MERCHANT_OFFERS.iter().enumerate() {
            let r = shop_row_rect(self.view.screen_w, i);
            let can = coins >= offer.price;
            draw.fill_rect(
                r,
                if can {
                    Color::rgb(0.14, 0.26, 0.20)
                } else {
                    Color::rgb(0.20, 0.14, 0.14)
                },
            );
            if let Some(view) = self.render.icon_atlas.view(offer.item) {
                draw.tex_rect(
                    view.tex,
                    Rect::new(r.x + 6.0, r.y + 3.0, 28.0, 28.0),
                    view.uv,
                    Color::rgba(1.0, 1.0, 1.0, 1.0),
                );
            } else {
                draw.fill_rect(
                    Rect::new(r.x + 6.0, r.y + 3.0, 28.0, 28.0),
                    item_swatch(offer.item),
                );
            }
            label(draw, r.x + 42.0, r.y + 8.0, 13.0, TEXT_MAIN, offer.label);
            label(
                draw,
                r.x + r.w - 88.0,
                r.y + 8.0,
                13.0,
                if can {
                    Color::rgb(0.95, 0.78, 0.35)
                } else {
                    Color::rgb(0.75, 0.4, 0.4)
                },
                &format!("{} 铜", offer.price),
            );
        }
    }

    pub(crate) fn paint_bag(&self, draw: &mut DrawList) {
        let Some(player) = self.play.player.as_ref() else {
            return;
        };
        let Some(world) = self.play.world.as_ref() else {
            return;
        };
        let bag_n = player.inv.bag.len();
        let chest = self.play.chest_open.is_some();
        let box_r = inv_panel_rect(self.view.screen_w, self.view.screen_h, bag_n, chest);
        panel(draw, box_r, PANEL);
        draw.fill_rect(Rect::new(box_r.x, box_r.y, box_r.w, 2.0), PANEL_EDGE);
        let cap = player.inv.bag_capacity();
        let used = player.inv.used_bag_slots();
        let station = player.craft_station_now(world);
        label(
            draw,
            box_r.x + 12.0,
            box_r.y + 12.0,
            18.0,
            TEXT_MAIN,
            "物品栏",
        );
        label(
            draw,
            box_r.x + 90.0,
            box_r.y + 16.0,
            12.0,
            TEXT_DIM,
            &format!(
                "{used}/{cap} · Esc 关闭 · {}",
                match station {
                    CraftStation::Furnace => "熔炉就绪",
                    CraftStation::Workbench => "工作台就绪",
                    CraftStation::Hand => "徒手制作",
                }
            ),
        );

        // 左侧制作列表
        label(draw, box_r.x + 12.0, box_r.y + 38.0, 12.0, ACCENT, "制作");
        let recipes_vis = visible_recipe_indices(station);
        for (row, &ri) in recipes_vis.iter().enumerate().take(14) {
            let recipe = &recipes()[ri];
            let r = craft_row_rect(self.view.screen_w, self.view.screen_h, bag_n, chest, row);
            let can = player.inv.can_pay(&recipe.inputs);
            draw.fill_rect(
                r,
                if can {
                    Color::rgb(0.14, 0.28, 0.22)
                } else {
                    Color::rgb(0.18, 0.14, 0.14)
                },
            );
            let need: String = recipe
                .inputs
                .iter()
                .map(|(id, n)| format!("{}×{}", id.label(), n))
                .collect::<Vec<_>>()
                .join("+");
            label(
                draw,
                r.x + 6.0,
                r.y + 6.0,
                11.0,
                TEXT_MAIN,
                &format!("{} ←{}", recipe.label, need),
            );
        }

        // 木箱格子（背包上方）
        if let Some((cx, cy)) = self.play.chest_open {
            label(
                draw,
                bag_grid_origin(box_r, true).0,
                box_r.y + 32.0,
                12.0,
                Color::rgb(0.95, 0.85, 0.55),
                "木箱",
            );
            let entries: Vec<(ItemId, u32)> = world
                .chests
                .get(&(cx, cy))
                .map(|m| {
                    let mut v: Vec<_> = m
                        .iter()
                        .filter(|(_, n)| **n > 0)
                        .map(|(a, b)| (*a, *b))
                        .collect();
                    v.sort_by_key(|(id, _)| id.0);
                    v
                })
                .unwrap_or_default();
            let slots = (entries.len() + 1).min(40);
            for i in 0..slots {
                let slot = chest_slot_rect(self.view.screen_w, self.view.screen_h, bag_n, i);
                self.render.hud_chrome
                    .paint_slot(draw, slot.x, slot.y, slot.w, false);
                if let Some(&(id, n)) = entries.get(i) {
                    self.paint_item_in_slot(
                        draw,
                        slot,
                        &crate::player::ItemStack::new(id, n),
                    );
                }
            }
        }

        // 背包格子
        label(
            draw,
            bag_grid_origin(box_r, chest).0,
            bag_grid_origin(box_r, chest).1 - 16.0,
            12.0,
            TEXT_DIM,
            "背包",
        );
        for i in 0..bag_n {
            let slot = bag_slot_rect(self.view.screen_w, self.view.screen_h, bag_n, chest, i);
            self.render.hud_chrome
                .paint_slot(draw, slot.x, slot.y, slot.w, false);
            if let Some(stack) = player.inv.bag.get(i).and_then(|s| s.as_ref()) {
                self.paint_item_in_slot(draw, slot, stack);
            }
        }

        // 装备槽
        let armor_r = equip_armor_rect(self.view.screen_w, self.view.screen_h, bag_n, chest);
        let acc_r = equip_acc_rect(self.view.screen_w, self.view.screen_h, bag_n, chest);
        let hq_r = house_query_rect(self.view.screen_w, self.view.screen_h, bag_n, chest);
        label(
            draw,
            armor_r.x,
            armor_r.y - 16.0,
            11.0,
            TEXT_DIM,
            "护甲",
        );
        self.render.hud_chrome
            .paint_slot(draw, armor_r.x, armor_r.y, armor_r.w, false);
        if let Some(stack) = player.inv.armor.as_ref() {
            self.paint_item_in_slot(draw, armor_r, stack);
        }
        label(draw, acc_r.x, acc_r.y - 16.0, 11.0, TEXT_DIM, "饰品");
        self.render.hud_chrome
            .paint_slot(draw, acc_r.x, acc_r.y, acc_r.w, false);
        if let Some(stack) = player.inv.accessory.as_ref() {
            self.paint_item_in_slot(draw, acc_r, stack);
        }
        draw.fill_rect(hq_r, Color::rgb(0.16, 0.28, 0.22));
        label(
            draw,
            hq_r.x + 4.0,
            hq_r.y + 6.0,
            11.0,
            TEXT_MAIN,
            "住房",
        );
    }

    pub(crate) fn paint_map(&self, draw: &mut DrawList) {
        let Some(world) = self.play.world.as_ref() else {
            return;
        };
        let Some(player) = self.play.player.as_ref() else {
            return;
        };
        let box_r = map_panel_rect(self.view.screen_w, self.view.screen_h);
        panel(draw, box_r, PANEL);
        draw.fill_rect(Rect::new(box_r.x, box_r.y, box_r.w, 2.0), PANEL_EDGE);
        label(
            draw,
            box_r.x + 16.0,
            box_r.y + 12.0,
            18.0,
            TEXT_MAIN,
            "世界地图",
        );
        label(
            draw,
            box_r.x + 120.0,
            box_r.y + 16.0,
            12.0,
            TEXT_DIM,
            "M / Esc 关闭 · 青=出生点 黄=你",
        );

        let mx = box_r.x + 16.0;
        let my = box_r.y + 48.0;
        let mw = box_r.w - 32.0;
        let mh = box_r.h - 72.0;
        draw.fill_rect(Rect::new(mx, my, mw, mh), Color::rgb(0.05, 0.07, 0.10));
        let scale_x = mw / world.width() as f32;
        let scale_y = mh / world.height() as f32;
        for x in 0..world.width() {
            let h = world.surface_at(x);
            let top = my + h as f32 * scale_y;
            let col_h = (my + mh - top).max(2.0);
            let ground = match world.biome_at_x(x) {
                tr_world::BiomeId::Meadow => Color::rgb(0.22, 0.42, 0.22),
                tr_world::BiomeId::Forest | tr_world::BiomeId::Jungle => Color::rgb(0.10, 0.32, 0.16),
                tr_world::BiomeId::Desert => Color::rgb(0.55, 0.42, 0.22),
                tr_world::BiomeId::Tundra => Color::rgb(0.42, 0.55, 0.68),
                tr_world::BiomeId::Underworld => Color::rgb(0.50, 0.14, 0.08),
            };
            draw.fill_rect(
                Rect::new(mx + x as f32 * scale_x, top, scale_x.max(1.0), col_h),
                ground,
            );
        }
        let (sx, sy) = world.spawn_pos();
        let stx = world.wrap_tx((sx / TILE).floor() as i32);
        let sty = (sy / TILE).floor() as i32;
        draw.fill_rect(
            Rect::new(
                mx + stx as f32 * scale_x - 3.0,
                my + sty as f32 * scale_y - 3.0,
                7.0,
                7.0,
            ),
            Color::rgb(0.35, 0.75, 0.95),
        );
        let (px, _, _, _) = player.hitbox();
        let ptx = world.wrap_tx((px / TILE).floor() as i32);
        let pty = (player.y / TILE).floor() as i32;
        draw.fill_rect(
            Rect::new(
                mx + ptx as f32 * scale_x - 3.0,
                my + pty as f32 * scale_y - 3.0,
                7.0,
                7.0,
            ),
            Color::rgb(1.0, 0.95, 0.55),
        );
    }
}

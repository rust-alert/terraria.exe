//! HUD：左上快捷栏（原版 `GUIHotbarDrawInner`）、右上生命/魔力（`FancyClassic` 资源集）。


use tr_content::queries::{BlockQueries, ItemQueries, NpcQueries, WallQueries};

use spark_types::{Color, Rect, Vec2};
use spark_renderer::HudCanvas;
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

/// 背包网格列数（原版 `Main.DrawInventory` 10 列 × 5 行）。
const BAG_COLS: usize = 10;
/// 原版 `Main.DrawInventory`：`inventoryScale = 0.85f`，玩家背包格从 `(20, 20)` 起、步进 `56 * 0.85`。
pub(crate) const INV_SCALE: f32 = 0.85;
/// 背包网格行数（原版 10 列 × 5 行 = 50 格）。
pub(crate) const LAYOUT_INV_ROWS: usize = 5;
pub(crate) const INV_TEX: f32 = 52.0;
/// 容器格槽底物理边长换算因子（`52 * 0.755`）。
pub(crate) const CONTAINER_TEX_SCALE: f32 = INV_TEX * CONTAINER_SCALE;
pub(crate) const INV_ORIGIN: f32 = 20.0;
/// 原版容器格（木箱/商店）`ChestUI.DrawSlots`：`inventoryScale = 0.755f`，从 `(73, invBottom=258)` 起。
pub(crate) const CONTAINER_X: f32 = 73.0;
pub(crate) const CONTAINER_Y: f32 = 258.0;
pub(crate) const CONTAINER_SCALE: f32 = 0.755;
/// 原版制作列表：`CraftingUI.DrawRecipesList` 在 `(76, 414 + adjY)` 下方。
pub(crate) const CRAFT_X: f32 = 76.0;
pub(crate) const CRAFT_Y: f32 = 414.0;

/// 原版 `(int)(origin + i * 56 * scale)`：格位坐标按整数截断。
fn inv_axis(origin: f32, i: usize, scale: f32) -> f32 {
    (origin + (i * 56) as f32 * scale) as i32 as f32
}

/// 背包格（含热栏行 `slot < 10`）左上角（Terraria UI 像素）。
pub(crate) fn inv_slot_pos_ui(slot: usize) -> (f32, f32) {
    (
        inv_axis(INV_ORIGIN, slot % BAG_COLS, INV_SCALE),
        inv_axis(INV_ORIGIN, slot / BAG_COLS, INV_SCALE),
    )
}

/// 背包格物理矩形（`k` = 物理像素 / UI 像素）。
pub(crate) fn inv_slot_rect(slot: usize, k: f32) -> Rect {
    let (x, y) = inv_slot_pos_ui(slot);
    let s = INV_TEX * INV_SCALE * k;
    Rect::new(x * k, y * k, s, s)
}

/// 容器格（木箱/商店，10×4）左上角（UI 像素）。
pub(crate) fn container_slot_pos_ui(index: usize) -> (f32, f32) {
    (
        inv_axis(CONTAINER_X, index % BAG_COLS, CONTAINER_SCALE),
        inv_axis(CONTAINER_Y, index / BAG_COLS, CONTAINER_SCALE),
    )
}

/// 容器格物理矩形。
pub(crate) fn container_slot_rect(index: usize, k: f32) -> Rect {
    let (x, y) = container_slot_pos_ui(index);
    let s = INV_TEX * CONTAINER_SCALE * k;
    Rect::new(x * k, y * k, s, s)
}

/// 护甲格（原版 `x = screenWidth - 64 - 28`，第一行 `y = 20`）。
pub(crate) fn equip_armor_rect(screen_w: f32, k: f32) -> Rect {
    let ui_w = screen_w / k.max(0.01);
    let s = INV_TEX * INV_SCALE * k;
    Rect::new((ui_w - 92.0) * k, INV_ORIGIN * k, s, s)
}

/// 饰品格（原版 `num40 = 3`：`(int)(20 + 3*56*0.85) + 4 = 166`）。
pub(crate) fn equip_acc_rect(screen_w: f32, k: f32) -> Rect {
    let ui_w = screen_w / k.max(0.01);
    let s = INV_TEX * INV_SCALE * k;
    let y = (INV_ORIGIN + (3 * 56) as f32 * INV_SCALE) as i32 as f32 + 4.0;
    Rect::new((ui_w - 92.0) * k, y * k, s, s)
}

/// 住房查询按钮（本重写交互入口，不占原版槽位）。
pub(crate) fn house_query_rect(screen_w: f32, _screen_h: f32, k: f32) -> Rect {
    let ui_w = screen_w / k.max(0.01);
    Rect::new((ui_w - 210.0) * k, 226.0 * k, 160.0 * k, 24.0 * k)
}

/// 原版 `CraftingUI.DrawRecipesList` 的 `adjY` 与 `middleY`（均由屏幕 UI 高度决定）。
pub(crate) fn craft_adj_middle(ui_h: f32) -> (f32, f32) {
    let mut adj_y = ((ui_h - 600.0) / 2.0) as i32 as f32;
    let mut middle_y = (ui_h / 600.0 * 250.0) as i32 as f32;
    if ui_h < 700.0 {
        adj_y = ((ui_h - 508.0) / 2.0) as i32 as f32;
        middle_y = (ui_h / 600.0 * 200.0) as i32 as f32;
    } else if ui_h < 850.0 {
        middle_y = (ui_h / 600.0 * 225.0) as i32 as f32;
    }
    (adj_y, middle_y)
}

/// 原版制作配方格布局：`availableRecipeY = (i - focus) * 65`，
/// `scale = clamp(100 / (|dy| + 100), 0.75, 1)`，`x = (int)(46 - 26*scale)`，
/// `y = (int)(410 + dy*scale - 30*scale + adjY)`，边缘 100 px 内按 `GetItemSlotColors` 淡出。
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CraftRowLayout {
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub alpha: u8,
}

pub(crate) fn craft_row_layout(i: usize, focus: usize, ui_h: f32) -> Option<CraftRowLayout> {
    let (adj_y, middle_y) = craft_adj_middle(ui_h);
    let dy = (i as f32 - focus as f32) * 65.0;
    if dy.abs() > middle_y {
        return None;
    }
    let scale = (100.0 / (dy.abs() + 100.0)).clamp(0.75, 1.0);
    let x = (46.0 - 26.0 * scale) as i32 as f32;
    let y = (410.0 + dy * scale - 30.0 * scale + adj_y) as i32 as f32;
    let alpha_before = if dy.abs() > middle_y - 100.0 {
        150.0 * (100.0 - (dy.abs() - (middle_y - 100.0))) * 0.01
    } else {
        220.0 + 50.0
    };
    let alpha = (alpha_before - 50.0).clamp(0.0, 255.0) as u8;
    Some(CraftRowLayout { x, y, scale, alpha })
}

/// 制作配方格的物理像素矩形；不在 `middleY` 范围内时返回 `None`。
pub(crate) fn craft_row_rect(i: usize, focus: usize, screen_h: f32, k: f32) -> Option<Rect> {
    let kk = k.max(0.01);
    let l = craft_row_layout(i, focus, screen_h / kk)?;
    let s = INV_TEX * l.scale * kk;
    Some(Rect::new(l.x * kk, l.y * kk, s, s))
}

/// 背包界面整体命中区域（网格 + 容器 + 装备列；制作列表行单独命中）。
pub(crate) fn inv_bounds_rect(screen_w: f32, screen_h: f32, k: f32) -> Rect {
    let ui_w = screen_w / k.max(0.01);
    let _ = screen_h;
    let grid_r = (INV_ORIGIN, INV_ORIGIN, 560.0 * INV_SCALE, 280.0 * INV_SCALE);
    let equip_r = (ui_w - 210.0, 0.0, 210.0, 400.0);
    let left = grid_r.0.min(CONTAINER_X).min(equip_r.0);
    let top = grid_r.1.min(equip_r.1);
    let right = (grid_r.0 + grid_r.2)
        .max(CONTAINER_X + 560.0 * CONTAINER_SCALE)
        .max(equip_r.0 + equip_r.2);
    let bottom = (grid_r.1 + grid_r.3)
        .max(CONTAINER_Y + 224.0 * CONTAINER_SCALE)
        .max(equip_r.1 + equip_r.3);
    Rect::new(left * k, top * k, (right - left) * k, (bottom - top) * k)
}

/// 原版 `GUIHotbarDrawInner` 热栏槽位：`(x, y, scale)`，单位为 Terraria UI 像素
/// （乘以 `dpi_scale` 得到物理像素）。
///
/// - `hotbarScale`：选中 1.0，其余 0.75；
/// - `y = (int)(20 + 22 * (1 - scale))`；
/// - `x` 从 20 起，步进 `(int)(52 * scale) + 4`（52 = `Inventory_Back` 宽度）。
pub(crate) fn hotbar_slots_ui(selected: usize) -> [(f32, f32, f32); HOTBAR_SLOTS] {
    let mut out = [(0.0, 0.0, 0.0); HOTBAR_SLOTS];
    let mut x = 20.0_f32;
    for (i, slot) in out.iter_mut().enumerate() {
        let s = if i == selected { 1.0 } else { 0.75 };
        let y = (20.0 + 22.0 * (1.0 - s)) as i32 as f32;
        *slot = (x, y, s);
        x += (52.0 * s) as i32 as f32 + 4.0;
    }
    out
}

/// 原版 `FancyClassic` 生命/魔力占据的右上区域（物理像素）。
fn vitals_rect(screen_w: f32, dpi_scale: f32) -> Rect {
    let k = dpi_scale.max(0.01);
    Rect::new(screen_w - 300.0 * k, 6.0 * k, 300.0 * k, 112.0 * k)
}

pub(crate) fn minimap_chip_rect() -> Rect {
    Rect::new(16.0, 16.0, 150.0, 64.0)
}


pub(crate) fn map_panel_rect(screen_w: f32, screen_h: f32) -> Rect {
    let w = (screen_w * 0.62).clamp(420.0, 720.0);
    let h = (screen_h * 0.58).clamp(320.0, 480.0);
    Rect::new((screen_w - w) * 0.5, (screen_h - h) * 0.5 - 20.0, w, h)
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
            let k = self.view.dpi_scale.max(0.01);
            for i in 0..crate::shop::MERCHANT_OFFERS.len().min(40) {
                if container_slot_rect(i, k).contains(p) {
                    return HudPointer::ShopRow(i);
                }
            }
            // 价格/钱币文字区（原版 `(504, 258)` 右侧）也吞点击但不购买。
            let ui_w = self.view.screen_w / k;
            let r = Rect::new(504.0 * k, 258.0 * k, ((ui_w - 504.0).max(0.0)) * k, 260.0 * k);
            if r.contains(p) {
                return HudPointer::Chrome;
            }
        }
        if self.play.bag_open {
            let k = self.view.dpi_scale.max(0.01);
            let bag_n = self.bag_n().min(40);
            let chest = self.play.chest_open.is_some();
            let box_r = inv_bounds_rect(self.view.screen_w, self.view.screen_h, k);
            if box_r.contains(p) {
                // 原版背包界面第 0 行 = 热栏 10 格（带槽号），其余行是背包口袋。
                for i in 0..HOTBAR_SLOTS {
                    if inv_slot_rect(i, k).contains(p) {
                        return HudPointer::Hotbar(i);
                    }
                }
                for i in 0..bag_n {
                    if inv_slot_rect(HOTBAR_SLOTS + i, k).contains(p) {
                        return HudPointer::BagSlot(i);
                    }
                }
                if equip_armor_rect(self.view.screen_w, k).contains(p) {
                    return HudPointer::ArmorSlot;
                }
                if equip_acc_rect(self.view.screen_w, k).contains(p) {
                    return HudPointer::AccessorySlot;
                }
                if house_query_rect(self.view.screen_w, self.view.screen_h, k).contains(p) {
                    return HudPointer::HouseQuery;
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
                        if container_slot_rect(i, k).contains(p) {
                            return HudPointer::ChestSlot(i);
                        }
                    }
                }
                return HudPointer::Chrome;
            }
            let vis = crate::craft::visible_indices(self.station_now());
            let focus = self.play.craft_focus.min(vis.len().saturating_sub(1));
            for (row, &ri) in vis.iter().enumerate() {
                if craft_row_rect(row, focus, self.view.screen_h, k).is_some_and(|r| r.contains(p)) {
                    return HudPointer::BagCraft(ri);
                }
            }
        }
        if self.play.map_open && map_panel_rect(self.view.screen_w, self.view.screen_h).contains(p) {
            return HudPointer::Chrome;
        }

        let k = self.view.dpi_scale.max(0.01);
        let sel = self
            .play
            .player
            .as_ref()
            .map(|p| p.inv.hotbar_sel)
            .unwrap_or(0);
        for (i, (x, y, s)) in hotbar_slots_ui(sel).iter().enumerate() {
            let slot_px = 52.0 * s * k;
            if Rect::new(x * k, y * k, slot_px, slot_px).contains(p) {
                return HudPointer::Hotbar(i);
            }
        }

        if vitals_rect(self.view.screen_w, k).contains(p) {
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
                // 原版 `HoverOverCraftingItemButton`：点未聚焦配方只把 `focusRecipe` 移到该行；
                // 点当前聚焦配方才真正制作。
                let vis = crate::craft::visible_indices(self.station_now());
                let focus = vis.iter().position(|&r| r == i).unwrap_or(0);
                let was_focused = self.play.craft_focus.min(vis.len().saturating_sub(1)) == focus;
                self.play.craft_focus = focus;
                let msg = if left && was_focused {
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

    /// 叠在 retained HUD 之上的屏幕空间装饰（迷你地图带 / 商店图标 / 全图 / 光标物 / 调试）。
    ///
    /// 快捷栏、心星、背包槽图标已由 `PlayingHudUi` 绘制，不再经本函数重复叠绘。
    pub(crate) fn paint_hud(&self, canvas: &mut impl HudCanvas) {
        let Some(player) = self.play.player.as_ref() else {
            return;
        };
        let Some(world) = self.play.world.as_ref() else {
            return;
        };

        // 迷你地形刻度条非原版默认 HUD，移除；坐标芯片已由 retained 层隐藏。

        if self.ui.debug_hud {
            self.paint_debug_overlay(canvas, player, world);
        }

        if self.play.shop_open {
            self.paint_shop(canvas);
        }
        if self.play.map_open {
            self.paint_map(canvas);
        }

        // 光标携带物跟鼠标：原版 `ItemSlot.Draw(ref inv, 21, mousePos)`，context 21 不画槽底，
        // 图标中心 = mouse + 52*cursorScale/2（cursorScale ≈ 1.0），数量在 mouse+(10,26)*scale、0.8 字号。
        if let Some(stack) = &self.play.cursor_stack {
            let (mx, my) = self.view.mouse;
            let k = self.view.dpi_scale.max(0.01);
            if let Some(view) = self.render.icon_atlas.view(stack.id) {
                let (dw, dh) = crate::ui::item_icon::icon_draw_size(view.w, view.h, k);
                let center = INV_TEX * 0.5 * k;
                canvas.tex_rect(
                    view.tex,
                    Rect::new(mx + center - dw * 0.5, my + center - dh * 0.5, dw, dh),
                    view.uv,
                    Color::rgba(1.0, 1.0, 1.0, 1.0),
                );
            }
            if stack.count > 1 {
                canvas.text(
                    mx + 10.0 * k,
                    my + 26.0 * k,
                    crate::ui::item_icon::ITEMSTACK_FONT * 0.8 * k,
                    Color::rgba(1.0, 1.0, 1.0, 1.0),
                    format!("{}", stack.count),
                );
            }
        }
    }

    fn paint_debug_overlay(
        &self,
        canvas: &mut impl HudCanvas,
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
        canvas.fill_rect(Rect::new(72.0, 64.0, 520.0, 72.0), Color::rgba(0.02, 0.04, 0.08, 0.88));
        canvas.text(84.0, 72.0, 12.0, Color::rgb(0.55, 1.0, 0.7), "F3 调试");
        canvas.text(
            84.0,
            92.0,
            12.0,
            TEXT_DIM,
            format!(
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
        canvas.text(84.0, 110.0, 12.0, TEXT_DIM, "I 背包  Esc 暂停  M 地图  E 交互");
    }

    pub(crate) fn paint_shop(&self, canvas: &mut impl HudCanvas) {
        // 原版商店格（10×4，`(73, 258)`，scale 0.755，`Inventory_Back6`）由 retained 槽位绘制；
        // 这里只叠商品图标（原版 `ItemSlot.Draw`：中心 slot+26*scale，尺寸按 `sizeLimit=32`）。
        let k = self.view.dpi_scale.max(0.01);
        let s = CONTAINER_TEX_SCALE * k;
        for (i, offer) in crate::shop::MERCHANT_OFFERS.iter().enumerate().take(40) {
            let (x_ui, y_ui) = container_slot_pos_ui(i);
            let (sx, sy) = (x_ui * k, y_ui * k);
            if let Some(view) = self.render.icon_atlas.view(offer.item) {
                let (dw, dh) = crate::ui::item_icon::icon_draw_size(view.w, view.h, s);
                let center = INV_TEX * 0.5 * s;
                canvas.tex_rect(
                    view.tex,
                    Rect::new(sx + center - dw * 0.5, sy + center - dh * 0.5, dw, dh),
                    view.uv,
                    Color::rgba(1.0, 1.0, 1.0, 1.0),
                );
            }
        }
    }

    pub(crate) fn paint_map(&self, canvas: &mut impl HudCanvas) {
        let Some(world) = self.play.world.as_ref() else {
            return;
        };
        let Some(player) = self.play.player.as_ref() else {
            return;
        };
        let box_r = map_panel_rect(self.view.screen_w, self.view.screen_h);
        // 面板 / 标题 / 视口底由 `MapPanel` retained 层绘制。

        let mx = box_r.x + 16.0;
        let my = box_r.y + 48.0;
        let mw = box_r.w - 32.0;
        let mh = box_r.h - 72.0;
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
            canvas.fill_rect(
                Rect::new(mx + x as f32 * scale_x, top, scale_x.max(1.0), col_h),
                ground,
            );
        }
        let (sx, sy) = world.spawn_pos();
        let stx = world.wrap_tx((sx / TILE).floor() as i32);
        let sty = (sy / TILE).floor() as i32;
        canvas.fill_rect(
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
        canvas.fill_rect(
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

#[cfg(test)]
mod tests {
    use super::*;

    /// 原版 `GUIHotbarDrawInner`：`hotbarScale` 第一个选中格 1.0，其余向 0.75 逼近；
    /// `y = (int)(20 + 22 * (1 - scale))`；`x` 从 20 起按 `(int)(52 * scale) + 4` 步进。
    #[test]
    fn hotbar_slots_follow_vanilla_offsets() {
        let slots = hotbar_slots_ui(0);
        assert_eq!(slots[0], (20.0, 20.0, 1.0));
        assert_eq!(slots[1], (76.0, 25.0, 0.75));
        // 选中格 1.0：步进 int(52 * 1) + 4 = 56；其余 0.75：步进 int(39) + 4 = 43。
        for i in 2..HOTBAR_SLOTS {
            let expect_x = 76.0 + 43.0 * (i as f32 - 1.0);
            assert_eq!(slots[i], (expect_x, 25.0, 0.75), "slot {i}");
        }

        // 选中间格：只有它回到 y=20、scale=1.0，且后面的横坐标整体右移 13。
        let mid = hotbar_slots_ui(5);
        assert_eq!(mid[0], (20.0, 25.0, 0.75));
        for i in 1..5 {
            assert_eq!(mid[i], (20.0 + 43.0 * i as f32, 25.0, 0.75), "slot {i}");
        }
        assert_eq!(mid[5], (20.0 + 43.0 * 5.0, 20.0, 1.0));
        assert_eq!(mid[6], (20.0 + 43.0 * 5.0 + 56.0, 25.0, 0.75));
    }

    /// `FancyClassic` 资源集占用 `screenW - 300 .. screenW`、`y = 15`（锚点）+ 行高；
    /// 物理像素要乘 `dpi_scale`。
    #[test]
    fn vitals_rect_is_vanilla_top_right_band() {
        let r = vitals_rect(1920.0, 1.5);
        assert_eq!((r.x, r.y, r.w, r.h), (1470.0, 9.0, 450.0, 168.0));
        let r1 = vitals_rect(1280.0, 1.0);
        assert_eq!((r1.x, r1.y, r1.w, r1.h), (980.0, 6.0, 300.0, 112.0));
    }

    /// 原版 `Main.DrawInventory`：`x = (int)(20 + i*56*0.85)`、`y = (int)(20 + j*56*0.85)`，
    /// 10 列 × 5 行，槽底 52×52，scale 0.85。
    #[test]
    fn inventory_grid_matches_vanilla_draw_inventory() {
        assert_eq!(inv_slot_pos_ui(0), (20.0, 20.0));
        // 20 + 47.6 = 67.6 → 截断 67
        assert_eq!(inv_slot_pos_ui(1), (67.0, 20.0));
        // 20 + 95.2 = 115.2 → 115
        assert_eq!(inv_slot_pos_ui(2), (115.0, 20.0));
        // 第 9 列：20 + 9*47.6 = 448.4 → 448
        assert_eq!(inv_slot_pos_ui(9), (448.0, 20.0));
        // 第 2 行第 0 列：20 + 47.6 = 67.6 → 67
        assert_eq!(inv_slot_pos_ui(10), (20.0, 67.0));
        // 第 5 行第 10 列（末端 49 格之外第 50 格位置）：20 + 4*47.6 = 210.4 → 210
        assert_eq!(inv_slot_pos_ui(49), (448.0, 210.0));
        // 物理像素：dpi k 下整体缩放，槽底边长 = 52 * 0.85 * k。
        let r = inv_slot_rect(0, 2.0);
        assert_eq!((r.x, r.y), (40.0, 40.0));
        assert!((r.w - 52.0 * 0.85 * 2.0).abs() < 1e-4);
        assert_eq!((r.w, r.h), (r.w, r.w));
        // 网格铺满 10×5：右缘 448 + 44.2 = 492.2，下缘 210 + 44.2 = 254.2，都在原版 hover 区 (20..496, 20..258) 内。
        let last = inv_slot_rect(49, 1.0);
        assert!(last.x + last.w <= 20.0 + 560.0 * INV_SCALE + 0.01);
        assert!(last.y + last.h <= 20.0 + 280.0 * INV_SCALE + 0.01);
    }

    /// 原版 `ChestUI.DrawSlots`：从 `(73, 258)` 起 10×4，scale 0.755。
    #[test]
    fn container_slots_match_vanilla_chest_ui() {
        assert_eq!(container_slot_pos_ui(0), (73.0, 258.0));
        // 73 + 42.28 = 115.28 → 115
        assert_eq!(container_slot_pos_ui(1), (115.0, 258.0));
        // 258 + 42.28 = 300.28 → 300
        assert_eq!(container_slot_pos_ui(10), (73.0, 300.0));
        let r = container_slot_rect(0, 1.0);
        assert!((r.w - 52.0 * CONTAINER_SCALE).abs() < 1e-4);
        // 10×4 的右下角仍在 495×427 区域内。
        let last = container_slot_rect(39, 1.0);
        assert!(last.x + last.w <= 73.0 + 560.0 * CONTAINER_SCALE + 0.01);
        assert!(last.y + last.h <= 258.0 + 224.0 * CONTAINER_SCALE + 0.01);
    }

    /// 原版装备列：`screenWidth - 64 - 28`，护甲 `y = 20`，饰品 `(int)(20+3*56*0.85)+4 = 166`。
    #[test]
    fn equip_column_matches_vanilla_coordinates() {
        let armor = equip_armor_rect(1920.0, 1.0);
        assert_eq!((armor.x, armor.y), (1828.0, 20.0));
        let acc = equip_acc_rect(1920.0, 1.0);
        assert_eq!((acc.x, acc.y), (1828.0, 166.0));
        // dpi 2.0：UI 坐标乘 2。
        let armor2 = equip_armor_rect(3840.0, 2.0);
        assert_eq!((armor2.x, armor2.y), (3656.0, 40.0));
    }

    /// 原版 `CraftingUI.DrawRecipesList`：600 高时 `adjY=0, middleY=250`；rows 步进 65，
/// `scale=clamp(100/(|dy|+100), 0.75, 1)`，`x=(int)(46-26*scale)`，
/// `y=(int)(410+dy*scale-30*scale+adjY)`，`|dy| > middleY` 不画。
    #[test]
    fn craft_rows_match_vanilla_recipes_list() {
        assert_eq!(craft_adj_middle(600.0), (46.0, 200.0));
        assert_eq!(craft_adj_middle(720.0), (60.0, 270.0));
        assert_eq!(craft_adj_middle(1080.0), (240.0, 450.0));

        // 600 高（<700 分支：adjY=46, middleY=200）、focus=0：
        // 第 0 行 scale 1 → 槽左上 (20, 410-30+46=426)，底色 α=220。
        let l0 = craft_row_layout(0, 0, 600.0).unwrap();
        assert_eq!((l0.x, l0.y, l0.scale, l0.alpha), (20.0, 426.0, 1.0, 220));
        // 第 1 行 dy=65 → scale=0.75，x=(int)(46-19.5)=26，y=(int)(410+48.75-22.5+46)=482。
        let l1 = craft_row_layout(1, 0, 600.0).unwrap();
        assert_eq!((l1.x, l1.y, l1.scale, l1.alpha), (26.0, 482.0, 0.75, 220));
        // 第 3 行 dy=195 ≤ 200 进入 100 px 淡出区，α 衰减到 0；第 4 行 dy=260 > 200 不画。
        let l3 = craft_row_layout(3, 0, 600.0).unwrap();
        assert_eq!(l3.alpha, 0);
        assert!(craft_row_layout(4, 0, 600.0).is_none());

        // 720 高（700..850 分支：adjY=60, middleY=270）：列表整体下移；末行 α=0。
        let l0_720 = craft_row_layout(0, 0, 720.0).unwrap();
        assert_eq!((l0_720.x, l0_720.y), (20.0, 440.0));
        let l4_720 = craft_row_layout(4, 0, 720.0).unwrap();
        assert_eq!(l4_720.alpha, 0);

        // 聚焦第 2 条时它移到列表中央（dy=0），其他行按 (i-focus)*65 排布。
        let centered = craft_row_layout(2, 2, 600.0).unwrap();
        assert_eq!((centered.x, centered.y, centered.scale), (20.0, 426.0, 1.0));
        let r = craft_row_rect(2, 2, 600.0, 1.0).unwrap();
        assert_eq!((r.x, r.y, r.w, r.h), (20.0, 426.0, 52.0, 52.0));
        // 2 倍 dpi 下物理矩形乘 k（UI 高度仍为 600，故 adjY/middleY 不变）。
        let r2 = craft_row_rect(2, 2, 1200.0, 2.0).unwrap();
        assert_eq!((r2.x, r2.y, r2.w, r2.h), (40.0, 852.0, 104.0, 104.0));
    }

    /// 背包界面命中区必须覆盖 10×5 网格但不吞掉屏幕右下大片世界。
    #[test]
    fn inv_bounds_cover_grid_only() {
        let b = inv_bounds_rect(1920.0, 1080.0, 1.0);
        let last = inv_slot_rect(49, 1.0);
        assert!(b.x <= 20.0 && b.y <= 20.0);
        assert!(b.x + b.w >= last.x + last.w);
        assert!(b.y + b.h >= last.y + last.h);
        // 右下区域不吞。
        assert!(!b.contains(Vec2::new(1500.0, 900.0)));
    }
}

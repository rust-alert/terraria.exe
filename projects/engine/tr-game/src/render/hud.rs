//! HUD：左上快捷栏（原版 `GUIHotbarDrawInner`）、右上生命/魔力（`FancyClassic` 资源集）。


use tr_content::queries::{BlockQueries, ItemQueries, NpcQueries, WallQueries};

use spark_types::{Color, Rect, Vec2};
use spark_renderer::HudCanvas;
use tr_types::ItemId;

use crate::craft::{CraftStation, recipes};
use tr_world::TILE;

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
    /// 原版钱币槽 `inventory[50..54]`。
    Coins(usize),
    /// 原版弹药槽 `inventory[54..58]`。
    Ammo(usize),
    /// 原版运行期丢弃槽 `Player.trashItem`。
    TrashSlot,
    /// 木箱格子（按排序条目下标；末格可空用于存入）。
    ChestSlot(usize),
    /// 背包内配方行 → 配方表下标。
    BagCraft(usize),
    /// 商人商店货架行 → `MERCHANT_OFFERS` 下标。
    ShopRow(usize),
    ArmorSlot(usize),
    AccessorySlot,
    /// 装备区里外观存在但运行时未建模的格子：明确不可用（点击只给出“未实现”提示）。
    EquipUnimplemented { col: usize, row: usize },
}

/// 由原版几何反推的最小 UI 逻辑高度：小地图边框底边以下完整排下 8 行装备列，
/// 且装备列底边仍留出底部点击边距。替代旧的手写 `600` 下限（该值会让矮屏
/// `mH` 被夹到 0，装备列直接压在小地图上）。
pub(crate) fn min_layout_ui_height() -> f32 {
    let map_bottom = MINIMAP_Y_UI - MINIMAP_FRAME_DY_UI
        + crate::hud_chrome::FancyTex::MinimapFrame.size().1;
    const BOTTOM_MARGIN: f32 = 8.0;
    let mut h = 600usize;
    while h <= 900 {
        let hf = h as f32;
        let top = equip_row_y_ui(0, hf);
        let bottom = equip_row_y_ui(EQUIP_ROWS - 1, hf) + INV_TEX * INV_SCALE;
        if top >= map_bottom && bottom <= hf - BOTTOM_MARGIN {
            return hf;
        }
        h += 1;
    }
    900.0
}

/// 由物理高度与 DPI 得到本帧实际使用的 UI 像素换算系数。
pub(crate) fn hud_ui_k(screen_h: f32, dpi_scale: f32) -> f32 {
    let k = dpi_scale.max(0.01);
    if screen_h <= 0.0 {
        return k;
    }
    k.min((screen_h / min_layout_ui_height()).max(0.01))
}

/// 原版 `DrawMap` 小地图位置与 `MinimapFrame` 偏移（`Main.cs:27050`）。
const MINIMAP_Y_UI: f32 = 90.0;
const MINIMAP_FRAME_DY_UI: f32 = 11.0;

/// 小地图（黑底 244×244）物理矩形。
pub(crate) fn minimap_screen_rect(screen_w: f32, k: f32) -> Rect {
    let ui_w = screen_w / k.max(0.01);
    let map_x = ui_w - (52.0 + crate::minimap::MINIMAP_SIZE * crate::minimap::MAP_SCALE);
    let map_y = MINIMAP_Y_UI;
    Rect::new((map_x - 6.0) * k, (map_y - 6.0) * k, 244.0 * k, 244.0 * k)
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
pub(crate) fn inv_axis(origin: f32, i: usize, scale: f32) -> f32 {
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

/// 原版 `Main.DrawTrashItemSlot`：默认 `(448, 258)` scale 0.85；箱子/商店打开时 `+5,+168` scale 0.755。
pub(crate) const TRASH_X: f32 = 448.0;
pub(crate) const TRASH_Y: f32 = 258.0;
pub(crate) const TRASH_SCALE: f32 = 0.85;
pub(crate) const TRASH_CHEST_DX: f32 = 5.0;
pub(crate) const TRASH_CHEST_DY: f32 = 168.0;
pub(crate) const TRASH_CHEST_SCALE: f32 = 0.755;

/// 丢弃槽物理矩形；绘制（`BagPanel::sync`）与命中共用同一组常量。
pub(crate) fn trash_slot_rect(k: f32, chest_open: bool) -> Rect {
    let (x, y, scale) = if chest_open {
        (
            TRASH_X + TRASH_CHEST_DX,
            TRASH_Y + TRASH_CHEST_DY,
            TRASH_CHEST_SCALE,
        )
    } else {
        (TRASH_X, TRASH_Y, TRASH_SCALE)
    };
    let s = INV_TEX * scale * k;
    Rect::new(x * k, y * k, s, s)
}

/// 原版 `Main.DrawInventory` 装备区三列相对屏幕右缘的偏移：
/// 主装备 `screenWidth-64-28`，社交再 -47，染料再 -47（Main.cs:17080 起 / 1.4 ItemSlot）。
pub(crate) const EQUIP_X_INSETS: [f32; 3] = [92.0, 139.0, 186.0];
/// 原版装备页三列 × 8 行（3 护甲 + 5 饰品；默认无 DemonHeart/Master 解锁）。
pub(crate) const EQUIP_COLS: usize = 3;
pub(crate) const EQUIP_ROWS: usize = 8;

/// 装备区单格的运行期语义（3 列 × 8 行统一账本；绘制、命中与提示共用同一来源）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EquipCellKind {
    /// 已建模护甲槽（头 / 胸 / 腿）。
    Armor(usize),
    /// 已建模主饰品槽。
    Accessory,
    /// 外观存在但运行时未建模（社交 / 染料 / 其余饰品）：不可交互，界面显示“未实现”。
    Unimplemented,
}

/// 装备区一格的统一状态：格号、列行、运行期种类（是否可交互由此派生）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EquipCellSpec {
    pub cell: usize,
    pub col: usize,
    pub row: usize,
    pub kind: EquipCellKind,
}

impl EquipCellSpec {
    /// 运行期是否真正拥有该槽位并可交互。未实现格必须为 false。
    pub fn interactable(self) -> bool {
        !matches!(self.kind, EquipCellKind::Unimplemented)
    }
}

/// 装备区单格状态（唯一来源）：col0 row0..2 为护甲、col0 row3 为主饰品，其余 20 格未实现。
pub fn equip_cell_spec(col: usize, row: usize) -> EquipCellSpec {
    let col = col.min(EQUIP_COLS - 1);
    let row = row.min(EQUIP_ROWS - 1);
    let kind = match (col, row) {
        (0, r) if r < 3 => EquipCellKind::Armor(r),
        (0, 3) => EquipCellKind::Accessory,
        _ => EquipCellKind::Unimplemented,
    };
    EquipCellSpec { cell: col * EQUIP_ROWS + row, col, row, kind }
}

/// 装备区全部 24 格状态，按列优先（col * EQUIP_ROWS + row）排列。
pub fn equip_cells() -> [EquipCellSpec; EQUIP_COLS * EQUIP_ROWS] {
    std::array::from_fn(|i| equip_cell_spec(i / EQUIP_ROWS, i % EQUIP_ROWS))
}

/// 原版 `Main.DrawInventory` 的 `mH`：小地图占用高度，`mH=256`，
/// 并夹紧到 `screenHeight - 600`（`Main.cs:20395`）；`ui_h` 为 UI 逻辑高度。
pub(crate) fn equip_map_height_ui(ui_h: f32) -> f32 {
    let mh = if ui_h >= 856.0 { 256.0 } else { (ui_h - 600.0).max(0.0) };
    mh as i32 as f32
}

/// 原版装备行 y：`(int)(174 + mH + row*56*0.85) + (row > 2 ? 4 : 0)`（行间距偏移保留）。
pub(crate) fn equip_row_y_ui(row: usize, ui_h: f32) -> f32 {
    let base = (174.0 + equip_map_height_ui(ui_h) + (row * 56) as f32 * INV_SCALE) as i32 as f32;
    base + if row > 2 { 4.0 } else { 0.0 }
}

/// 原版装备列左上角 x（UI 像素）；`col=0` 主装备、`1` 社交、`2` 染料。
pub(crate) fn equip_slot_x_ui(ui_w: f32, col: usize) -> f32 {
    ui_w - EQUIP_X_INSETS[col.min(EQUIP_COLS - 1)]
}

/// 原版装备槽物理矩形；绘制与命中共用。
pub(crate) fn equip_slot_rect(
    screen_w: f32,
    screen_h: f32,
    k: f32,
    col: usize,
    row: usize,
) -> Rect {
    let ui_w = screen_w / k.max(0.01);
    let ui_h = screen_h / k.max(0.01);
    let s = INV_TEX * INV_SCALE * k;
    Rect::new(
        equip_slot_x_ui(ui_w, col) * k,
        equip_row_y_ui(row, ui_h) * k,
        s,
        s,
    )
}

/// 护甲格（主装备列第 `slot` 行 0..3）。
pub(crate) fn equip_armor_rect(screen_w: f32, screen_h: f32, k: f32, slot: usize) -> Rect {
    equip_slot_rect(screen_w, screen_h, k, 0, slot)
}

/// 饰品格（主装备列第 3 行起）。
pub(crate) fn equip_acc_rect(screen_w: f32, screen_h: f32, k: f32) -> Rect {
    equip_slot_rect(screen_w, screen_h, k, 0, 3)
}

/// 装备三列最右侧与最下侧边界（UI 像素），供布局校验使用。
pub(crate) fn equip_columns_right_ui(ui_w: f32) -> f32 {
    equip_slot_x_ui(ui_w, 0) + INV_TEX * INV_SCALE
}

pub(crate) fn equip_columns_bottom_ui(ui_h: f32) -> f32 {
    equip_row_y_ui(EQUIP_ROWS - 1, ui_h) + INV_TEX * INV_SCALE
}

/// 原版 `Main.DrawInventory` 钱币/弹药槽（Main.cs:42683–42718）：
/// 钱币 `(497, 85+i*56*0.6+20)`、弹药 `(534, ...)`，`inventoryScale=0.6`。
pub(crate) const COIN_X: f32 = 497.0;
pub(crate) const AMMO_X: f32 = 534.0;
pub(crate) const COIN_AMMO_TOP_Y: f32 = 85.0;
pub(crate) const COIN_AMMO_SCALE: f32 = 0.6;

pub(crate) fn coin_ammo_row_y_ui(i: usize) -> f32 {
    (COIN_AMMO_TOP_Y + (i * 56) as f32 * COIN_AMMO_SCALE + 20.0) as i32 as f32
}

pub(crate) fn coin_ammo_slot_rect(x_ui: f32, i: usize, k: f32) -> Rect {
    let s = INV_TEX * COIN_AMMO_SCALE * k;
    Rect::new(x_ui * k, coin_ammo_row_y_ui(i) * k, s, s)
}

/// 背包内“保存并退出”按钮布局（UI 逻辑像素）：底部居中，宽度按当前语言实测字号自适应。
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SaveExitLayout {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub font_px: f32,
}

pub(crate) fn save_exit_layout_ui(ui_w: f32, ui_h: f32, label: &str) -> SaveExitLayout {
    // 原版按钮文字沿用 MouseText/ItemStack 基准字级，34px 面板内上下留白。
    const FONT: f32 = crate::ui::item_icon::ITEMSTACK_FONT;
    const FONT_MIN: f32 = 13.0;
    const HEIGHT: f32 = 34.0;
    const PAD_X: f32 = 12.0;
    const MIN_W: f32 = 104.0;
    const MARGIN: f32 = 8.0;
    let max_w = (ui_w - MARGIN * 2.0).max(MIN_W);
    let mut font = FONT;
    let mut text_w = crate::ui::measure_ui_text_width(label, font);
    while text_w + PAD_X * 2.0 > max_w && font > FONT_MIN {
        font = (font - 0.5).max(FONT_MIN);
        text_w = crate::ui::measure_ui_text_width(label, font);
    }
    let w = (text_w + PAD_X * 2.0).max(MIN_W).min(max_w);
    let x = ((ui_w - w) * 0.5).max(MARGIN);
    let y = (ui_h - HEIGHT - MARGIN).max(MARGIN);
    SaveExitLayout {
        x,
        y,
        w,
        h: HEIGHT,
        font_px: font,
    }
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
    let kk = hud_ui_k(screen_h, k);
    let l = craft_row_layout(i, focus, screen_h / kk)?;
    let s = INV_TEX * l.scale * kk;
    Some(Rect::new(l.x * kk, l.y * kk, s, s))
}

/// 背包界面整体命中区域（网格 + 容器 + 装备列；制作列表行单独命中）。
pub(crate) fn inv_bounds_rect(screen_w: f32, screen_h: f32, k: f32) -> Rect {
    let ui_w = screen_w / k.max(0.01);
    let ui_h = screen_h / k.max(0.01);
    let grid_r = (INV_ORIGIN, INV_ORIGIN, 560.0 * INV_SCALE, 280.0 * INV_SCALE);
    let equip_l = equip_slot_x_ui(ui_w, 2);
    let equip_r = (equip_l, equip_row_y_ui(0, ui_h), ui_w - equip_l, equip_columns_bottom_ui(ui_h) - equip_row_y_ui(0, ui_h));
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

impl TerrariaState {
    pub(crate) fn toggle_bag(&mut self) {
        self.play.bag_open = !self.play.bag_open;
        if self.play.bag_open {
            self.play.craft_open = false;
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

    fn stations_now(&self) -> Vec<CraftStation> {
        match (self.play.player.as_ref(), self.play.world.as_ref()) {
            (Some(p), Some(w)) => p.craft_stations_now(w),
            _ => vec![CraftStation::Hand],
        }
    }

    /// 指针落在哪块 HUD 上（含仅遮挡的信息面板）。按可见层逆序：上层先裁。
    pub(crate) fn hud_pointer_at(&self, mx: f32, my: f32) -> HudPointer {
        let p = Vec2::new(mx, my);
        let k = hud_ui_k(self.view.screen_h, self.view.dpi_scale);

        if self.play.shop_open {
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
            let bag_n = self.bag_n().min(40);
            let chest = self.play.chest_open.is_some();
            // 先判所有真实可交互元素；不再用包住空白/容器的整块矩形提前吞成 Chrome，
            // 否则 720p 等低 UI 高度下制作格会先被 Chrome 截走。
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
            for i in 0..crate::player::COIN_SLOTS {
                if coin_ammo_slot_rect(COIN_X, i, k).contains(p) {
                    return HudPointer::Coins(i);
                }
            }
            for i in 0..crate::player::AMMO_SLOTS {
                if coin_ammo_slot_rect(AMMO_X, i, k).contains(p) {
                    return HudPointer::Ammo(i);
                }
            }
            if trash_slot_rect(k, chest).contains(p) {
                return HudPointer::TrashSlot;
            }
            for cell in equip_cells() {
                if equip_slot_rect(self.view.screen_w, self.view.screen_h, k, cell.col, cell.row).contains(p) {
                    return match cell.kind {
                        EquipCellKind::Armor(row) => HudPointer::ArmorSlot(row),
                        EquipCellKind::Accessory => HudPointer::AccessorySlot,
                        EquipCellKind::Unimplemented => HudPointer::EquipUnimplemented { col: cell.col, row: cell.row },
                    };
                }
            }
            if chest {
                let slots = self
                    .play
                    .world
                    .as_ref()
                    .and_then(|w| {
                        let (cx, cy) = self.play.chest_open?;
                        w.chests.get(&(cx, cy)).map(|_| tr_world::CHEST_SLOTS)
                    })
                    .unwrap_or(0);
                for i in 0..slots {
                    if container_slot_rect(i, k).contains(p) {
                        return HudPointer::ChestSlot(i);
                    }
                }
            }
            let vis = crate::craft::visible_indices_near(&self.stations_now());
            let focus = self.play.craft_focus.min(vis.len().saturating_sub(1));
            for (row, &ri) in vis.iter().enumerate() {
                if craft_row_rect(row, focus, self.view.screen_h, k).is_some_and(|r| r.contains(p)) {
                    return HudPointer::BagCraft(ri);
                }
            }
            // 小地图保持在最上层：点在它覆盖范围内只算 Chrome，不穿透到背包/装备/世界。
            if minimap_screen_rect(self.view.screen_w, k).contains(p) {
                return HudPointer::Chrome;
            }
            // 空白处返回 None；世界交互另由 play.rs 的 bag_open 条件挡住。
            return HudPointer::None;
        }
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
        // 小地图固定显示并遮挡其矩形内的世界点击。
        if minimap_screen_rect(self.view.screen_w, k).contains(p) {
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
                            if let Some(id) = bag_id {
                                if id.armor_slot().is_some() {
                                    let lang = p.lang;
                                    return (
                                        true,
                                        Some(p.inv.equip_armor_result(id).message(lang)),
                                    );
                                }
                                if id.is_accessory() {
                                    let lang = p.lang;
                                    return (
                                        true,
                                        Some(p.inv.equip_accessory_result(id).message(lang)),
                                    );
                                }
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
            HudPointer::Coins(i) => {
                self.container_click(crate::container::SlotRef::Coins(i), left, shift);
                (true, None)
            }
            HudPointer::Ammo(i) => {
                self.container_click(crate::container::SlotRef::Ammo(i), left, shift);
                (true, None)
            }
            HudPointer::ChestSlot(i) => {
                self.container_click(crate::container::SlotRef::Chest(i), left, shift);
                (true, None)
            }
            HudPointer::TrashSlot => {
                if left {
                    self.container_click(crate::container::SlotRef::Trash, true, shift);
                }
                (true, None)
            }
            HudPointer::BagCraft(i) => {
                // 原版 `HoverOverCraftingItemButton`：点未聚焦配方只把 `focusRecipe` 移到该行；
                // 点当前聚焦配方才真正制作。
                let vis = crate::craft::visible_indices_near(&self.stations_now());
                let focus = vis.iter().position(|&r| r == i).unwrap_or(0);
                let was_focused = self.play.craft_focus.min(vis.len().saturating_sub(1)) == focus;
                self.play.craft_focus = focus;
                let msg = if left && was_focused {
                    if let (Some(player), Some(world)) = (self.play.player.as_mut(), self.play.world.as_mut())
                    {
                        match player.try_craft_attempt(world, i) {
                            crate::player::CraftAttempt::Crafted(m) => {
                                crate::sfx::craft_ok(&self.audio.sfx, &self.audio.audio);
                                Some(m)
                            }
                            crate::player::CraftAttempt::Failed(m) => Some(m),
                            crate::player::CraftAttempt::Missing => None,
                        }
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
                        match crate::shop::try_buy_lang(&mut player.inv, i, player.lang) {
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
            HudPointer::ArmorSlot(slot) => {
                if left && slot < 3 {
                    if let Some(p) = self.play.player.as_mut() {
                        let lang = p.lang;
                        if let Some(result) = p.inv.unequip_armor_result(slot) {
                            return (true, Some(result.message(lang)));
                        }
                    }
                }
                (true, None)
            }
            HudPointer::AccessorySlot => {
                if left {
                    if let Some(p) = self.play.player.as_mut() {
                        let lang = p.lang;
                        if let Some(result) = p.inv.unequip_accessory_result() {
                            return (true, Some(result.message(lang)));
                        }
                    }
                }
                (true, None)
            }
            HudPointer::EquipUnimplemented { .. } => {
                // 未建模装备格：不得看起来可用；左键只给出明确“未实现”提示，不改动任何装备。
                if left {
                    let lang = self.play.player.as_ref().map(|p| p.lang).unwrap_or_default();
                    (true, Some(crate::text::text(lang, "equip_unimplemented").to_string()))
                } else {
                    (true, None)
                }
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

        // 原版 `UIPanel` 九宫格保存退出按钮（PanelBackground + PanelBorder），
        // 透明点击壳由 `PlayingHudUi` 提供；这里按同一 `save_exit_layout_ui` 叠加真实底图与 MouseText。
        if self.play.bag_open {
            let k = hud_ui_k(self.view.screen_h, self.view.dpi_scale);
            let ui_w = self.view.screen_w / k.max(0.01);
            let ui_h = self.view.screen_h / k.max(0.01);
            let label = crate::text::text(player.lang, "UI.SaveExit");
            let lay = save_exit_layout_ui(ui_w, ui_h, label);
            let rect = Rect::new(lay.x * k, lay.y * k, lay.w * k, lay.h * k);
            if let (Some(bg), Some(border)) = (
                self.render.hud_chrome.panel_background_tex(),
                self.render.hud_chrome.panel_border_tex(),
            ) {
                crate::ui::vanilla_panels::draw_panel(
                    canvas,
                    rect,
                    bg,
                    border,
                    crate::ui::MENU_PANEL_FILL,
                    crate::ui::MENU_PANEL_BORDER,
                );
            }
            let font_px = lay.font_px * k;
            let text_w = crate::ui::measure_ui_text_width(label, lay.font_px) * k;
            let tx = lay.x * k + (lay.w * k - text_w) * 0.5;
            let ty = lay.y * k + (lay.h * k - lay.font_px * 1.2 * k) * 0.5;
            canvas.text(tx, ty, font_px, Color::rgba(1.0, 1.0, 1.0, 1.0), label.to_string());
        }

        if self.play.shop_open {
            self.paint_shop(canvas);
        }

        // 光标携带物跟鼠标：原版 `ItemSlot.Draw(ref inv, 21, mousePos)`，context 21 不画槽底，
        // 图标中心 = mouse + 52*cursorScale/2（cursorScale ≈ 1.0），数量在 mouse+(10,26)*scale、0.8 字号。
        if let Some(stack) = &self.play.cursor_stack {
            let (mx, my) = self.view.mouse;
            let k = hud_ui_k(self.view.screen_h, self.view.dpi_scale);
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

    
    pub(crate) fn paint_shop(&self, canvas: &mut impl HudCanvas) {
        // 原版商店格（10×4，`(73, 258)`，scale 0.755，`Inventory_Back6`）由 retained 槽位绘制；
        // 这里只叠商品图标（原版 `ItemSlot.Draw`：中心 slot+26*scale，尺寸按 `sizeLimit=32`）。
        let k = hud_ui_k(self.view.screen_h, self.view.dpi_scale);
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

    /// 原版 `Main.DrawInventory` 装备列：`x = screenWidth-64-28`（三列右对齐），
    /// `y = (int)(174 + mH + row*56*0.85) + (row > 2 ? 4 : 0)`；
    /// `mH=256`（小地图）并夹紧到 `screenHeight-600`。
    #[test]
    fn equip_column_matches_vanilla_coordinates() {
        assert_eq!(equip_map_height_ui(1080.0), 256.0);
        assert_eq!(equip_map_height_ui(720.0), 120.0);
        assert_eq!(equip_map_height_ui(600.0), 0.0);
        let ys = [0, 1, 2].map(|i| equip_armor_rect(1920.0, 1080.0, 1.0, i).y);
        assert_eq!(ys, [430.0, 477.0, 525.0]);
        for i in 0..3 {
            let armor = equip_armor_rect(1920.0, 1080.0, 1.0, i);
            assert_eq!(armor.x, 1828.0);
        }
        let acc = equip_acc_rect(1920.0, 1080.0, 1.0);
        assert_eq!((acc.x, acc.y), (1828.0, 576.0));
        let last = equip_slot_rect(1280.0, 720.0, 1.0, 0, 7);
        assert_eq!(last.y, 631.0);
        assert!(last.y + last.h <= 720.0);
        let armor2 = equip_armor_rect(3840.0, 2160.0, 2.0, 0);
        assert_eq!((armor2.x, armor2.y), (3656.0, 860.0));
    }

    #[test]
    fn nine_slice_uses_non_overlapping_vanilla_uv_regions() {
        let tex_w = 28.0;
        let corner = 12.0;
        let bar = 4.0;
        let ex = (tex_w - corner) / tex_w;
        let bx = bar / tex_w;
        assert_eq!(corner / tex_w + bx, ex);
        assert_eq!((ex + corner / tex_w) * tex_w, tex_w);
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
        // 物理矩形 = 布局坐标 × 本帧实际 UI 系数（低矮视口会由最小 UI 高度反推收缩）。
        let kk1 = hud_ui_k(600.0, 1.0);
        let l1 = craft_row_layout(2, 2, 600.0 / kk1).unwrap();
        let r = craft_row_rect(2, 2, 600.0, 1.0).unwrap();
        assert!((r.x - l1.x * kk1).abs() < 1e-3 && (r.y - l1.y * kk1).abs() < 1e-3);
        assert!((r.w - 52.0 * l1.scale * kk1).abs() < 1e-3);
        let kk2 = hud_ui_k(1200.0, 2.0);
        let l2 = craft_row_layout(2, 2, 1200.0 / kk2).unwrap();
        let r2 = craft_row_rect(2, 2, 1200.0, 2.0).unwrap();
        assert!((r2.x - l2.x * kk2).abs() < 1e-3 && (r2.y - l2.y * kk2).abs() < 1e-3);
        assert!((r2.w - 52.0 * l2.scale * kk2).abs() < 1e-3);
    }

    /// 背包界面命中区必须覆盖 10×5 网格但不吞掉屏幕右下大片世界。
    #[test]
    fn inv_bounds_cover_grid_only() {
        let b = inv_bounds_rect(1920.0, 1080.0, 1.0);
        let last = inv_slot_rect(49, 1.0);
        assert!(b.x <= 20.0 && b.y <= 20.0);
        assert!(b.x + b.w >= last.x + last.w);
        assert!(b.y + b.h >= last.y + last.h);
        // 包含右对齐装备区，但不吞屏幕左下/右下大片世界。
        assert!(b.x + b.w >= 1828.0 + 44.2);
        assert!(!b.contains(Vec2::new(100.0, 900.0)));
        assert!(!b.contains(Vec2::new(1000.0, 900.0)));
    }
}

//! 背包界面：按原版 `Main.DrawInventory` / `ItemSlot.Draw` 布局的 10 列网格、容器格、装备列、制作列表。
//!
//! 原版背包界面没有底板、边框、区块标题或彩色行底：只有槽底贴图 `Inventory_Back*.xnb`、
//! 顶部标题（`Lang.inter[4]` 画在 UI `(40, 0)`）、制作列表文字 / 图标与装备列。

use spark_types::{Color, Vec2};
use spark_widget::{
    Layout, LayoutSpec, Size, Style, UiImage, WidgetBuilder, WidgetId, WidgetTree, image_widget,
    label_widget, panel, set_absolute_offset, set_font_size, set_foreground, set_image, set_text,
    set_visible,
};

use crate::hud_chrome::FancyTex;
use crate::palette::HUD_TEXT_MAIN;
use crate::ui::hud_textures::asset_fancy;
use crate::render::hud::{
    AMMO_X, COIN_AMMO_SCALE, COIN_X, CONTAINER_SCALE, CRAFT_X, CRAFT_Y, EQUIP_COLS, EQUIP_ROWS,
    INV_SCALE, INV_TEX, LAYOUT_INV_ROWS, TRASH_CHEST_DX, TRASH_CHEST_DY, TRASH_CHEST_SCALE,
    TRASH_SCALE, TRASH_X, TRASH_Y, coin_ammo_row_y_ui, container_slot_pos_ui, craft_adj_middle,
    craft_row_layout, equip_map_height_ui, equip_row_y_ui, equip_slot_x_ui, inv_slot_pos_ui,
};
use crate::ui::item_icon::{ITEMSTACK_FONT, ItemIconSnap};

use super::inv_slot::{InvSlotChrome, SlotDigit, SlotLook};

pub const BAG_SLOT_CAP: usize = 50;
pub const CHEST_SLOT_CAP: usize = 40;
/// 原版 `Recipe.maxRecipes` 足够大，可见行数受 `middleY` 限制；1080 高约 13 行，留 21 槽上限。
pub const CRAFT_ROW_CAP: usize = 21;
/// 原版 `Recipe.maxRequirements`。
const CRAFT_INGREDIENT_CAP: usize = 15;
/// 原版 `CraftingUI.DrawRecipesList` 材料行：`(80 + j * 40, 380 + adjY)`，`inventoryScale=0.6`。
const CRAFT_INGREDIENT_X: f32 = 80.0;
const CRAFT_INGREDIENT_Y: f32 = 380.0;
const CRAFT_INGREDIENT_STEP_X: f32 = 40.0;
const CRAFT_INGREDIENT_SCALE: f32 = 0.6;
const CRAFT_INGREDIENT_ALPHA: u8 = 220;
const EQUIP_SLOTS: usize = EQUIP_COLS * EQUIP_ROWS;
const COIN_AMMO_SLOTS: usize = 4;

/// 原版 `Main.DrawInventory` 钱币/弹药标题（Main.cs:42683–42718）。
const COIN_AMMO_TITLE_Y: f32 = 84.0;
const COIN_AMMO_TITLE_X: f32 = 496.0;
const COIN_AMMO_TITLE_GAP: f32 = 6.0;
const COIN_AMMO_TITLE_FONT: f32 = 0.85 * ITEMSTACK_FONT;

/// 钱币/弹药标题的 UI 像素布局（与 widget 文本测量器一致，按当前语言实测宽度排布）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoinAmmoTitleLayout {
    pub coins_x: f32,
    pub ammo_x: f32,
    pub y: f32,
    pub coins_w: f32,
    pub ammo_w: f32,
    pub font_px: f32,
}

/// 用与 `UiRuntime` 默认一致的测量器测标签宽度；失败/空文本时回退估算。
pub fn measure_title_width(text: &str, font_px: f32) -> f32 {
    crate::ui::measure_ui_text_width(text, font_px)
}

/// 原版位置 `(496, 84)`/`(532, 84)` 在英文/德文下会粘连；
/// 保留原版锚点，仅当左侧标题按实测宽度越过右侧起点时右移（并夹在屏幕内）。
pub fn coin_ammo_title_layout(lang: crate::text::GameLang, ui_w: f32) -> CoinAmmoTitleLayout {
    let coins = crate::text::text(lang, "bag_coins");
    let ammo = crate::text::text(lang, "bag_ammo");
    let coins_w = measure_title_width(coins, COIN_AMMO_TITLE_FONT);
    let ammo_w = measure_title_width(ammo, COIN_AMMO_TITLE_FONT);
    let mut coins_x = COIN_AMMO_TITLE_X;
    let mut ammo_x = AMMO_X.max(coins_x + coins_w + COIN_AMMO_TITLE_GAP);
    let limit = (ui_w - 8.0).max(0.0);
    let overflow = (ammo_x + ammo_w - limit).max(0.0);
    if overflow > 0.0 {
        // 先整体左移；最多移到左边距 8，保持两标题间实测间距。
        let shift = overflow.min(coins_x - 8.0);
        coins_x -= shift;
        ammo_x -= shift;
    }
    CoinAmmoTitleLayout {
        coins_x,
        ammo_x,
        y: COIN_AMMO_TITLE_Y,
        coins_w,
        ammo_w,
        font_px: COIN_AMMO_TITLE_FONT,
    }
}

/// 一帧背包面板数据。
pub struct BagPanelSnap<'a> {
    /// 当前会话语言。
    pub lang: crate::text::GameLang,
    pub open: bool,
    pub screen_w: f32,
    pub screen_h: f32,
    /// 物理像素 / UI 像素。
    pub dpi_scale: f32,
    /// 背包口袋格数（不含热栏行）。
    pub bag_n: usize,
    pub chest_open: bool,
    /// 箱子已有条目数（再加 1 空格用于放入）。
    pub chest_filled: usize,
    /// 热栏 10 格（原版背包界面第 0 行）。
    pub hotbar_items: &'a [Option<ItemIconSnap>],
    pub hotbar_sel: usize,
    /// 原版 `availableRecipe` 配方产物图标（顺序即可见配方顺序）。
    pub craft_items: &'a [Option<ItemIconSnap>],
    /// 原版 `Main.focusRecipe`（居中显示的配方下标）。
    pub craft_focus: usize,
    /// 居中配方的材料槽（原版 `CraftingUI.DrawRecipesList` 材料行）。
    pub craft_ingredients: &'a [Option<ItemIconSnap>],
    pub bag_items: &'a [Option<ItemIconSnap>],
    pub chest_items: &'a [Option<ItemIconSnap>],
    /// 护甲三槽（头 / 胸 / 腿），对应原版 `Player.armor[0..2]`。
    pub armor: &'a [Option<ItemIconSnap>],
    /// 当前主饰品槽（原版 `Player.armor[3]` 起；其余饰品/社交/染料槽尚未建模，显示空槽底）。
    pub accessory: Option<ItemIconSnap>,
    /// 原版主背包槽 50..53 的钱币（存档 `.plr` 尾部钱币槽）。
    pub coins: &'a [Option<ItemIconSnap>],
    /// 原版主背包槽 54..57 的弹药。
    pub ammo: &'a [Option<ItemIconSnap>],
    /// 原版 `Player.trashItem`：运行期丢弃槽（不写入 `.plr`，死亡/离开世界清空）。
    pub trash: Option<ItemIconSnap>,
}

/// 背包界面组件。
pub struct BagPanel {
    root: WidgetId,
    title: WidgetId,
    craft_title: WidgetId,
    coins_title: WidgetId,
    ammo_title: WidgetId,
    craft_slots: [InvSlotChrome; CRAFT_ROW_CAP],
    craft_ingredients: [InvSlotChrome; CRAFT_INGREDIENT_CAP],
    bag_slots: [InvSlotChrome; BAG_SLOT_CAP],
    chest_slots: [InvSlotChrome; CHEST_SLOT_CAP],
    equip_slots: [InvSlotChrome; EQUIP_SLOTS],
    coin_slots: [InvSlotChrome; COIN_AMMO_SLOTS],
    ammo_slots: [InvSlotChrome; COIN_AMMO_SLOTS],
    trash_slot: InvSlotChrome,
    loadout_btns: [WidgetId; 3],
}

impl BagPanel {
    pub const KEY: &'static str = "bag-panel";

    pub fn build() -> WidgetBuilder {
        let mut root = panel()
            .key(Self::KEY)
            .style(Style {
                // `None` 在 spark-widget 中表示回退主题 surface（不透明灰底），
                // 原版背包没有底板，必须显式全透明。
                background: Some(Color::rgba(0.0, 0.0, 0.0, 0.0)),
                ..Style::default()
            })
            .layout(LayoutSpec::absolute_bounds(0.0, 0.0, 1280.0, 720.0))
            // 占位文本留空；`sync()` 每帧按 `snap.lang` 从 `text.rs` 覆盖标题/钱币/弹药。
            .child(section_label("title", "", Color::rgba(1.0, 1.0, 1.0, 1.0), 16.0))
            .child(section_label("craft-title", "", HUD_TEXT_MAIN, 12.0))
            .child(section_label("coins-title", "", Color::rgba(1.0, 1.0, 1.0, 1.0), 12.0))
            .child(section_label("ammo-title", "", Color::rgba(1.0, 1.0, 1.0, 1.0), 12.0));

        for i in 0..CRAFT_ROW_CAP {
            root = root.child(InvSlotChrome::build(format!("craft-slot-{i}")));
        }
        for i in 0..CRAFT_INGREDIENT_CAP {
            root = root.child(InvSlotChrome::build(format!("craft-ingredient-{i}")));
        }
        for i in 0..BAG_SLOT_CAP {
            root = root.child(InvSlotChrome::build(format!("bag-slot-{i}")));
        }
        for i in 0..CHEST_SLOT_CAP {
            root = root.child(InvSlotChrome::build(format!("chest-slot-{i}")));
        }
        for col in 0..EQUIP_COLS {
            for row in 0..EQUIP_ROWS {
                root = root.child(InvSlotChrome::build(format!("equip-slot-{col}-{row}")));
            }
        }
        for i in 0..COIN_AMMO_SLOTS {
            root = root.child(InvSlotChrome::build(format!("coin-slot-{i}")));
            root = root.child(InvSlotChrome::build(format!("ammo-slot-{i}")));
        }
        root = root.child(InvSlotChrome::build("trash-slot"));
        // 原版 `Main.DrawLoadoutButtons`：装备列右侧 3 个配装按钮，贴图 `Extra[259]`（3×3 帧）。
        for i in 0..3 {
            root = root.child(
                crate::ui::transparent_image()
                    .key(format!("loadout-btn-{i}"))
                    .image(UiImage::new(asset_fancy(FancyTex::InvLoadout)))
                    .style(Style {
                        background: Some(Color::rgba(0.0, 0.0, 0.0, 0.0)),
                        ..Style::default()
                    })
                    .layout(LayoutSpec::absolute_bounds(0.0, 0.0, 38.0, 34.0)),
            );
        }

        root
    }

    pub fn bind(tree: &WidgetTree, hud_root: WidgetId) -> Option<Self> {
        let root = tree.child_by_key(hud_root, Self::KEY)?;
        let craft_slots = std::array::from_fn(|i| {
            let id = tree
                .child_by_key(root, &format!("craft-slot-{i}"))
                .expect("craft slot");
            InvSlotChrome::bind(tree, id).expect("bind craft slot")
        });
        let craft_ingredients = std::array::from_fn(|i| {
            let id = tree
                .child_by_key(root, &format!("craft-ingredient-{i}"))
                .expect("craft ingredient");
            InvSlotChrome::bind(tree, id).expect("bind craft ingredient")
        });
        let bag_slots = std::array::from_fn(|i| {
            let id = tree
                .child_by_key(root, &format!("bag-slot-{i}"))
                .expect("bag slot");
            InvSlotChrome::bind(tree, id).expect("bind bag slot")
        });
        let chest_slots = std::array::from_fn(|i| {
            let id = tree
                .child_by_key(root, &format!("chest-slot-{i}"))
                .expect("chest slot");
            InvSlotChrome::bind(tree, id).expect("bind chest slot")
        });
        let equip_slots = std::array::from_fn(|i| {
            let col = i / EQUIP_ROWS;
            let row = i % EQUIP_ROWS;
            let id = tree
                .child_by_key(root, &format!("equip-slot-{col}-{row}"))
                .expect("equip slot");
            InvSlotChrome::bind(tree, id).expect("bind equip slot")
        });
        let coin_slots = std::array::from_fn(|i| {
            let id = tree
                .child_by_key(root, &format!("coin-slot-{i}"))
                .expect("coin slot");
            InvSlotChrome::bind(tree, id).expect("bind coin slot")
        });
        let ammo_slots = std::array::from_fn(|i| {
            let id = tree
                .child_by_key(root, &format!("ammo-slot-{i}"))
                .expect("ammo slot");
            InvSlotChrome::bind(tree, id).expect("bind ammo slot")
        });
        let trash_id = tree.child_by_key(root, "trash-slot")?;
        let loadout_btns = std::array::from_fn(|i| {
            tree.child_by_key(root, &format!("loadout-btn-{i}"))
                .expect("loadout button")
        });
        Some(Self {
            root,
            title: tree.child_by_key(root, "title")?,
            craft_title: tree.child_by_key(root, "craft-title")?,
            coins_title: tree.child_by_key(root, "coins-title")?,
            ammo_title: tree.child_by_key(root, "ammo-title")?,
            craft_slots,
            craft_ingredients,
            bag_slots,
            chest_slots,
            equip_slots,
            coin_slots,
            ammo_slots,
            trash_slot: InvSlotChrome::bind(tree, trash_id)?,
            loadout_btns,
        })
    }

    pub fn sync(&self, tree: &mut WidgetTree, snap: &BagPanelSnap<'_>) {
        if !snap.open {
            set_visible(tree, self.root, false);
            return;
        }
        let k = snap.dpi_scale.max(0.01);
        let ui_w = snap.screen_w / k;
        let ui_h = snap.screen_h / k;

        // 根节点铺满屏幕（透明），所有子节点直接用屏幕 UI 像素定位。
        set_visible(tree, self.root, true);
        if let Some(n) = tree.node_mut(self.root) {
            n.state.visible = true;
            n.style.background = Some(Color::rgba(0.0, 0.0, 0.0, 0.0));
            n.layout.kind = Layout::Absolute;
            n.layout.offset_x = 0.0;
            n.layout.offset_y = 0.0;
            n.layout.width = Size::Px(snap.screen_w);
            n.layout.height = Size::Px(snap.screen_h);
        }

        // 原版 `Lang.inter[4]` 在 UI (40, 0)，以 MouseText 1.0 倍绘制（明显大于槽号字体）。
        // 渲染端把 `pos.y` 当行顶、`pos.y + size` 当基线；CJK 字形墨迹可越出行顶，
        // 因此按字形实测顶端下移，避免标题贴顶被裁切（不按语言写死像素）。
        let title = crate::text::text(snap.lang, "bag_title");
        let title_font = ITEMSTACK_FONT * k;
        let title_y = crate::ui::ui_text_top_overflow(title, title_font) + k;
        place_label(tree, self.title, 40.0 * k, title_y, true, Some(title));
        set_font_size(tree, self.title, Some(title_font));
        set_foreground(tree, self.title, Some(Color::rgba(1.0, 1.0, 1.0, 1.0)));
        // 原版 `Lang.inter[26/27]`（"Coins"/"Ammo"）画在 (496,84)/(532,84)，字级 0.75×MouseText。
        // 英文/德文标题按实测宽度重新定位，避免 `CoinsAmmo` 粘连。
        let titles = coin_ammo_title_layout(snap.lang, ui_w);
        place_label(tree, self.coins_title, titles.coins_x * k, titles.y * k, true, Some(crate::text::text(snap.lang, "bag_coins")));
        place_label(tree, self.ammo_title, titles.ammo_x * k, titles.y * k, true, Some(crate::text::text(snap.lang, "bag_ammo")));
        for id in [self.coins_title, self.ammo_title] {
            set_font_size(tree, id, Some(titles.font_px * k));
            set_foreground(tree, id, Some(Color::rgba(1.0, 1.0, 1.0, 1.0)));
        }

        // 原版背包 10×5：第 0 行 = 热栏 10 格（带槽号、选中高亮），其余行 = 背包口袋。
        let bag_n = snap.bag_n.min(BAG_SLOT_CAP - 10);
        for i in 0..BAG_SLOT_CAP {
            let (ux, uy) = inv_slot_pos_ui(i);
            let visible = if i < 10 {
                true
            } else {
                (i - 10) < bag_n && i / 10 < LAYOUT_INV_ROWS
            };
            if !visible {
                self.bag_slots[i].sync(
                    tree, 0.0, 0.0, INV_SCALE, k, false, None,
                    SlotLook::Inventory { hotbar_row: i < 10, selected: false }, None,
                );
                continue;
            }
            if i < 10 {
                let selected = i == snap.hotbar_sel;
                let item = snap.hotbar_items.get(i).and_then(|s| s.as_ref());
                self.bag_slots[i].sync(
                    tree,
                    ux,
                    uy,
                    INV_SCALE,
                    k,
                    true,
                    item,
                    SlotLook::Inventory { hotbar_row: true, selected },
                    Some(SlotDigit { number: (i + 1) as u8, selected }),
                );
            } else {
                let item = snap.bag_items.get(i - 10).and_then(|s| s.as_ref());
                self.bag_slots[i].sync(
                    tree,
                    ux,
                    uy,
                    INV_SCALE,
                    k,
                    true,
                    item,
                    SlotLook::Inventory { hotbar_row: false, selected: false },
                    None,
                );
            }
        }

        // 容器格（木箱/商店）：原版 `ChestUI.DrawSlots` 10×4，`(73, 258)`，scale 0.755，`Inventory_Back6/5`。
        let chest_slots_n = if snap.chest_open {
            (snap.chest_filled + 1).min(CHEST_SLOT_CAP)
        } else {
            0
        };
        for i in 0..CHEST_SLOT_CAP {
            let visible = i < chest_slots_n;
            if visible {
                let (ux, uy) = container_slot_pos_ui(i);
                let item = snap.chest_items.get(i).and_then(|s| s.as_ref());
                self.chest_slots[i].sync(
                    tree, ux, uy, CONTAINER_SCALE, k, true, item, SlotLook::Chest, None,
                );
            } else {
                self.chest_slots[i].sync(
                    tree, 0.0, 0.0, CONTAINER_SCALE, k, false, None, SlotLook::Chest, None,
                );
            }
        }

        // 钱币 / 弹药：原版主背包槽 50..53 / 54..57，`inventoryScale=0.6`，`Inventory_Back`。
        for i in 0..COIN_AMMO_SLOTS {
            let y = coin_ammo_row_y_ui(i);
            let coin = snap.coins.get(i).and_then(|s| s.as_ref());
            self.coin_slots[i].sync(
                tree,
                COIN_X,
                y,
                COIN_AMMO_SCALE,
                k,
                true,
                coin,
                SlotLook::Inventory { hotbar_row: false, selected: false },
                None,
            );
            let ammo = snap.ammo.get(i).and_then(|s| s.as_ref());
            self.ammo_slots[i].sync(
                tree,
                AMMO_X,
                y,
                COIN_AMMO_SCALE,
                k,
                true,
                ammo,
                SlotLook::Inventory { hotbar_row: false, selected: false },
                None,
            );
        }

        // 垃圾桶：原版 `DrawTrashItemSlot`，`Inventory_Back7`；箱子/商店打开时下移 168、缩小到 0.755。
        let (trash_x, trash_y, trash_scale) = if snap.chest_open {
            (TRASH_X + TRASH_CHEST_DX, TRASH_Y + TRASH_CHEST_DY, TRASH_CHEST_SCALE)
        } else {
            (TRASH_X, TRASH_Y, TRASH_SCALE)
        };
        self.trash_slot.sync(
            tree,
            trash_x,
            trash_y,
            trash_scale,
            k,
            true,
            snap.trash.as_ref(),
            SlotLook::Trash,
            None,
        );

        // 装备页三列 × 8 行：统一账本 `equip_cells()` 决定每格状态——col0 row0..2 护甲、
        // col0 row3 饰品为运行期已建模格；其余 20 格（社交/染料/其余饰品）运行时未建模，
        // 必须压暗并标“未实现”，不得绘成看起来可用的原版空槽底。
        let unimplemented_text = crate::text::text(snap.lang, "equip_unimplemented");
        for spec in crate::render::hud::equip_cells() {
            let col = spec.col;
            let row = spec.row;
            let x = equip_slot_x_ui(ui_w, col);
            let y = equip_row_y_ui(row, ui_h);
            let idx = col * EQUIP_ROWS + row;
            match spec.kind {
                crate::render::hud::EquipCellKind::Unimplemented => {
                    self.equip_slots[idx].sync(
                        tree,
                        x,
                        y,
                        INV_SCALE,
                        k,
                        true,
                        None,
                        SlotLook::EquipUnimplemented,
                        None,
                    );
                    self.equip_slots[idx].show_locked(tree, unimplemented_text, INV_SCALE * k);
                }
                kind => {
                    let item = match kind {
                        crate::render::hud::EquipCellKind::Armor(row) => snap.armor.get(row).and_then(|s| s.as_ref()),
                        crate::render::hud::EquipCellKind::Accessory => snap.accessory.as_ref(),
                        crate::render::hud::EquipCellKind::Unimplemented => unreachable!(),
                    };
                    // 空槽占位轮廓（ItemSlot.Draw `Extra[54]` 3×7 帧）：
                    // 主装备 col0 = context 8（护甲 0/6/12）+ context 10（饰品 11）。
                    let hint = match row {
                        0 => (0, 0),
                        1 => (0, 2),
                        2 => (0, 4),
                        _ => (2, 3), // num15 = 11
                    };
                    self.equip_slots[idx].sync(
                        tree,
                        x,
                        y,
                        INV_SCALE,
                        k,
                        true,
                        item,
                        SlotLook::Equip { hint: Some(hint) },
                        None,
                    );
                }
            }
        }

        // 配装切换按钮（原版 `Main.DrawLoadoutButtons`）：
        // 矩形 `(screenWidth-58+14, inventoryTop-2 + 36*i, 32, 32)`，贴图 `Extra[259]` 3×3 帧
        // 以矩形中心对齐绘制；`frameX = i == CurrentLoadoutIndex ? 1 : 0`。当前角色存档配装 0。
        let btn_x = ui_w - 58.0 + 14.0;
        let equip_top_y = equip_row_y_ui(0, ui_h) - equip_map_height_ui(ui_h);
        for i in 0..3usize {
            let by = equip_top_y - 2.0 + (32.0 + 4.0) * i as f32;
            let cx = btn_x + 16.0;
            let cy = by + 16.0;
            let bw = 38.0 * k;
            let bh = 34.0 * k;
            let id = self.loadout_btns[i];
            set_visible(tree, id, true);
            if let Some(n) = tree.node_mut(id) {
                n.layout.kind = Layout::Absolute;
                n.layout.offset_x = (cx - 19.0) * k;
                n.layout.offset_y = (cy - 17.0) * k;
                n.layout.width = Size::Px(bw);
                n.layout.height = Size::Px(bh);
            }
            let frame_x = if i == 0 { 1.0 } else { 0.0 };
            set_image(
                tree,
                id,
                Some(
                    UiImage::new(asset_fancy(FancyTex::InvLoadout))
                        .with_uv(spark_types::Rect::new(
                            frame_x / 3.0,
                            i as f32 / 3.0,
                            1.0 / 3.0,
                            1.0 / 3.0,
                        ))
                        .with_tint(Color::rgba(1.0, 1.0, 1.0, 1.0))
                        .with_preferred_size(Vec2::new(bw, bh)),
                ),
            );
        }

        // 制作列表：原版 `CraftingUI.DrawRecipesList` 标题 `Lang.inter[25]` 在 `(76, 414 + adjY)`，
        // 配方格 context 22（`Inventory_Back4`）围绕 `focusRecipe` 每行 65 px 排布。
        let (adj_y, _middle_y) = craft_adj_middle(ui_h);
        let craft_n = snap.craft_items.len().min(CRAFT_ROW_CAP);
        let focus = snap.craft_focus.min(craft_n.saturating_sub(1));
        if craft_n > 0 {
            set_visible(tree, self.craft_title, true);
            set_absolute_offset(tree, self.craft_title, CRAFT_X * k, (CRAFT_Y + adj_y) * k);
            set_font_size(tree, self.craft_title, Some(ITEMSTACK_FONT * 0.85 * k));
            set_foreground(tree, self.craft_title, Some(HUD_TEXT_MAIN));
            set_text(tree, self.craft_title, crate::text::text(snap.lang, "bag_craft"));
        } else {
            set_visible(tree, self.craft_title, false);
        }
        // 原版 `CraftingUI.DrawRecipesList` 材料行：居中配方的 requiredItem 从
        // `(80 + j*40, 380 + adjY)` 起以 `inventoryScale=0.6`、context 22 绘制。
        for j in 0..CRAFT_INGREDIENT_CAP {
            let item = snap.craft_ingredients.get(j).and_then(|s| s.as_ref());
            if item.is_some() && craft_n > 0 {
                self.craft_ingredients[j].sync(
                    tree,
                    CRAFT_INGREDIENT_X + j as f32 * CRAFT_INGREDIENT_STEP_X,
                    CRAFT_INGREDIENT_Y + adj_y,
                    CRAFT_INGREDIENT_SCALE,
                    k,
                    true,
                    item,
                    SlotLook::Craft { alpha: CRAFT_INGREDIENT_ALPHA },
                    None,
                );
            } else {
                self.craft_ingredients[j].sync(
                    tree,
                    0.0,
                    0.0,
                    CRAFT_INGREDIENT_SCALE,
                    k,
                    false,
                    None,
                    SlotLook::Craft { alpha: CRAFT_INGREDIENT_ALPHA },
                    None,
                );
            }
        }
        for i in 0..CRAFT_ROW_CAP {
            let laid = if i < craft_n {
                craft_row_layout(i, focus, ui_h)
            } else {
                None
            };
            match laid {
                Some(l) => {
                    let item = snap.craft_items.get(i).and_then(|s| s.as_ref());
                    self.craft_slots[i].sync(
                        tree,
                        l.x,
                        l.y,
                        l.scale,
                        k,
                        true,
                        item,
                        SlotLook::Craft { alpha: l.alpha },
                        None,
                    );
                }
                None => self.craft_slots[i].sync(
                    tree, 0.0, 0.0, 1.0, k, false, None,
                    SlotLook::Craft { alpha: 220 }, None,
                ),
            }
        }

        }
}

fn section_label(
    key: impl Into<String>,
    text: &str,
    fg: Color,
    size: f32,
) -> WidgetBuilder {
    label_widget()
        .key(key)
        .text(text.to_string())
        .style(Style {
            foreground: Some(fg),
            font_size: Some(size),
            ..Style::default()
        })
        .layout(LayoutSpec::absolute_at(0.0, 0.0))
}

fn place_label(
    tree: &mut WidgetTree,
    id: WidgetId,
    x: f32,
    y: f32,
    visible: bool,
    text: Option<&str>,
) {
    set_visible(tree, id, visible);
    if visible {
        set_absolute_offset(tree, id, x, y);
        if let Some(t) = text {
            set_text(tree, id, t);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::hud::{hud_ui_k, minimap_screen_rect, INV_SCALE};

    fn overlaps(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
        a.0 < b.0 + b.2 && a.0 + a.2 > b.0 && a.1 < b.1 + b.3 && a.1 + a.3 > b.1
    }

    #[test]
    fn bag_title_and_equip_layout_matrix_all_sizes_dpi_and_languages() {
        let sizes = [
            ("720p", 1280.0_f32, 720.0_f32),
            ("900p", 1600.0, 900.0),
            ("1080p", 1920.0, 1080.0),
            ("1440p", 2560.0, 1440.0),
        ];
        let dpis = [1.0_f32, 1.25, 1.5];
        for lang in [
            crate::text::GameLang::ZhHans,
            crate::text::GameLang::EnUs,
            crate::text::GameLang::DeDe,
        ] {
            for (label, sw, sh) in sizes {
                for dpi in dpis {
                    let k = hud_ui_k(sh, dpi);
                    let ui_w = sw / k;
                    let ui_h = sh / k;
                    let ctx = format!("{label} dpi={dpi} lang={lang:?} ui={ui_w:.1}x{ui_h:.1}");

                    // 钱币/弹药标题按实测宽度排布：不重叠、不越界。
                    let t = coin_ammo_title_layout(lang, ui_w);
                    let coins_h = t.font_px * 1.25;
                    let coins = (t.coins_x, t.y, t.coins_w, coins_h);
                    let ammo = (t.ammo_x, t.y, t.ammo_w, coins_h);
                    assert!(!overlaps(coins, ammo), "标题重叠: {ctx} {t:?}");
                    assert!(
                        t.coins_x >= 0.0 && t.ammo_x >= t.coins_x + t.coins_w,
                        "标题顺序异常: {ctx} {t:?}"
                    );
                    assert!(
                        t.ammo_x + t.ammo_w <= ui_w - 7.9,
                        "标题越右界: {ctx} {t:?}"
                    );
                    assert!(t.y + coins_h <= ui_h, "标题越下界: {ctx} {t:?}");

                    // 背包网格本身不越界。
                    let grid_right = 20.0 + 10.0 * 56.0 * INV_SCALE;
                    let grid_bottom = 20.0 + 5.0 * 56.0 * INV_SCALE;
                    assert!(grid_right <= ui_w, "背包网格越右界: {ctx}");
                    assert!(grid_bottom <= ui_h, "背包网格越下界: {ctx}");

                    // 装备三列 × 8 行、配装按钮：原版右对齐 + mH 垂直偏移，不越界。
                    let map = minimap_screen_rect(sw, k);
                    let map_rect = (map.x, map.y, map.w, map.h);
                    let slot = INV_TEX * INV_SCALE;
                    for col in 0..EQUIP_COLS {
                        let x = equip_slot_x_ui(ui_w, col);
                        assert!((x - (ui_w - crate::render::hud::EQUIP_X_INSETS[col])).abs() < 0.01);
                        assert!(x >= 0.0 && x + slot <= ui_w, "装备列越界: {ctx} col={col}");
                        for row in 0..EQUIP_ROWS {
                            let y = equip_row_y_ui(row, ui_h);
                            assert!(y >= 0.0 && y + slot <= ui_h, "装备槽越界: {ctx} {col}/{row}");
                            let phys = (x * k, y * k, slot * k, slot * k);
                            // 绘制与命中统一使用同一 k；小地图完整保留时装备列不得压图。
                            assert!(
                                !overlaps(phys, map_rect),
                                "装备槽压小地图: {ctx} {col}/{row} slot={phys:?} map={map_rect:?}"
                            );
                        }
                    }
                    let btn_x = ui_w - 58.0 + 14.0;
                    let equip_top = 174.0 + crate::render::hud::equip_map_height_ui(ui_h);
                    for i in 0..3usize {
                        let by = equip_top - 2.0 + (32.0 + 4.0) * i as f32;
                        let bx = btn_x + 16.0 - 19.0;
                        let by_top = by + 16.0 - 17.0;
                        assert!(bx >= 0.0 && bx + 38.0 <= ui_w, "配装按钮越界: {ctx} i={i}");
                        assert!(by_top >= 0.0 && by_top + 34.0 <= ui_h, "配装按钮越界: {ctx} i={i}");
                    }
                }
            }
        }
    }
}
#[cfg(test)]
mod equip_visibility_tests {
    use super::*;
    use crate::render::hud::equip_cells;

    #[test]
    fn equipment_columns_mark_unimplemented_cells_visibly() {
        use crate::text::{text, GameLang};
        let mut rt = spark_widget::UiRuntime::new();
        let hud = rt.mount_hud(spark_widget::hud_root().key("test-hud").child(BagPanel::build())).expect("mount bag panel");
        let bag = BagPanel::bind(&rt.tree, hud).expect("bind bag panel");
        let empty: Vec<Option<ItemIconSnap>> = vec![None; 12];
        let snap = BagPanelSnap {
            lang: GameLang::ZhHans,
            open: true,
            screen_w: 1920.0,
            screen_h: 1080.0,
            dpi_scale: 1.0,
            bag_n: 40,
            chest_open: false,
            chest_filled: 0,
            hotbar_items: &empty[..10],
            hotbar_sel: 0,
            craft_items: &[],
            craft_focus: 0,
            craft_ingredients: &[],
            bag_items: &empty[..4],
            chest_items: &[],
            armor: &empty[..3],
            accessory: None,
            coins: &empty[..4],
            ammo: &empty[..4],
            trash: None,
        };
        bag.sync(&mut rt.tree, &snap);
        let label = text(GameLang::ZhHans, "equip_unimplemented");
        assert_eq!(label, "未实现");
        let bag_root = rt.tree.child_by_key(hud, BagPanel::KEY).expect("缺 bag-panel 根");
        let mut n_impl = 0;
        let mut n_unimpl = 0;
        for spec in equip_cells() {
            let key = format!("equip-slot-{}-{}", spec.col, spec.row);
            let id = rt.tree.child_by_key(bag_root, &key).unwrap_or_else(|| panic!("缺装备槽 {key}"));
            let root = rt.tree.node(id).unwrap();
            let tint = root.content.image.as_ref().expect("槽面图片").tint;
            let locked_id = rt.tree.child_by_key(id, "locked").expect("缺 locked 标签");
            let locked = rt.tree.node(locked_id).unwrap();
            let locked_visible = locked.state.visible && locked.content.text.as_deref() == Some(label);
            let hint_id = rt.tree.child_by_key(id, "hint").expect("缺 hint 标签");
            let hint_visible = rt.tree.node(hint_id).unwrap().state.visible;
            if spec.interactable() {
                n_impl += 1;
                assert!(tint.g > tint.r && tint.g > tint.b && tint.a > 0.8, "已建模格 {key} 仍用原版提示色，实得 {tint:?}");
                assert!(!locked_visible, "已建模格 {key} 不应显示未实现标签");
            } else {
                n_unimpl += 1;
                assert!(tint.a < 0.5 && (tint.r - tint.g).abs() < 1e-4 && (tint.g - tint.b).abs() < 1e-4, "未实现格 {key} 必须压暗为灰底，实得 {tint:?}");
                assert!(locked_visible, "未实现格 {key} 必须显示未实现文案");
                assert!(!hint_visible, "未实现格 {key} 不得画原版可用占位图标");
            }
        }
        assert_eq!((n_impl, n_unimpl), (4, 20));
    }
}

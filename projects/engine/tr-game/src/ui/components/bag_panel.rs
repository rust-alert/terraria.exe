//! 背包界面：按原版 `Main.DrawInventory` / `ItemSlot.Draw` 布局的 10 列网格、容器格、装备列、制作列表。
//!
//! 原版背包界面没有底板、边框、区块标题或彩色行底：只有槽底贴图 `Inventory_Back*.xnb`、
//! 顶部标题（`Lang.inter[4]` 画在 UI `(40, 0)`）、制作列表文字 / 图标与装备列。

use spark_types::Color;
use spark_widget::{
    Layout, LayoutSpec, Size, Style, WidgetBuilder, WidgetId, WidgetTree, label_widget, panel,
    set_absolute_offset, set_font_size, set_foreground, set_text, set_visible,
};

use crate::palette::HUD_TEXT_MAIN;
use crate::render::hud::{
    CONTAINER_SCALE, CRAFT_X, CRAFT_Y, INV_SCALE, LAYOUT_INV_ROWS, container_slot_pos_ui,
    craft_adj_middle, craft_row_layout, inv_axis, inv_slot_pos_ui,
};
use crate::ui::item_icon::{ITEMSTACK_FONT, ItemIconSnap};

use super::inv_slot::{InvSlotChrome, SlotDigit, SlotLook};

pub const BAG_SLOT_CAP: usize = 50;
pub const CHEST_SLOT_CAP: usize = 40;
/// 原版 `Recipe.maxRecipes` 足够大，可见行数受 `middleY` 限制；1080 高约 13 行，留 21 槽上限。
pub const CRAFT_ROW_CAP: usize = 21;

/// 原版护甲列相对屏幕右缘的偏移（`screenWidth - 64 - 28`）。
const EQUIP_X_INSET: f32 = 92.0;
/// 原版第一行 `y = 20`。
const EQUIP_ARMOR_Y: f32 = 20.0;
/// 原版饰品列：`(int)(20 + 3*56*0.85) + 4`。
const EQUIP_ACC_Y: f32 = 166.0;

/// 一帧背包面板数据。
pub struct BagPanelSnap<'a> {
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
    pub bag_items: &'a [Option<ItemIconSnap>],
    pub chest_items: &'a [Option<ItemIconSnap>],
    /// 护甲三槽（头 / 胸 / 腿），对应原版 `Player.armor[0..2]`。
    pub armor: &'a [Option<ItemIconSnap>],
    pub accessory: Option<ItemIconSnap>,
}

/// 背包界面组件。
pub struct BagPanel {
    root: WidgetId,
    title: WidgetId,
    craft_title: WidgetId,
    craft_slots: [InvSlotChrome; CRAFT_ROW_CAP],
    bag_slots: [InvSlotChrome; BAG_SLOT_CAP],
    chest_slots: [InvSlotChrome; CHEST_SLOT_CAP],
    armor_slots: [InvSlotChrome; 3],
    acc_slot: InvSlotChrome,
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
            .child(section_label("title", "物品栏", Color::rgba(1.0, 1.0, 1.0, 1.0), 16.0))
            .child(section_label("craft-title", "制作", HUD_TEXT_MAIN, 12.0));

        for i in 0..CRAFT_ROW_CAP {
            root = root.child(InvSlotChrome::build(format!("craft-slot-{i}")));
        }
        for i in 0..BAG_SLOT_CAP {
            root = root.child(InvSlotChrome::build(format!("bag-slot-{i}")));
        }
        for i in 0..CHEST_SLOT_CAP {
            root = root.child(InvSlotChrome::build(format!("chest-slot-{i}")));
        }
        for i in 0..3 {
            root = root.child(InvSlotChrome::build(format!("armor-slot-{i}")));
        }
        root = root.child(InvSlotChrome::build("acc-slot"));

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
        let armor_slots = std::array::from_fn(|i| {
            let id = tree
                .child_by_key(root, &format!("armor-slot-{i}"))
                .expect("armor slot");
            InvSlotChrome::bind(tree, id).expect("bind armor slot")
        });
        let acc_id = tree.child_by_key(root, "acc-slot")?;
        Some(Self {
            root,
            title: tree.child_by_key(root, "title")?,
            craft_title: tree.child_by_key(root, "craft-title")?,
            craft_slots,
            bag_slots,
            chest_slots,
            armor_slots,
            acc_slot: InvSlotChrome::bind(tree, acc_id)?,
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

        // 标题 `Lang.inter[4]` 在 UI (40, 0)。
        place_label(tree, self.title, 40.0 * k, 0.0, true, Some("物品栏"));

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

        // 装备列：原版 `screenWidth - 64 - 28`（= ui_w - 92），护甲三槽 y=(int)(20+i*56*0.85)，
        // 饰品 y=166，`Inventory_Back13`。
        for i in 0..3 {
            let y = inv_axis(EQUIP_ARMOR_Y, i, INV_SCALE);
            self.armor_slots[i].sync(
                tree,
                ui_w - EQUIP_X_INSET,
                y,
                INV_SCALE,
                k,
                true,
                snap.armor.get(i).and_then(|s| s.as_ref()),
                SlotLook::Equip,
                None,
            );
        }
        self.acc_slot.sync(
            tree,
            ui_w - EQUIP_X_INSET,
            EQUIP_ACC_Y,
            INV_SCALE,
            k,
            true,
            snap.accessory.as_ref(),
            SlotLook::Equip,
            None,
        );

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
            set_text(tree, self.craft_title, "制作");
        } else {
            set_visible(tree, self.craft_title, false);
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
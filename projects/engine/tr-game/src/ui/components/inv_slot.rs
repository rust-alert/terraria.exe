//! 通用物品格：原版 `ItemSlot.Draw` 的槽底 / 图标 / 数量（+ 背包热栏行槽号）。
//!
//! 不再绘制自造 ring/face 面板与绿色耐久条：原版泰拉瑞亚没有耐久条，
//! 槽底一律使用 `Content/Images/Inventory_Back*.xnb`。

use spark_types::{Color, Vec2};
use spark_widget::{
    Layout, LayoutSpec, Size, Style, UiImage, WidgetBuilder, WidgetId, WidgetTree, image_widget,
    label_widget, set_absolute_offset, set_font_size, set_foreground, set_image, set_text,
    set_visible,
};

use crate::hud_chrome::FancyTex;
use crate::ui::hud_textures::asset_fancy;

use super::super::item_icon::{
    ITEMSTACK_FONT, ItemIconSnap, SLOT_TEX, build_count_leaf, build_icon_leaf, place_item_count,
    place_item_icon,
};

/// 原版 `Main.inventoryBack = new Color(220, 220, 220, 220)`。
pub const INVENTORY_BACK: Color = Color::rgba(220.0 / 255.0, 220.0 / 255.0, 220.0 / 255.0, 220.0 / 255.0);
/// 原版 `ItemSlot.LoadoutSlotColors[0, 0] = new Color(50, 106, 64)`（护甲/饰品默认 loadout 色）。
const LOADOUT_ARMOR_RGB: (f32, f32, f32) = (50.0, 106.0, 64.0);

/// 槽位外观（原版 `ItemSlot.Draw` 的 context 分支）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotLook {
    /// context 0：背包界面；第 0..9 格（热栏行）用 `Inventory_Back9`，其余 `Inventory_Back`。
    Inventory { hotbar_row: bool, selected: bool },
    /// context 3：木箱格 `Inventory_Back5`。
    Chest,
    /// context 15：商店货架格 `Inventory_Back6`。
    Shop,
    /// 原版 `ItemSlot.Draw` 空装备格占位图标 `TextureAssets.Extra[54]`（3×7 帧）。
    /// `hint` 为 `(col, row)`；`None` 表示该槽位原版不画占位图标。
    Equip { hint: Option<(u8, u8)> },
    /// 装备区里运行时未建模的格子：保留原版列位但整体压暗、不画可用占位图，并显示“未实现”。
    EquipUnimplemented,
    /// context 22：制作配方格 `Inventory_Back4`；原版 `CraftingUI.DrawRecipesList` 把
    /// `Main.inventoryBack` 临时改为灰度 `(α, α, α, α)`（边缘淡出时 α 变小）。
    Craft { alpha: u8 },
    /// context 6：垃圾桶格 `Inventory_Back7`（`Main.DrawTrashItemSlot`）。
    Trash,
}

impl SlotLook {
    pub(crate) fn face_tex(self) -> FancyTex {
        match self {
            SlotLook::Inventory { hotbar_row: true, selected: true } => FancyTex::InvBack14,
            SlotLook::Inventory { hotbar_row: true, selected: false } => FancyTex::InvBack9,
            SlotLook::Inventory { hotbar_row: false, .. } => FancyTex::InvBack,
            SlotLook::Chest => FancyTex::InvBack5,
            SlotLook::Shop => FancyTex::InvBack6,
            SlotLook::Equip { .. } | SlotLook::EquipUnimplemented => FancyTex::InvBack13,
            SlotLook::Craft { .. } => FancyTex::InvBack4,
            SlotLook::Trash => FancyTex::InvBack7,
        }
    }

    fn face_tint(self) -> Color {
        match self {
            SlotLook::Equip { .. } => {
                // ItemSlot.GetColorByLoadout(0, ctx) = LoadoutSlotColors[0, 0] * Main.inventoryBack
                let m = 220.0 / 255.0;
                Color::rgba(
                    LOADOUT_ARMOR_RGB.0 / 255.0 * m,
                    LOADOUT_ARMOR_RGB.1 / 255.0 * m,
                    LOADOUT_ARMOR_RGB.2 / 255.0 * m,
                    m,
                )
            }
            SlotLook::EquipUnimplemented => {
                // 置灰压暗：未建模格子不得看起来像可用的原版装备槽。
                Color::rgba(0.16, 0.16, 0.16, 0.30)
            }
            SlotLook::Craft { alpha } => {
                let g = alpha as f32 / 255.0;
                Color::rgba(g, g, g, g)
            }
            _ => INVENTORY_BACK,
        }
    }
}

/// 槽号（原版 context 0 且 slot < 10 才有）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotDigit {
    pub number: u8,
    pub selected: bool,
}

/// 无数字键的槽位 chrome。
pub struct InvSlotChrome {
    root: WidgetId,
    face: WidgetId,
    hint: WidgetId,
    icon: WidgetId,
    count: WidgetId,
    digit: WidgetId,
    /// 未实现装备格的提示文案（仅未实现格显示）。
    locked: WidgetId,
}

impl InvSlotChrome {
    pub fn build(key: impl Into<String>) -> WidgetBuilder {
        let key = key.into();
        crate::ui::transparent_image()
            .key(key)
            .image(UiImage::new(asset_fancy(FancyTex::InvBack)))
            .style(Style {
                background: Some(Color::rgba(0.0, 0.0, 0.0, 0.0)),
                ..Style::default()
            })
            .layout(LayoutSpec::absolute_bounds(0.0, 0.0, SLOT_TEX, SLOT_TEX))
            // 空装备格占位图标先于物品图标绘制（ItemSlot.Draw 里占位先画、实际物品后盖）。
            .child(
                crate::ui::transparent_image()
                    .key("hint")
                    .image(UiImage::new(asset_fancy(FancyTex::InvHint)))
                    .style(Style {
                        background: Some(Color::rgba(0.0, 0.0, 0.0, 0.0)),
                        ..Style::default()
                    })
                    .layout(LayoutSpec::absolute_bounds(0.0, 0.0, 32.0, 32.0)),
            )
            .child(build_icon_leaf("icon"))
            .child(build_count_leaf("count"))
            .child(
                label_widget()
                    .key("digit")
                    .text("")
                    .style(Style {
                        foreground: Some(INVENTORY_BACK),
                        font_size: Some(ITEMSTACK_FONT),
                        ..Style::default()
                    })
                    .layout(LayoutSpec::absolute_at(0.0, 0.0)),
            )
            .child(
                label_widget()
                    .key("locked")
                    .text("")
                    .style(Style {
                        foreground: Some(Color::rgba(1.0, 1.0, 1.0, 0.62)),
                        font_size: Some(10.0),
                        ..Style::default()
                    })
                    .layout(LayoutSpec::absolute_at(0.0, 0.0)),
            )
    }

    pub fn bind(tree: &WidgetTree, root: WidgetId) -> Option<Self> {
        let ids = tree.children_by_keys(root, &["hint", "icon", "count", "digit", "locked"])?;
        Some(Self {
            root,
            face: root,
            hint: ids[0],
            icon: ids[1],
            count: ids[2],
            digit: ids[3],
            locked: ids[4],
        })
    }

    /// 在槽内显示“未实现”提示（仅未建模装备格调用；`s_px` 为槽位缩放后的 UI 像素尺度）。
    pub fn show_locked(&self, tree: &mut WidgetTree, text: &str, s_px: f32) {
        let s = s_px.max(0.01);
        set_visible(tree, self.locked, true);
        set_text(tree, self.locked, text);
        set_font_size(tree, self.locked, Some(10.0 * s / 0.85));
        set_foreground(tree, self.locked, Some(Color::rgba(1.0, 1.0, 1.0, 0.62)));
        set_absolute_offset(tree, self.locked, 6.0 * s, 17.0 * s);
    }

    /// `x/y` 为槽位左上角（UI 像素）；`scale` 为原版 `inventoryScale`；`k` 为物理/UI 换算。
    #[allow(clippy::too_many_arguments)]
    pub fn sync(
        &self,
        tree: &mut WidgetTree,
        x: f32,
        y: f32,
        scale: f32,
        k: f32,
        visible: bool,
        item: Option<&ItemIconSnap>,
        look: SlotLook,
        digit: Option<SlotDigit>,
    ) {
        set_visible(tree, self.root, visible);
        if !visible {
            return;
        }
        set_visible(tree, self.locked, false);
        let px = x * k;
        let py = y * k;
        let slot_px = SLOT_TEX * scale * k;
        let s_px = scale * k;
        if let Some(n) = tree.node_mut(self.face) {
            n.layout.kind = Layout::Absolute;
            n.layout.offset_x = px;
            n.layout.offset_y = py;
            n.layout.width = Size::Px(slot_px);
            n.layout.height = Size::Px(slot_px);
        }
        set_image(
            tree,
            self.face,
            Some(
                UiImage::new(asset_fancy(look.face_tex()))
                    .with_tint(look.face_tint())
                    .with_preferred_size(Vec2::new(slot_px, slot_px)),
            ),
        );

        // 根节点 face 已由 `sync` 摆到屏幕绝对坐标 (px, py)，其子节点 icon/count/digit
        // 用相对根节点的坐标：这里不能再传屏幕 px/py，否则会偏移两次（图标飞出槽外）。
        place_item_icon(tree, self.icon, item, 0.0, 0.0, s_px);
        place_item_count(tree, self.count, item, 0.0, 0.0, s_px);

        // 原版空槽占位图标：`TextureAssets.Extra[54]` 3×7 帧之一，α = 0.35，
        // 槽内居中、尺寸为 (34-2)×(34-2) 乘 inventoryScale。
        let hint_frame = match (look, item) {
            (SlotLook::Equip { hint: Some(frame) }, None) => Some(frame),
            _ => None,
        };
        match hint_frame {
            Some((col, row)) => {
                let col = col.min(2) as f32;
                let row = row.min(6) as f32;
                let size = (34.0 - 2.0) * s_px;
                let off = (SLOT_TEX * 0.5 - 16.0) * s_px;
                set_visible(tree, self.hint, true);
                if let Some(n) = tree.node_mut(self.hint) {
                    n.layout.kind = Layout::Absolute;
                    n.layout.offset_x = off;
                    n.layout.offset_y = off;
                    n.layout.width = Size::Px(size);
                    n.layout.height = Size::Px(size);
                }
                set_image(
                    tree,
                    self.hint,
                    Some(
                        UiImage::new(asset_fancy(FancyTex::InvHint))
                            .with_uv(spark_types::Rect::new(
                                col / 3.0,
                                row / 7.0,
                                1.0 / 3.0,
                                1.0 / 7.0,
                            ))
                            .with_tint(Color::rgba(1.0, 1.0, 1.0, 0.35))
                            .with_preferred_size(Vec2::new(size, size)),
                    ),
                );
            }
            None => {
                set_visible(tree, self.hint, false);
            }
        }

        // 槽号：原版 context 0 slot < 10：position + (6, 4 + (选中 ? -2 : 0)) * scale，
        // 选中时字放大 1.4 倍、色为白色 α200，否则 inventoryBack。
        match digit {
            Some(d) => {
                set_visible(tree, self.digit, true);
                let number = if d.number >= 10 { 0 } else { d.number };
                set_text(tree, self.digit, format!("{number}"));
                let font = ITEMSTACK_FONT * s_px * if d.selected { 1.4 } else { 1.0 };
                set_font_size(tree, self.digit, Some(font));
                let color = if d.selected {
                    Color::rgba(1.0, 1.0, 1.0, 200.0 / 255.0)
                } else {
                    INVENTORY_BACK
                };
                set_foreground(tree, self.digit, Some(color));
                let dy = if d.selected { 2.0 } else { 4.0 };
                // 相对 face 根节点定位（face 已在 px/py）。
                set_absolute_offset(tree, self.digit, 6.0 * s_px, dy * s_px);
            }
            None => {
                set_visible(tree, self.digit, false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn look_textures_match_item_slot_contexts() {
        assert_eq!(
            SlotLook::Inventory { hotbar_row: true, selected: false }.face_tex(),
            FancyTex::InvBack9
        );
        assert_eq!(
            SlotLook::Inventory { hotbar_row: false, selected: false }.face_tex(),
            FancyTex::InvBack
        );
        assert_eq!(SlotLook::Chest.face_tex(), FancyTex::InvBack5);
        assert_eq!(SlotLook::Shop.face_tex(), FancyTex::InvBack6);
        assert_eq!(SlotLook::Equip { hint: None }.face_tex(), FancyTex::InvBack13);
        assert_eq!(SlotLook::Craft { alpha: 220 }.face_tex(), FancyTex::InvBack4);
        assert_eq!(SlotLook::Trash.face_tex(), FancyTex::InvBack7);
        assert_eq!(SlotLook::Trash.face_tint(), INVENTORY_BACK);
        let craft = SlotLook::Craft { alpha: 220 }.face_tint();
        assert!((craft.r - 220.0 / 255.0).abs() < 1e-5);
        assert!((craft.a - 220.0 / 255.0).abs() < 1e-5);
        assert_eq!(
            SlotLook::Inventory { hotbar_row: false, selected: false }.face_tint(),
            INVENTORY_BACK
        );
        // 装备格底色 = LoadoutSlotColors[0,0] × inventoryBack。
        let eq = SlotLook::Equip { hint: None }.face_tint();
        assert!((eq.r - (50.0 / 255.0 * 220.0 / 255.0)).abs() < 1e-5);
        assert!((eq.g - (106.0 / 255.0 * 220.0 / 255.0)).abs() < 1e-5);
        assert!((eq.b - (64.0 / 255.0 * 220.0 / 255.0)).abs() < 1e-5);
        assert!((eq.a - 220.0 / 255.0).abs() < 1e-5);
    }
}
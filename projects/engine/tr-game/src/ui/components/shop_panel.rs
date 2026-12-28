//! 商人商店：按原版 `Main.DrawInventory` 的商店分支布局。
//!
//! 原版商店没有居中面板与行底：货架是 10×4 的 `Inventory_Back6` 槽（`(73, 258)`，scale 0.755），
//! 标题 `Lang.inter[28]` 与钱币（`DrawSavings`）在 UI `(504, invBottom=258)`。
//! 商品图标由 `paint_hud` 经 `HudCanvas` 叠到 `UiRenderBatch`。

use spark_types::Color;
use spark_widget::{
    Layout, LayoutSpec, Size, Style, WidgetBuilder, WidgetId, WidgetTree, label_widget, panel,
    set_absolute_offset, set_font_size, set_foreground, set_text, set_visible,
};

use crate::palette::{HUD_TEXT_DIM, HUD_TEXT_MAIN};
use crate::render::hud::{CONTAINER_SCALE, container_slot_pos_ui};
use crate::shop::MERCHANT_OFFERS;
use crate::ui::components::inv_slot::{InvSlotChrome, SlotLook};
use crate::ui::item_icon::ITEMSTACK_FONT;

/// 货架行数上限（与 10×4 商店槽对齐）。
pub const SHOP_ROW_CAP: usize = 40;
/// 货架槽位上限（10×4 容器格）。
const SHOP_SLOT_CAP: usize = 40;

/// 一帧商店面板数据。
pub struct ShopPanelSnap<'a> {
    /// 当前会话语言。
    pub lang: crate::text::GameLang,
    pub open: bool,
    pub screen_w: f32,
    pub screen_h: f32,
    pub dpi_scale: f32,
    pub subtitle: &'a str,
    /// `(可买, 品名, 价格文案)`。
    pub rows: &'a [(bool, String, String)],
}

/// 商店面板组件。
pub struct ShopPanel {
    root: WidgetId,
    title: WidgetId,
    coins: WidgetId,
    rows: [WidgetId; SHOP_ROW_CAP],
    slots: [InvSlotChrome; SHOP_SLOT_CAP],
}

/// 原版 `invBottom`（`Main.DrawInventory` 商店分支）。
const SHOP_TEXT_X: f32 = 504.0;
const SHOP_TEXT_Y: f32 = 258.0;

impl ShopPanel {
    pub const KEY: &'static str = "shop-panel";

    pub fn build() -> WidgetBuilder {
        debug_assert!(MERCHANT_OFFERS.len() <= SHOP_ROW_CAP);
        let mut root = panel()
            .key(Self::KEY)
            .style(Style {
                // 显式全透明：`None` 会回退主题 surface 灰底并盖住世界。
                background: Some(Color::rgba(0.0, 0.0, 0.0, 0.0)),
                ..Style::default()
            })
            .layout(LayoutSpec::absolute_bounds(0.0, 0.0, 1280.0, 720.0))
            .child(lab("title", "商店", Color::rgba(1.0, 1.0, 1.0, 1.0), 16.0))
            .child(lab("coins", "", HUD_TEXT_MAIN, 12.0));

        for i in 0..SHOP_ROW_CAP {
            root = root.child(lab(format!("row-{i}"), "", HUD_TEXT_MAIN, 12.0));
        }
        for i in 0..SHOP_SLOT_CAP {
            root = root.child(InvSlotChrome::build(format!("shop-slot-{i}")));
        }
        root
    }

    pub fn bind(tree: &WidgetTree, hud_root: WidgetId) -> Option<Self> {
        let root = tree.child_by_key(hud_root, Self::KEY)?;
        let rows = std::array::from_fn(|i| {
            tree.child_by_key(root, &format!("row-{i}"))
                .expect("shop row label")
        });
        let slots = std::array::from_fn(|i| {
            let id = tree
                .child_by_key(root, &format!("shop-slot-{i}"))
                .expect("shop slot");
            InvSlotChrome::bind(tree, id).expect("bind shop slot")
        });
        Some(Self {
            root,
            title: tree.child_by_key(root, "title")?,
            coins: tree.child_by_key(root, "coins")?,
            rows,
            slots,
        })
    }

    pub fn sync(&self, tree: &mut WidgetTree, snap: &ShopPanelSnap<'_>) {
        if !snap.open {
            set_visible(tree, self.root, false);
            return;
        }
        let k = snap.dpi_scale.max(0.01);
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

        // 原版 `Lang.inter[28]` 商店标题在 `(504, invBottom)`，钱币在标题下方。
        self.place_text(tree, self.title, SHOP_TEXT_X * k, SHOP_TEXT_Y * k, ITEMSTACK_FONT * k, Some(crate::text::text(snap.lang, "shop_title")));
        self.place_text(
            tree,
            self.coins,
            SHOP_TEXT_X * k,
            (SHOP_TEXT_Y + 24.0) * k,
            ITEMSTACK_FONT * 0.85 * k,
            Some(snap.subtitle),
        );

        // 货架槽：原版 context 15（`Inventory_Back6`）的 10×4 容器格。
        let slots_n = snap.rows.len().min(SHOP_SLOT_CAP);
        for i in 0..SHOP_SLOT_CAP {
            let visible = i < slots_n;
            if visible {
                let (ux, uy) = container_slot_pos_ui(i);
                self.slots[i].sync(
                    tree,
                    ux,
                    uy,
                    CONTAINER_SCALE,
                    k,
                    true,
                    None,
                    SlotLook::Shop,
                    None,
                );
            } else {
                self.slots[i].sync(
                    tree, 0.0, 0.0, CONTAINER_SCALE, k, false, None, SlotLook::Shop, None,
                );
            }
        }

        // 价格与可买状态：原版无行底，纯文字排在钱币下方（右键/左键点槽购买）。
        for i in 0..SHOP_ROW_CAP {
            let y = (SHOP_TEXT_Y + 48.0 + i as f32 * 22.0) * k;
            if let Some((can, label, price)) = snap.rows.get(i) {
                let text = format!("{label}  {price}");
                let fg = if *can { HUD_TEXT_MAIN } else { HUD_TEXT_DIM };
                set_visible(tree, self.rows[i], true);
                set_absolute_offset(tree, self.rows[i], SHOP_TEXT_X * k, y);
                set_font_size(tree, self.rows[i], Some(ITEMSTACK_FONT * 0.8 * k));
                set_foreground(tree, self.rows[i], Some(fg));
                set_text(tree, self.rows[i], text);
            } else {
                set_visible(tree, self.rows[i], false);
            }
        }
    }

    fn place_text(
        &self,
        tree: &mut WidgetTree,
        id: WidgetId,
        x: f32,
        y: f32,
        font_px: f32,
        text: Option<&str>,
    ) {
        set_visible(tree, id, true);
        set_absolute_offset(tree, id, x, y);
        set_font_size(tree, id, Some(font_px));
        if let Some(t) = text {
            set_text(tree, id, t);
        }
    }
}

fn lab(key: impl Into<String>, text: &str, fg: Color, size: f32) -> WidgetBuilder {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// 原版商店：货架 10×4 从 `(73, invBottom=258)` 起（scale 0.755），
    /// 标题 `Lang.inter[28]` 与 `DrawSavings` 在 `(504, invBottom)`。
    #[test]
    fn shop_anchor_and_shelf_match_vanilla_inventory_branch() {
        assert_eq!((SHOP_TEXT_X, SHOP_TEXT_Y), (504.0, 258.0));
        assert_eq!(container_slot_pos_ui(0), (73.0, 258.0));
        assert_eq!(container_slot_pos_ui(9), (453.0, 258.0));
        assert!((CONTAINER_SCALE - 0.755).abs() < 1e-6);
        assert_eq!(SlotLook::Shop.face_tex(), crate::hud_chrome::FancyTex::InvBack6);
    }
}
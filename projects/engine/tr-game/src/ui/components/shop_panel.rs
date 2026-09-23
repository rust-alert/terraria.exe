//! 商人商店面板 chrome。
//!
//! 商品图标由 `paint_hud` 经 `HudCanvas` 叠到 `UiRenderBatch`。

use spark_types::{Color, Rect};
use spark_widget::{
    Layout, LayoutSpec, Size, Style, WidgetBuilder, WidgetId, WidgetTree, label_widget, panel,
};

use crate::palette::{HUD_PANEL, HUD_PANEL_EDGE, HUD_TEXT_MAIN};
use crate::render::hud::{shop_panel_rect, shop_row_rect};
use crate::shop::MERCHANT_OFFERS;

/// 货架行数上限（与 `MERCHANT_OFFERS` 对齐）。
pub const SHOP_ROW_CAP: usize = 8;

/// 一帧商店面板数据。
pub struct ShopPanelSnap<'a> {
    pub open: bool,
    pub screen_w: f32,
    pub subtitle: &'a str,
    /// `(可买, 品名, 价格文案)`。
    pub rows: &'a [(bool, String, String)],
}

struct ShopRow {
    bg: WidgetId,
    label: WidgetId,
    price: WidgetId,
}

/// 商店面板组件。
pub struct ShopPanel {
    root: WidgetId,
    edge: WidgetId,
    title: WidgetId,
    subtitle: WidgetId,
    rows: [ShopRow; SHOP_ROW_CAP],
}

impl ShopPanel {
    pub const KEY: &'static str = "shop-panel";

    pub fn build() -> WidgetBuilder {
        debug_assert!(MERCHANT_OFFERS.len() <= SHOP_ROW_CAP);
        let mut root = panel()
            .key(Self::KEY)
            .style(Style {
                background: Some(HUD_PANEL),
                ..Style::default()
            })
            .layout(LayoutSpec {
                kind: Layout::Absolute,
                width: Size::Px(440.0),
                height: Size::Px(320.0),
                ..LayoutSpec::default()
            })
            .child(
                panel()
                    .key("edge")
                    .style(Style {
                        background: Some(HUD_PANEL_EDGE),
                        ..Style::default()
                    })
                    .layout(LayoutSpec {
                        kind: Layout::Absolute,
                        width: Size::Fill,
                        height: Size::Px(2.0),
                        ..LayoutSpec::default()
                    }),
            )
            .child(lab("title", "商人商店", HUD_TEXT_MAIN, 18.0))
            .child(lab("subtitle", "", Color::rgb(0.95, 0.78, 0.35), 12.0));

        for i in 0..SHOP_ROW_CAP {
            root = root
                .child(
                    panel()
                        .key(format!("row-bg-{i}"))
                        .style(Style {
                            background: Some(Color::rgb(0.14, 0.26, 0.20)),
                            ..Style::default()
                        })
                        .layout(LayoutSpec {
                            kind: Layout::Absolute,
                            width: Size::Px(408.0),
                            height: Size::Px(34.0),
                            ..LayoutSpec::default()
                        }),
                )
                .child(lab(format!("row-lb-{i}"), "", HUD_TEXT_MAIN, 13.0))
                .child(lab(format!("row-pr-{i}"), "", Color::rgb(0.95, 0.78, 0.35), 13.0));
        }
        root
    }

    pub fn bind(tree: &WidgetTree, hud_root: WidgetId) -> Option<Self> {
        let root = tree.child_by_key(hud_root, Self::KEY)?;
        let rows = std::array::from_fn(|i| ShopRow {
            bg: tree
                .child_by_key(root, &format!("row-bg-{i}"))
                .expect("shop row bg"),
            label: tree
                .child_by_key(root, &format!("row-lb-{i}"))
                .expect("shop row label"),
            price: tree
                .child_by_key(root, &format!("row-pr-{i}"))
                .expect("shop row price"),
        });
        Some(Self {
            root,
            edge: tree.child_by_key(root, "edge")?,
            title: tree.child_by_key(root, "title")?,
            subtitle: tree.child_by_key(root, "subtitle")?,
            rows,
        })
    }

    pub fn sync(&self, tree: &mut WidgetTree, snap: &ShopPanelSnap<'_>) {
        if !snap.open {
            hide(tree, self.root);
            return;
        }
        let box_r = shop_panel_rect(snap.screen_w);
        place_panel(tree, self.root, box_r, true);
        if let Some(n) = tree.node_mut(self.edge) {
            n.state.visible = true;
            n.layout.offset_x = 0.0;
            n.layout.offset_y = 0.0;
            n.layout.width = Size::Px(box_r.w);
            n.layout.height = Size::Px(2.0);
        }
        place_label(tree, self.title, 20.0, 14.0, true, Some("商人商店"));
        place_label(tree, self.subtitle, 120.0, 18.0, true, Some(snap.subtitle));

        for i in 0..SHOP_ROW_CAP {
            let row = &self.rows[i];
            if let Some((can, label, price)) = snap.rows.get(i) {
                let r = shop_row_rect(snap.screen_w, i);
                let lx = r.x - box_r.x;
                let ly = r.y - box_r.y;
                let bg = if *can {
                    Color::rgb(0.14, 0.26, 0.20)
                } else {
                    Color::rgb(0.20, 0.14, 0.14)
                };
                let price_fg = if *can {
                    Color::rgb(0.95, 0.78, 0.35)
                } else {
                    Color::rgb(0.75, 0.4, 0.4)
                };
                if let Some(n) = tree.node_mut(row.bg) {
                    n.state.visible = true;
                    n.style.background = Some(bg);
                    n.layout.offset_x = lx;
                    n.layout.offset_y = ly;
                    n.layout.width = Size::Px(r.w);
                    n.layout.height = Size::Px(r.h);
                }
                place_label(tree, row.label, lx + 42.0, ly + 8.0, true, Some(label.as_str()));
                if let Some(n) = tree.node_mut(row.price) {
                    n.state.visible = true;
                    n.style.foreground = Some(price_fg);
                    n.layout.offset_x = lx + r.w - 88.0;
                    n.layout.offset_y = ly + 8.0;
                    n.content.text = Some(price.clone());
                }
            } else {
                hide(tree, row.bg);
                hide(tree, row.label);
                hide(tree, row.price);
            }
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
        .layout(LayoutSpec {
            kind: Layout::Absolute,
            ..LayoutSpec::default()
        })
}

fn place_panel(tree: &mut WidgetTree, id: WidgetId, r: Rect, visible: bool) {
    if let Some(n) = tree.node_mut(id) {
        n.state.visible = visible;
        if visible {
            n.layout.kind = Layout::Absolute;
            n.layout.offset_x = r.x;
            n.layout.offset_y = r.y;
            n.layout.width = Size::Px(r.w);
            n.layout.height = Size::Px(r.h);
        }
    }
}

fn place_label(
    tree: &mut WidgetTree,
    id: WidgetId,
    x: f32,
    y: f32,
    visible: bool,
    text: Option<&str>,
) {
    if let Some(n) = tree.node_mut(id) {
        n.state.visible = visible;
        if visible {
            n.layout.kind = Layout::Absolute;
            n.layout.offset_x = x;
            n.layout.offset_y = y;
            if let Some(t) = text {
                n.content.text = Some(t.to_string());
            }
        }
    }
}

fn hide(tree: &mut WidgetTree, id: WidgetId) {
    if let Some(n) = tree.node_mut(id) {
        n.state.visible = false;
    }
}

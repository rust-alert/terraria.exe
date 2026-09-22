//! 右上生命区：心 / 魔力星 / 铜币图标与数字。

use spark_types::{Color, Rect, Vec2};
use spark_widget::{
    Layout, LayoutSpec, Size, Style, UiImage, WidgetBuilder, WidgetId, WidgetTree, image_widget,
    label_widget, panel,
};
use tr_types::ItemId;

use crate::icons::IconAtlas;
use crate::palette::HUD_TEXT_MAIN;
use crate::ui::hud_textures::{asset_heart, asset_item, asset_mana};
use crate::ui::item_icon::ItemIconSnap;

const HEART_CAP: usize = 20;
const STAR_CAP: usize = 20;
const FULL_UV: Rect = Rect::new(0.0, 0.0, 1.0, 1.0);

/// 铜币 + 心星句柄。
pub struct VitalsChrome {
    root: WidgetId,
    coin_icon: WidgetId,
    coin: WidgetId,
    hearts_empty: [WidgetId; HEART_CAP],
    hearts_fill: [WidgetId; HEART_CAP],
    stars_empty: [WidgetId; STAR_CAP],
    stars_fill: [WidgetId; STAR_CAP],
}

/// 一帧 vitals 快照。
pub struct VitalsSnap {
    pub screen_w: f32,
    pub heart_n: i32,
    pub heart_filled: f32,
    pub star_n: i32,
    pub star_filled: f32,
    pub coins: u32,
    pub coin_icon: Option<ItemIconSnap>,
}

impl VitalsChrome {
    pub const KEY: &'static str = "vitals";

    pub fn build() -> WidgetBuilder {
        let mut root = panel()
            .key(Self::KEY)
            .layout(LayoutSpec {
                kind: Layout::Absolute,
                width: Size::Fill,
                height: Size::Fill,
                ..LayoutSpec::default()
            })
            .child(
                image_widget()
                    .key("coin-icon")
                    .image(UiImage::new(asset_item(ItemId::COPPER_COIN)))
                    .layout(LayoutSpec {
                        kind: Layout::Absolute,
                        width: Size::Px(18.0),
                        height: Size::Px(18.0),
                        ..LayoutSpec::default()
                    }),
            )
            .child(
                label_widget()
                    .key("coin")
                    .text("0")
                    .style(Style {
                        foreground: Some(Color::rgb(0.95, 0.78, 0.35)),
                        font_size: Some(13.0),
                        ..Style::default()
                    })
                    .layout(LayoutSpec {
                        kind: Layout::Absolute,
                        ..LayoutSpec::default()
                    }),
            );

        for i in 0..HEART_CAP {
            root = root
                .child(heart_leaf(&format!("he-{i}"), true))
                .child(heart_leaf(&format!("hf-{i}"), false));
        }
        for i in 0..STAR_CAP {
            root = root
                .child(star_leaf(&format!("se-{i}"), true))
                .child(star_leaf(&format!("sf-{i}"), false));
        }
        root
    }

    pub fn bind(tree: &WidgetTree, hud_root: WidgetId) -> Option<Self> {
        let root = tree.child_by_key(hud_root, Self::KEY)?;
        Some(Self {
            root,
            coin_icon: tree.child_by_key(root, "coin-icon")?,
            coin: tree.child_by_key(root, "coin")?,
            hearts_empty: std::array::from_fn(|i| {
                tree.child_by_key(root, &format!("he-{i}"))
                    .expect("heart empty")
            }),
            hearts_fill: std::array::from_fn(|i| {
                tree.child_by_key(root, &format!("hf-{i}"))
                    .expect("heart fill")
            }),
            stars_empty: std::array::from_fn(|i| {
                tree.child_by_key(root, &format!("se-{i}"))
                    .expect("star empty")
            }),
            stars_fill: std::array::from_fn(|i| {
                tree.child_by_key(root, &format!("sf-{i}"))
                    .expect("star fill")
            }),
        })
    }

    pub fn sync(&self, tree: &mut WidgetTree, snap: &VitalsSnap) {
        if let Some(n) = tree.node_mut(self.root) {
            n.state.visible = true;
        }

        let right = snap.screen_w - 16.0;
        let top = 16.0;
        let cols = 10i32;
        let heart_sz = 22.0;
        let mut heart_rows = 1i32;

        for i in 0..HEART_CAP {
            let idx = i as i32;
            if idx >= snap.heart_n {
                hide(tree, self.hearts_empty[i]);
                hide(tree, self.hearts_fill[i]);
                continue;
            }
            let col = idx % cols;
            let row = idx / cols;
            heart_rows = heart_rows.max(row + 1);
            let x = right - (cols - col) as f32 * 26.0;
            let y = top + row as f32 * 24.0;
            let amt = (snap.heart_filled - idx as f32).clamp(0.0, 1.0);
            place_heart(tree, self.hearts_empty[i], x, y, heart_sz, 1.0, true);
            place_heart(tree, self.hearts_fill[i], x, y, heart_sz, amt, false);
        }

        let mana_top = top + heart_rows as f32 * 24.0 + 6.0;
        let mana_sz = 20.0;
        for i in 0..STAR_CAP {
            let idx = i as i32;
            if idx >= snap.star_n {
                hide(tree, self.stars_empty[i]);
                hide(tree, self.stars_fill[i]);
                continue;
            }
            let x = right - (idx + 1) as f32 * 22.0;
            let y = mana_top;
            let amt = (snap.star_filled - idx as f32).clamp(0.0, 1.0);
            place_star(tree, self.stars_empty[i], x, y, mana_sz, 0.0, true);
            place_star(tree, self.stars_fill[i], x, y, mana_sz, amt, false);
        }

        let coin_y = mana_top + 26.0;
        if let Some(n) = tree.node_mut(self.coin_icon) {
            if let Some(icon) = &snap.coin_icon {
                n.state.visible = true;
                n.layout.kind = Layout::Absolute;
                n.layout.offset_x = right - 120.0;
                n.layout.offset_y = coin_y;
                n.layout.width = Size::Px(18.0);
                n.layout.height = Size::Px(18.0);
                n.content.image = Some(
                    UiImage::new(asset_item(icon.id))
                        .with_uv(icon.uv)
                        .with_preferred_size(Vec2::new(18.0, 18.0)),
                );
            } else {
                n.state.visible = false;
            }
        }
        if let Some(n) = tree.node_mut(self.coin) {
            n.state.visible = true;
            n.layout.kind = Layout::Absolute;
            n.layout.offset_x = right - 98.0;
            n.layout.offset_y = coin_y + 2.0;
            n.content.text = Some(format!("{}", snap.coins));
            n.style.foreground = Some(Color::rgb(0.95, 0.78, 0.35));
            let _ = HUD_TEXT_MAIN;
        }
    }

    pub fn hide(&self, tree: &mut WidgetTree) {
        hide(tree, self.root);
    }
}

/// 与布局一致的心行数。
pub fn heart_rows_for(max_hp: f32) -> i32 {
    let heart_n = ((max_hp / 20.0).ceil() as i32).clamp(1, 20);
    let cols = 10i32;
    (heart_n + cols - 1) / cols
}

pub fn vitals_from_player(
    atlas: &IconAtlas,
    screen_w: f32,
    hp: f32,
    max_hp: f32,
    mp: f32,
    max_mp: f32,
    coins: u32,
) -> VitalsSnap {
    let heart_n = ((max_hp / 20.0).ceil() as i32).clamp(1, 20);
    let filled = (hp / 20.0).clamp(0.0, heart_n as f32);
    let star_n = ((max_mp / 20.0).ceil() as i32).clamp(0, 20);
    let star_f = (mp / 20.0).clamp(0.0, star_n as f32);
    let coin_icon = atlas
        .view(ItemId::COPPER_COIN)
        .map(|v| ItemIconSnap {
            id: ItemId::COPPER_COIN,
            uv: v.uv,
            count: coins,
            dur_ratio: None,
        })
        .or(Some(ItemIconSnap {
            id: ItemId::COPPER_COIN,
            uv: FULL_UV,
            count: coins,
            dur_ratio: None,
        }));
    VitalsSnap {
        screen_w,
        heart_n,
        heart_filled: filled,
        star_n,
        star_filled: star_f,
        coins,
        coin_icon,
    }
}

fn heart_leaf(key: &str, _empty: bool) -> WidgetBuilder {
    image_widget()
        .key(key)
        .image(UiImage::new(asset_heart()))
        .layout(LayoutSpec {
            kind: Layout::Absolute,
            width: Size::Px(22.0),
            height: Size::Px(22.0),
            ..LayoutSpec::default()
        })
}

fn star_leaf(key: &str, _empty: bool) -> WidgetBuilder {
    image_widget()
        .key(key)
        .image(UiImage::new(asset_mana()))
        .layout(LayoutSpec {
            kind: Layout::Absolute,
            width: Size::Px(20.0),
            height: Size::Px(20.0),
            ..LayoutSpec::default()
        })
}

fn place_heart(
    tree: &mut WidgetTree,
    id: WidgetId,
    x: f32,
    y: f32,
    size: f32,
    fill: f32,
    empty: bool,
) {
    let Some(n) = tree.node_mut(id) else {
        return;
    };
    if empty {
        n.state.visible = true;
        n.layout.kind = Layout::Absolute;
        n.layout.offset_x = x;
        n.layout.offset_y = y;
        n.layout.width = Size::Px(size);
        n.layout.height = Size::Px(size);
        n.content.image = Some(
            UiImage::new(asset_heart())
                .with_uv(FULL_UV)
                .with_tint(Color::rgba(0.35, 0.12, 0.14, 0.85))
                .with_preferred_size(Vec2::new(size, size)),
        );
        return;
    }
    let f = fill.clamp(0.0, 1.0);
    if f <= 0.02 {
        n.state.visible = false;
        return;
    }
    n.state.visible = true;
    n.layout.kind = Layout::Absolute;
    n.layout.offset_x = x;
    n.layout.offset_y = y;
    n.layout.width = Size::Px(size * f);
    n.layout.height = Size::Px(size);
    n.content.image = Some(
        UiImage::new(asset_heart())
            .with_uv(Rect::new(0.0, 0.0, f, 1.0))
            .with_tint(Color::rgba(1.0, 1.0, 1.0, 1.0))
            .with_preferred_size(Vec2::new(size * f, size)),
    );
}

fn place_star(
    tree: &mut WidgetTree,
    id: WidgetId,
    x: f32,
    y: f32,
    size: f32,
    fill: f32,
    empty: bool,
) {
    let Some(n) = tree.node_mut(id) else {
        return;
    };
    if empty {
        n.state.visible = true;
        n.layout.kind = Layout::Absolute;
        n.layout.offset_x = x;
        n.layout.offset_y = y;
        n.layout.width = Size::Px(size);
        n.layout.height = Size::Px(size);
        n.content.image = Some(
            UiImage::new(asset_mana())
                .with_uv(FULL_UV)
                .with_tint(Color::rgba(0.2, 0.25, 0.45, 0.8))
                .with_preferred_size(Vec2::new(size, size)),
        );
        return;
    }
    let f = fill.clamp(0.0, 1.0);
    if f <= 0.02 {
        n.state.visible = false;
        return;
    }
    let a = 0.35 + 0.65 * f;
    n.state.visible = true;
    n.layout.kind = Layout::Absolute;
    n.layout.offset_x = x;
    n.layout.offset_y = y;
    n.layout.width = Size::Px(size);
    n.layout.height = Size::Px(size);
    n.content.image = Some(
        UiImage::new(asset_mana())
            .with_uv(FULL_UV)
            .with_tint(Color::rgba(1.0, 1.0, 1.0, a))
            .with_preferred_size(Vec2::new(size, size)),
    );
}

fn hide(tree: &mut WidgetTree, id: WidgetId) {
    if let Some(n) = tree.node_mut(id) {
        n.state.visible = false;
    }
}

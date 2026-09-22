//! 背包面板：底板、标题、制作行、格子、装备与住房按钮（含物品图标）。

use spark_types::{Color, Rect};
use spark_widget::{
    LayoutSpec, Style, WidgetBuilder, WidgetId, WidgetTree, label_widget, panel, set_absolute_bounds,
    set_absolute_offset, set_absolute_rect, set_background, set_text, set_visible,
};

use crate::palette::{
    HUD_ACCENT, HUD_HOTBAR_IDLE, HUD_PANEL, HUD_PANEL_EDGE, HUD_TEXT_DIM, HUD_TEXT_MAIN,
};
use crate::render::hud::{
    bag_slot_rect, chest_slot_rect, craft_row_rect, equip_acc_rect, equip_armor_rect,
    house_query_rect, inv_panel_rect,
};
use crate::ui::item_icon::ItemIconSnap;

use super::inv_slot::InvSlotChrome;

pub const BAG_SLOT_CAP: usize = 50;
pub const CHEST_SLOT_CAP: usize = 40;
pub const CRAFT_ROW_CAP: usize = 14;

/// 一帧背包面板数据。
pub struct BagPanelSnap<'a> {
    pub open: bool,
    pub screen_w: f32,
    pub screen_h: f32,
    pub bag_n: usize,
    pub chest_open: bool,
    /// 箱子已有条目数（再加 1 空格用于放入）。
    pub chest_filled: usize,
    pub subtitle: &'a str,
    /// `(可制作, 行文案)`，长度 ≤ `CRAFT_ROW_CAP`。
    pub craft_rows: &'a [(bool, String)],
    pub bag_items: &'a [Option<ItemIconSnap>],
    pub chest_items: &'a [Option<ItemIconSnap>],
    pub armor: Option<ItemIconSnap>,
    pub accessory: Option<ItemIconSnap>,
}

struct CraftRow {
    bg: WidgetId,
    label: WidgetId,
}

/// 背包面板组件。
pub struct BagPanel {
    root: WidgetId,
    edge: WidgetId,
    title: WidgetId,
    subtitle: WidgetId,
    craft_header: WidgetId,
    bag_header: WidgetId,
    chest_header: WidgetId,
    armor_header: WidgetId,
    acc_header: WidgetId,
    house_btn: WidgetId,
    house_label: WidgetId,
    craft_rows: [CraftRow; CRAFT_ROW_CAP],
    bag_slots: [InvSlotChrome; BAG_SLOT_CAP],
    chest_slots: [InvSlotChrome; CHEST_SLOT_CAP],
    armor_slot: InvSlotChrome,
    acc_slot: InvSlotChrome,
}

impl BagPanel {
    pub const KEY: &'static str = "bag-panel";

    pub fn build() -> WidgetBuilder {
        let mut root = panel()
            .key(Self::KEY)
            .style(Style {
                background: Some(HUD_PANEL),
                ..Style::default()
            })
            .layout(LayoutSpec::absolute_bounds(0.0, 0.0, 640.0, 360.0))
            .child(
                panel()
                    .key("edge")
                    .style(Style {
                        background: Some(HUD_PANEL_EDGE),
                        ..Style::default()
                    })
                    .layout(LayoutSpec::absolute_bounds(0.0, 0.0, 640.0, 2.0)),
            )
            .child(section_label("title", "物品栏", HUD_TEXT_MAIN, 18.0))
            .child(section_label("subtitle", "", HUD_TEXT_DIM, 12.0))
            .child(section_label("craft-header", "制作", HUD_ACCENT, 12.0))
            .child(section_label("bag-header", "背包", HUD_TEXT_DIM, 12.0))
            .child(section_label("chest-header", "木箱", Color::rgb(0.95, 0.85, 0.55), 12.0))
            .child(section_label("armor-header", "护甲", HUD_TEXT_DIM, 11.0))
            .child(section_label("acc-header", "饰品", HUD_TEXT_DIM, 11.0))
            .child(
                panel()
                    .key("house-btn")
                    .style(Style {
                        background: Some(Color::rgb(0.16, 0.28, 0.22)),
                        ..Style::default()
                    })
                    .layout(LayoutSpec::absolute_bounds(0.0, 0.0, 48.0, 28.0)),
            )
            .child(section_label("house-label", "住房", HUD_TEXT_MAIN, 11.0));

        for i in 0..CRAFT_ROW_CAP {
            root = root
                .child(
                    panel()
                        .key(format!("craft-bg-{i}"))
                        .style(Style {
                            background: Some(HUD_HOTBAR_IDLE),
                            ..Style::default()
                        })
                        .layout(LayoutSpec::absolute_bounds(0.0, 0.0, 200.0, 28.0)),
                )
                .child(section_label(format!("craft-lb-{i}"), "", HUD_TEXT_MAIN, 11.0));
        }

        for i in 0..BAG_SLOT_CAP {
            root = root.child(InvSlotChrome::build(format!("bag-slot-{i}")));
        }
        for i in 0..CHEST_SLOT_CAP {
            root = root.child(InvSlotChrome::build(format!("chest-slot-{i}")));
        }
        root = root
            .child(InvSlotChrome::build("armor-slot"))
            .child(InvSlotChrome::build("acc-slot"));

        root
    }

    pub fn bind(tree: &WidgetTree, hud_root: WidgetId) -> Option<Self> {
        let root = tree.child_by_key(hud_root, Self::KEY)?;
        let craft_rows = std::array::from_fn(|i| CraftRow {
            bg: tree
                .child_by_key(root, &format!("craft-bg-{i}"))
                .expect("craft bg"),
            label: tree
                .child_by_key(root, &format!("craft-lb-{i}"))
                .expect("craft label"),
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
        let armor_id = tree.child_by_key(root, "armor-slot")?;
        let acc_id = tree.child_by_key(root, "acc-slot")?;
        Some(Self {
            root,
            edge: tree.child_by_key(root, "edge")?,
            title: tree.child_by_key(root, "title")?,
            subtitle: tree.child_by_key(root, "subtitle")?,
            craft_header: tree.child_by_key(root, "craft-header")?,
            bag_header: tree.child_by_key(root, "bag-header")?,
            chest_header: tree.child_by_key(root, "chest-header")?,
            armor_header: tree.child_by_key(root, "armor-header")?,
            acc_header: tree.child_by_key(root, "acc-header")?,
            house_btn: tree.child_by_key(root, "house-btn")?,
            house_label: tree.child_by_key(root, "house-label")?,
            craft_rows,
            bag_slots,
            chest_slots,
            armor_slot: InvSlotChrome::bind(tree, armor_id)?,
            acc_slot: InvSlotChrome::bind(tree, acc_id)?,
        })
    }

    pub fn sync(&self, tree: &mut WidgetTree, snap: &BagPanelSnap<'_>) {
        if !snap.open {
            set_visible(tree, self.root, false);
            return;
        }

        let bag_n = snap.bag_n.min(BAG_SLOT_CAP);
        let box_r = inv_panel_rect(snap.screen_w, snap.screen_h, bag_n, snap.chest_open);
        place_panel(tree, self.root, box_r, true);
        set_visible(tree, self.edge, true);
        set_absolute_bounds(tree, self.edge, 0.0, 0.0, box_r.w, 2.0);

        place_label(tree, self.title, 12.0, 12.0, true, Some("物品栏"));
        place_label(tree, self.subtitle, 90.0, 16.0, true, Some(snap.subtitle));
        place_label(tree, self.craft_header, 12.0, 38.0, true, Some("制作"));

        for i in 0..CRAFT_ROW_CAP {
            let row = &self.craft_rows[i];
            if let Some((can, text)) = snap.craft_rows.get(i) {
                let r = craft_row_rect(
                    snap.screen_w,
                    snap.screen_h,
                    bag_n,
                    snap.chest_open,
                    i,
                );
                let local = Rel::from_panel(box_r, r);
                let bg = if *can {
                    Color::rgb(0.14, 0.28, 0.22)
                } else {
                    Color::rgb(0.18, 0.14, 0.14)
                };
                set_visible(tree, row.bg, true);
                set_background(tree, row.bg, Some(bg));
                set_absolute_bounds(tree, row.bg, local.x, local.y, local.w, local.h);
                place_label(
                    tree,
                    row.label,
                    local.x + 6.0,
                    local.y + 6.0,
                    true,
                    Some(text.as_str()),
                );
            } else {
                set_visible(tree, row.bg, false);
                set_visible(tree, row.label, false);
            }
        }

        if snap.chest_open {
            place_label(tree, self.chest_header, CRAFT_COL_W_LOCAL + 20.0, 32.0, true, Some("木箱"));
            let slots = (snap.chest_filled + 1).min(CHEST_SLOT_CAP);
            for i in 0..CHEST_SLOT_CAP {
                let visible = i < slots;
                if visible {
                    let slot = chest_slot_rect(snap.screen_w, snap.screen_h, bag_n, i);
                    let local = Rel::from_panel(box_r, slot);
                    let item = snap.chest_items.get(i).and_then(|s| s.as_ref());
                    self.chest_slots[i].sync(
                        tree,
                        local.x + 2.0,
                        local.y + 2.0,
                        slot.w,
                        true,
                        item,
                    );
                } else {
                    self.chest_slots[i].sync(tree, 0.0, 0.0, 40.0, false, None);
                }
            }
        } else {
            set_visible(tree, self.chest_header, false);
            for s in &self.chest_slots {
                s.sync(tree, 0.0, 0.0, 40.0, false, None);
            }
        }

        let (gx, gy) = bag_grid_origin_local(box_r, snap.chest_open);
        place_label(tree, self.bag_header, gx, gy - 16.0, true, Some("背包"));
        for i in 0..BAG_SLOT_CAP {
            let visible = i < bag_n;
            if visible {
                let slot = bag_slot_rect(snap.screen_w, snap.screen_h, bag_n, snap.chest_open, i);
                let local = Rel::from_panel(box_r, slot);
                let item = snap.bag_items.get(i).and_then(|s| s.as_ref());
                self.bag_slots[i].sync(
                    tree,
                    local.x + 2.0,
                    local.y + 2.0,
                    slot.w,
                    true,
                    item,
                );
            } else {
                self.bag_slots[i].sync(tree, 0.0, 0.0, 44.0, false, None);
            }
        }

        let armor = equip_armor_rect(snap.screen_w, snap.screen_h, bag_n, snap.chest_open);
        let acc = equip_acc_rect(snap.screen_w, snap.screen_h, bag_n, snap.chest_open);
        let hq = house_query_rect(snap.screen_w, snap.screen_h, bag_n, snap.chest_open);
        let armor_l = Rel::from_panel(box_r, armor);
        let acc_l = Rel::from_panel(box_r, acc);
        let hq_l = Rel::from_panel(box_r, hq);

        place_label(
            tree,
            self.armor_header,
            armor_l.x,
            armor_l.y - 16.0,
            true,
            Some("护甲"),
        );
        place_label(
            tree,
            self.acc_header,
            acc_l.x,
            acc_l.y - 16.0,
            true,
            Some("饰品"),
        );
        self.armor_slot.sync(
            tree,
            armor_l.x + 2.0,
            armor_l.y + 2.0,
            armor.w,
            true,
            snap.armor.as_ref(),
        );
        self.acc_slot.sync(
            tree,
            acc_l.x + 2.0,
            acc_l.y + 2.0,
            acc.w,
            true,
            snap.accessory.as_ref(),
        );

        set_visible(tree, self.house_btn, true);
        set_absolute_bounds(tree, self.house_btn, hq_l.x, hq_l.y, hq_l.w, hq_l.h);
        place_label(
            tree,
            self.house_label,
            hq_l.x + 4.0,
            hq_l.y + 6.0,
            true,
            Some("住房"),
        );
    }
}

/// 制作列宽（与 `render::hud` 一致），用于相对坐标。
const CRAFT_COL_W_LOCAL: f32 = 220.0;

struct Rel {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl Rel {
    fn from_panel(panel: Rect, r: Rect) -> Self {
        Self {
            x: r.x - panel.x,
            y: r.y - panel.y,
            w: r.w,
            h: r.h,
        }
    }
}

fn bag_grid_origin_local(panel: Rect, chest_open: bool) -> (f32, f32) {
    let chest_h = if chest_open {
        24.0 + 4.0 * (40.0 + 4.0) + 12.0
    } else {
        0.0
    };
    (CRAFT_COL_W_LOCAL + 20.0, 48.0 + chest_h)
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

fn place_panel(tree: &mut WidgetTree, id: WidgetId, r: Rect, visible: bool) {
    set_visible(tree, id, visible);
    if visible {
        set_absolute_rect(tree, id, r);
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
    set_visible(tree, id, visible);
    if visible {
        set_absolute_offset(tree, id, x, y);
        if let Some(t) = text {
            set_text(tree, id, t);
        }
    }
}

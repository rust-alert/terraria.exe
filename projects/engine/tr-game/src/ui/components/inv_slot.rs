//! 通用物品格：环 + 面 + 图标 + 数量 + 耐久。

use spark_widget::{
    LayoutSpec, Style, WidgetBuilder, WidgetId, WidgetTree, panel, set_absolute_bounds, set_size_px,
    set_visible,
};

use crate::palette::{HUD_HOTBAR_IDLE, HUD_HOTBAR_RING_IDLE};

use super::super::item_icon::{
    ItemIconSnap, build_count_leaf, build_dur_leaf, build_icon_leaf, place_item_count,
    place_item_dur, place_item_icon,
};

/// 无数字键的槽位 chrome。
pub struct InvSlotChrome {
    root: WidgetId,
    ring: WidgetId,
    face: WidgetId,
    icon: WidgetId,
    count: WidgetId,
    dur: WidgetId,
}

impl InvSlotChrome {
    pub fn build(key: impl Into<String>) -> WidgetBuilder {
        let key = key.into();
        panel()
            .key(key)
            .layout(LayoutSpec::absolute_bounds(0.0, 0.0, 48.0, 48.0))
            .child(
                panel()
                    .key("ring")
                    .style(Style {
                        background: Some(HUD_HOTBAR_RING_IDLE),
                        ..Style::default()
                    })
                    .layout(LayoutSpec::absolute_bounds(0.0, 0.0, 48.0, 48.0)),
            )
            .child(
                panel()
                    .key("face")
                    .style(Style {
                        background: Some(HUD_HOTBAR_IDLE),
                        ..Style::default()
                    })
                    .layout(LayoutSpec::absolute_bounds(2.0, 2.0, 44.0, 44.0)),
            )
            .child(build_icon_leaf("icon"))
            .child(build_dur_leaf("dur"))
            .child(build_count_leaf("count"))
    }

    pub fn bind(tree: &WidgetTree, root: WidgetId) -> Option<Self> {
        let ids = tree.children_by_keys(root, &["ring", "face", "icon", "count", "dur"])?;
        Some(Self {
            root,
            ring: ids[0],
            face: ids[1],
            icon: ids[2],
            count: ids[3],
            dur: ids[4],
        })
    }

    pub fn sync(
        &self,
        tree: &mut WidgetTree,
        x: f32,
        y: f32,
        size: f32,
        visible: bool,
        item: Option<&ItemIconSnap>,
    ) {
        set_visible(tree, self.root, visible);
        if !visible {
            return;
        }
        set_absolute_bounds(tree, self.root, x - 2.0, y - 2.0, size + 4.0, size + 4.0);
        set_visible(tree, self.ring, true);
        set_size_px(tree, self.ring, size + 4.0, size + 4.0);
        set_visible(tree, self.face, true);
        set_absolute_bounds(tree, self.face, 2.0, 2.0, size, size);
        let icon_sz = 28.0_f32.min(size - 8.0);
        place_item_icon(tree, self.icon, item, 2.0, 2.0, size, icon_sz);
        place_item_dur(tree, self.dur, item, 2.0, 2.0, size);
        place_item_count(tree, self.count, item, 2.0, 2.0, size);
    }
}

//! 光标跟随物品堆。

use spark_types::{Color, Vec2};
use spark_widget::{
    LayoutSpec, Style, UiImage, WidgetBuilder, WidgetId, WidgetTree, image_widget, label_widget,
    panel, set_absolute_bounds, set_absolute_offset, set_image, set_text, set_visible,
};
use tr_types::ItemId;

use crate::palette::HUD_TEXT_MAIN;
use crate::ui::hud_textures::asset_item;
use crate::ui::item_icon::ItemIconSnap;

/// 鼠标旁的拖拽堆。
pub struct CursorStackUi {
    root: WidgetId,
    icon: WidgetId,
    count: WidgetId,
}

impl CursorStackUi {
    pub const KEY: &'static str = "cursor-stack";

    pub fn build() -> WidgetBuilder {
        panel()
            .key(Self::KEY)
            .layout(LayoutSpec::absolute_bounds(0.0, 0.0, 40.0, 40.0))
            .child(
                crate::ui::transparent_image()
                    .key("icon")
                    .image(UiImage::new(asset_item(ItemId(0))))
                    .layout(LayoutSpec::absolute_bounds(0.0, 0.0, 28.0, 28.0)),
            )
            .child(
                label_widget()
                    .key("count")
                    .text("")
                    .style(Style {
                        foreground: Some(HUD_TEXT_MAIN),
                        font_size: Some(12.0),
                        ..Style::default()
                    })
                    .layout(LayoutSpec::absolute_at(0.0, 0.0)),
            )
    }

    pub fn bind(tree: &WidgetTree, hud_root: WidgetId) -> Option<Self> {
        let root = tree.child_by_key(hud_root, Self::KEY)?;
        let ids = tree.children_by_keys(root, &["icon", "count"])?;
        Some(Self {
            root,
            icon: ids[0],
            count: ids[1],
        })
    }

    pub fn sync(
        &self,
        tree: &mut WidgetTree,
        mouse: (f32, f32),
        item: Option<&ItemIconSnap>,
    ) {
        let Some(s) = item else {
            set_visible(tree, self.root, false);
            return;
        };
        let (mx, my) = mouse;
        set_visible(tree, self.root, true);
        set_absolute_bounds(tree, self.root, mx - 14.0, my - 14.0, 40.0, 40.0);
        set_visible(tree, self.icon, true);
        set_absolute_bounds(tree, self.icon, 0.0, 0.0, 28.0, 28.0);
        set_image(
            tree,
            self.icon,
            Some(
                UiImage::new(asset_item(s.id))
                    .with_uv(s.uv)
                    .with_tint(Color::rgba(1.0, 1.0, 1.0, 0.95))
                    .with_preferred_size(Vec2::new(28.0, 28.0)),
            ),
        );
        if s.count > 1 {
            set_visible(tree, self.count, true);
            set_absolute_offset(tree, self.count, 18.0, 20.0);
            set_text(tree, self.count, format!("{}", s.count));
        } else {
            set_visible(tree, self.count, false);
        }
    }
}

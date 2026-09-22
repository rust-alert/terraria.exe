//! 光标跟随物品堆。

use spark_types::{Color, Vec2};
use spark_widget::{
    Layout, LayoutSpec, Size, Style, UiImage, WidgetBuilder, WidgetId, WidgetTree, image_widget,
    label_widget, panel,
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
            .layout(LayoutSpec {
                kind: Layout::Absolute,
                width: Size::Px(40.0),
                height: Size::Px(40.0),
                ..LayoutSpec::default()
            })
            .child(
                image_widget()
                    .key("icon")
                    .image(UiImage::new(asset_item(ItemId(0))))
                    .layout(LayoutSpec {
                        kind: Layout::Absolute,
                        width: Size::Px(28.0),
                        height: Size::Px(28.0),
                        ..LayoutSpec::default()
                    }),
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
                    .layout(LayoutSpec {
                        kind: Layout::Absolute,
                        ..LayoutSpec::default()
                    }),
            )
    }

    pub fn bind(tree: &WidgetTree, hud_root: WidgetId) -> Option<Self> {
        let root = tree.child_by_key(hud_root, Self::KEY)?;
        Some(Self {
            root,
            icon: tree.child_by_key(root, "icon")?,
            count: tree.child_by_key(root, "count")?,
        })
    }

    pub fn sync(
        &self,
        tree: &mut WidgetTree,
        mouse: (f32, f32),
        item: Option<&ItemIconSnap>,
    ) {
        let Some(s) = item else {
            if let Some(n) = tree.node_mut(self.root) {
                n.state.visible = false;
            }
            return;
        };
        let (mx, my) = mouse;
        if let Some(n) = tree.node_mut(self.root) {
            n.state.visible = true;
            n.layout.kind = Layout::Absolute;
            n.layout.offset_x = mx - 14.0;
            n.layout.offset_y = my - 14.0;
            n.layout.width = Size::Px(40.0);
            n.layout.height = Size::Px(40.0);
        }
        if let Some(n) = tree.node_mut(self.icon) {
            n.state.visible = true;
            n.layout.offset_x = 0.0;
            n.layout.offset_y = 0.0;
            n.layout.width = Size::Px(28.0);
            n.layout.height = Size::Px(28.0);
            n.content.image = Some(
                UiImage::new(asset_item(s.id))
                    .with_uv(s.uv)
                    .with_tint(Color::rgba(1.0, 1.0, 1.0, 0.95))
                    .with_preferred_size(Vec2::new(28.0, 28.0)),
            );
        }
        if let Some(n) = tree.node_mut(self.count) {
            if s.count > 1 {
                n.state.visible = true;
                n.layout.offset_x = 18.0;
                n.layout.offset_y = 20.0;
                n.content.text = Some(format!("{}", s.count));
            } else {
                n.state.visible = false;
            }
        }
    }
}

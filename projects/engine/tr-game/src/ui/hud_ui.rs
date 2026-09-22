//! Playing HUD 的 retained 层：品牌字与 toast。
//!
//! 热栏图标 / 生命心 / 背包面板仍由 `render::hud` DrawList 叠绘。

use spark_types::{Color, Vec2};
use spark_input::Input;
use spark_renderer::DrawList;
use spark_widget::{
    Insets, Layout, LayoutSpec, Size, Style, UiFrame, UiRuntime, WidgetId, hud_root, label_widget,
};

use crate::palette::HUD_TEXT_DIM;
use crate::render::hud::brand_anchor;

/// Playing 轻量 chrome。
pub struct PlayingHudUi {
    runtime: UiRuntime,
    brand: WidgetId,
    toast: WidgetId,
}

// 与 `GameUi` 同口径：帧循环单线程取出。
unsafe impl Send for PlayingHudUi {}
unsafe impl Sync for PlayingHudUi {}

impl Default for PlayingHudUi {
    fn default() -> Self {
        Self::new()
    }
}

impl PlayingHudUi {
    pub fn new() -> Self {
        let mut runtime = UiRuntime::new();
        let brand_style = Style {
            foreground: Some(HUD_TEXT_DIM),
            font_size: Some(14.0),
            ..Style::default()
        };
        let toast_style = Style {
            foreground: Some(Color::rgb(0.95, 0.85, 0.45)),
            font_size: Some(13.0),
            ..Style::default()
        };

        let root = hud_root()
            .key("playing-hud")
            .layout(LayoutSpec {
                kind: Layout::Absolute,
                width: Size::Fill,
                height: Size::Fill,
                ..LayoutSpec::default()
            })
            .child(
                label_widget()
                    .key("brand")
                    .text("Terraria")
                    .style(brand_style)
                    .layout(LayoutSpec {
                        kind: Layout::Absolute,
                        offset_x: 0.0,
                        offset_y: 0.0,
                        ..LayoutSpec::default()
                    }),
            )
            .child(
                label_widget()
                    .key("toast")
                    .text("")
                    .style(toast_style)
                    .layout(LayoutSpec {
                        kind: Layout::Absolute,
                        offset_x: 16.0,
                        offset_y: 0.0,
                        ..LayoutSpec::default()
                    }),
            );

        let hud = runtime.mount_hud(root).expect("mount playing hud");
        let kids = runtime.tree.node(hud).map(|n| n.children.clone()).unwrap();
        let brand = kids[0];
        let toast = kids[1];

        Self {
            runtime,
            brand,
            toast,
        }
    }

    /// 按屏幕与 toast 状态刷新节点。
    pub fn sync(&mut self, screen_w: f32, screen_h: f32, toast: &str, toast_t: f32) {
        let brand = brand_anchor(screen_w, screen_h);
        if let Some(n) = self.runtime.tree.node_mut(self.brand) {
            n.state.visible = true;
            n.layout.kind = Layout::Absolute;
            n.layout.offset_x = brand.x;
            n.layout.offset_y = brand.y;
            n.content.text = Some("Terraria".into());
        }

        let show_toast = toast_t > 0.0 && !toast.is_empty();
        if let Some(n) = self.runtime.tree.node_mut(self.toast) {
            n.state.visible = show_toast;
            n.layout.kind = Layout::Absolute;
            n.layout.offset_x = 16.0;
            n.layout.offset_y = (screen_h - 72.0).max(0.0);
            n.content.text = Some(if show_toast {
                toast.to_string()
            } else {
                String::new()
            });
        }

        self.runtime.invalidate_layout();
    }

    pub fn tick(&mut self, input: &Input, dt: f32, screen_w: f32, screen_h: f32) {
        let frame = UiFrame {
            dt,
            screen_size: Vec2::new(screen_w, screen_h),
            dpi_scale: 1.0,
            ui_scale: 1.0,
            safe_area: Insets::default(),
            input,
        };
        self.runtime.begin_frame(&frame);
        self.runtime.dispatch_input(&frame);
        self.runtime.update(dt);
        self.runtime.layout(&frame);
        self.runtime.end_frame();
    }

    pub fn paint(&mut self, draw: &mut DrawList) {
        self.runtime.paint(draw);
    }
}

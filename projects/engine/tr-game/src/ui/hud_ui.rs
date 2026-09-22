//! Playing HUD 的 retained 层：品牌、toast、热栏槽 chrome、小地图标签。
//!
//! 热栏图标 / 生命心 / 迷你地形带 / 背包面板仍由 `render::hud` DrawList 叠绘。

use spark_types::{Color, Vec2};
use spark_input::Input;
use spark_renderer::DrawList;
use spark_widget::{
    Insets, Layout, LayoutSpec, Size, Style, UiFrame, UiRuntime, WidgetId, hud_root, label_widget,
    panel,
};

use crate::palette::{
    HUD_HOTBAR_IDLE, HUD_HOTBAR_RING, HUD_HOTBAR_RING_IDLE, HUD_HOTBAR_SELECTED, HUD_PANEL,
    HUD_TEXT_DIM,
};
use crate::render::hud::{HOTBAR_SLOTS, brand_anchor, hotbar_geom, minimap_chip_rect};

struct HotbarSlot {
    ring: WidgetId,
    face: WidgetId,
    hilite: WidgetId,
    key: WidgetId,
}

struct MinimapChip {
    panel: WidgetId,
    biome: WidgetId,
    coords: WidgetId,
}

/// Playing 轻量 chrome。
pub struct PlayingHudUi {
    runtime: UiRuntime,
    brand: WidgetId,
    toast: WidgetId,
    minimap: MinimapChip,
    hotbar: [HotbarSlot; HOTBAR_SLOTS],
}

/// `sync` 所需的一帧快照（避免 HUD 模块再借 `TerrariaState`）。
pub struct PlayingHudSnap<'a> {
    pub screen_w: f32,
    pub screen_h: f32,
    pub toast: &'a str,
    pub toast_t: f32,
    pub hotbar_sel: usize,
    pub biome_clock: &'a str,
    pub coords: &'a str,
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
        let chip_label = Style {
            foreground: Some(HUD_TEXT_DIM),
            font_size: Some(12.0),
            ..Style::default()
        };
        let chip_coords = Style {
            foreground: Some(HUD_TEXT_DIM),
            font_size: Some(11.0),
            ..Style::default()
        };

        let chip = minimap_chip_rect();
        let (hx, hy, slot_sz, _gap, _n) = hotbar_geom(1280.0, 720.0);

        let mut root = hud_root()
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
            )
            .child(
                panel()
                    .key("minimap-panel")
                    .style(Style {
                        background: Some(Color::rgba(HUD_PANEL.r, HUD_PANEL.g, HUD_PANEL.b, 0.55)),
                        ..Style::default()
                    })
                    .layout(LayoutSpec {
                        kind: Layout::Absolute,
                        offset_x: chip.x,
                        offset_y: chip.y,
                        width: Size::Px(chip.w),
                        height: Size::Px(chip.h),
                        ..LayoutSpec::default()
                    }),
            )
            .child(
                label_widget()
                    .key("minimap-biome")
                    .text("")
                    .style(chip_label)
                    .layout(LayoutSpec {
                        kind: Layout::Absolute,
                        offset_x: chip.x + 8.0,
                        offset_y: chip.y + 6.0,
                        ..LayoutSpec::default()
                    }),
            )
            .child(
                label_widget()
                    .key("minimap-coords")
                    .text("")
                    .style(chip_coords)
                    .layout(LayoutSpec {
                        kind: Layout::Absolute,
                        offset_x: chip.x + 8.0,
                        offset_y: chip.y + 24.0,
                        ..LayoutSpec::default()
                    }),
            );

        for i in 0..HOTBAR_SLOTS {
            let x = hx + i as f32 * (slot_sz + 4.0);
            let key = if i + 1 >= 10 { 0 } else { i + 1 };
            root = root
                .child(
                    panel()
                        .key(format!("hb-ring-{i}"))
                        .style(Style {
                            background: Some(HUD_HOTBAR_RING_IDLE),
                            ..Style::default()
                        })
                        .layout(LayoutSpec {
                            kind: Layout::Absolute,
                            offset_x: x - 2.0,
                            offset_y: hy - 2.0,
                            width: Size::Px(slot_sz + 4.0),
                            height: Size::Px(slot_sz + 4.0),
                            ..LayoutSpec::default()
                        }),
                )
                .child(
                    panel()
                        .key(format!("hb-face-{i}"))
                        .style(Style {
                            background: Some(HUD_HOTBAR_IDLE),
                            ..Style::default()
                        })
                        .layout(LayoutSpec {
                            kind: Layout::Absolute,
                            offset_x: x,
                            offset_y: hy,
                            width: Size::Px(slot_sz),
                            height: Size::Px(slot_sz),
                            ..LayoutSpec::default()
                        }),
                )
                .child(
                    panel()
                        .key(format!("hb-hi-{i}"))
                        .style(Style {
                            background: Some(Color::rgba(1.0, 0.92, 0.35, 0.95)),
                            ..Style::default()
                        })
                        .layout(LayoutSpec {
                            kind: Layout::Absolute,
                            offset_x: x - 2.0,
                            offset_y: hy - 2.0,
                            width: Size::Px(slot_sz + 4.0),
                            height: Size::Px(2.0),
                            ..LayoutSpec::default()
                        }),
                )
                .child(
                    label_widget()
                        .key(format!("hb-key-{i}"))
                        .text(format!("{key}"))
                        .style(Style {
                            foreground: Some(HUD_TEXT_DIM),
                            font_size: Some(11.0),
                            ..Style::default()
                        })
                        .layout(LayoutSpec {
                            kind: Layout::Absolute,
                            offset_x: x + 4.0,
                            offset_y: hy + 2.0,
                            ..LayoutSpec::default()
                        }),
                );
        }

        let hud = runtime.mount_hud(root).expect("mount playing hud");
        let kids = runtime.tree.node(hud).map(|n| n.children.clone()).unwrap();
        // 0 brand, 1 toast, 2-4 minimap, 5.. hotbar×4
        let brand = kids[0];
        let toast = kids[1];
        let minimap = MinimapChip {
            panel: kids[2],
            biome: kids[3],
            coords: kids[4],
        };
        let hotbar = std::array::from_fn(|i| {
            let base = 5 + i * 4;
            HotbarSlot {
                ring: kids[base],
                face: kids[base + 1],
                hilite: kids[base + 2],
                key: kids[base + 3],
            }
        });

        Self {
            runtime,
            brand,
            toast,
            minimap,
            hotbar,
        }
    }

    /// 按屏幕与玩法状态刷新节点。
    pub fn sync(&mut self, snap: &PlayingHudSnap<'_>) {
        let brand = brand_anchor(snap.screen_w, snap.screen_h);
        if let Some(n) = self.runtime.tree.node_mut(self.brand) {
            n.state.visible = true;
            n.layout.kind = Layout::Absolute;
            n.layout.offset_x = brand.x;
            n.layout.offset_y = brand.y;
            n.content.text = Some("Terraria".into());
        }

        let show_toast = snap.toast_t > 0.0 && !snap.toast.is_empty();
        if let Some(n) = self.runtime.tree.node_mut(self.toast) {
            n.state.visible = show_toast;
            n.layout.kind = Layout::Absolute;
            n.layout.offset_x = 16.0;
            n.layout.offset_y = (snap.screen_h - 72.0).max(0.0);
            n.content.text = Some(if show_toast {
                snap.toast.to_string()
            } else {
                String::new()
            });
        }

        let chip = minimap_chip_rect();
        if let Some(n) = self.runtime.tree.node_mut(self.minimap.panel) {
            n.state.visible = true;
            n.layout.offset_x = chip.x;
            n.layout.offset_y = chip.y;
            n.layout.width = Size::Px(chip.w);
            n.layout.height = Size::Px(chip.h);
        }
        if let Some(n) = self.runtime.tree.node_mut(self.minimap.biome) {
            n.state.visible = true;
            n.layout.offset_x = chip.x + 8.0;
            n.layout.offset_y = chip.y + 6.0;
            n.content.text = Some(snap.biome_clock.to_string());
        }
        if let Some(n) = self.runtime.tree.node_mut(self.minimap.coords) {
            n.state.visible = true;
            n.layout.offset_x = chip.x + 8.0;
            n.layout.offset_y = chip.y + 24.0;
            n.content.text = Some(snap.coords.to_string());
        }

        let (hx, hy, slot_sz, gap, _) = hotbar_geom(snap.screen_w, snap.screen_h);
        for i in 0..HOTBAR_SLOTS {
            let x = hx + i as f32 * (slot_sz + gap);
            let selected = snap.hotbar_sel % HOTBAR_SLOTS == i;
            let ring = if selected {
                HUD_HOTBAR_RING
            } else {
                HUD_HOTBAR_RING_IDLE
            };
            let face = if selected {
                HUD_HOTBAR_SELECTED
            } else {
                HUD_HOTBAR_IDLE
            };
            let slot = &self.hotbar[i];
            if let Some(n) = self.runtime.tree.node_mut(slot.ring) {
                n.state.visible = true;
                n.style.background = Some(ring);
                n.layout.offset_x = x - 2.0;
                n.layout.offset_y = hy - 2.0;
                n.layout.width = Size::Px(slot_sz + 4.0);
                n.layout.height = Size::Px(slot_sz + 4.0);
            }
            if let Some(n) = self.runtime.tree.node_mut(slot.face) {
                n.state.visible = true;
                n.style.background = Some(face);
                n.layout.offset_x = x;
                n.layout.offset_y = hy;
                n.layout.width = Size::Px(slot_sz);
                n.layout.height = Size::Px(slot_sz);
            }
            if let Some(n) = self.runtime.tree.node_mut(slot.hilite) {
                n.state.visible = selected;
                n.layout.offset_x = x - 2.0;
                n.layout.offset_y = hy - 2.0;
                n.layout.width = Size::Px(slot_sz + 4.0);
            }
            if let Some(n) = self.runtime.tree.node_mut(slot.key) {
                n.state.visible = true;
                n.layout.offset_x = x + 4.0;
                n.layout.offset_y = hy + 2.0;
            }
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

//! Playing HUD：组合组件，不直接拼叶子节点下标。

use spark_types::Vec2;
use spark_input::Input;
use spark_renderer::DrawList;
use spark_widget::{Insets, Layout, LayoutSpec, Size, UiFrame, UiRuntime, hud_root};

use crate::render::hud::{HOTBAR_SLOTS, hotbar_geom};

use super::components::{BrandToast, HotbarSlot, MinimapChip};

/// Playing 轻量 chrome。
pub struct PlayingHudUi {
    runtime: UiRuntime,
    brand_toast: BrandToast,
    minimap: MinimapChip,
    hotbar: [HotbarSlot; HOTBAR_SLOTS],
}

/// `sync` 所需的一帧快照。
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

        let mut root = hud_root()
            .key("playing-hud")
            .layout(LayoutSpec {
                kind: Layout::Absolute,
                width: Size::Fill,
                height: Size::Fill,
                ..LayoutSpec::default()
            })
            .child(BrandToast::build_brand())
            .child(BrandToast::build_toast())
            .child(MinimapChip::build());

        for i in 0..HOTBAR_SLOTS {
            root = root.child(HotbarSlot::build(i));
        }

        let hud = runtime.mount_hud(root).expect("mount playing hud");
        let brand_toast = BrandToast::bind(&runtime.tree, hud).expect("bind brand/toast");
        let minimap = MinimapChip::bind(&runtime.tree, hud).expect("bind minimap");
        let hotbar = std::array::from_fn(|i| {
            let key = HotbarSlot::key_for(i);
            let slot_root = runtime
                .tree
                .child_by_key(hud, &key)
                .unwrap_or_else(|| panic!("missing {key}"));
            HotbarSlot::bind(&runtime.tree, slot_root).unwrap_or_else(|| panic!("bind {key}"))
        });

        Self {
            runtime,
            brand_toast,
            minimap,
            hotbar,
        }
    }

    pub fn sync(&mut self, snap: &PlayingHudSnap<'_>) {
        self.brand_toast.sync(
            &mut self.runtime.tree,
            snap.screen_w,
            snap.screen_h,
            snap.toast,
            snap.toast_t,
        );
        self.minimap
            .sync(&mut self.runtime.tree, snap.biome_clock, snap.coords);

        let (hx, hy, slot_sz, gap, _) = hotbar_geom(snap.screen_w, snap.screen_h);
        for i in 0..HOTBAR_SLOTS {
            let x = hx + i as f32 * (slot_sz + gap);
            let selected = snap.hotbar_sel % HOTBAR_SLOTS == i;
            self.hotbar[i].sync(&mut self.runtime.tree, x, hy, slot_sz, selected);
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

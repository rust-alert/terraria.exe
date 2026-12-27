//! Playing HUD：组合组件，不直接拼叶子节点下标。

use spark_types::Vec2;
use spark_input::Input;
use spark_renderer::UiRenderBatch;
use spark_widget::{Insets, Layout, LayoutSpec, Size, UiFrame, UiRuntime, hud_root};

use crate::render::hud::{HOTBAR_SLOTS, hotbar_geom};

use super::components::{
    BagPanel, BagPanelSnap, BrandToast, HotbarSlot, MapPanel, MapPanelSnap, MinimapChip, ShopPanel,
    ShopPanelSnap, VitalsChrome, VitalsSnap,
};
use super::item_icon::ItemIconSnap;

/// Playing 轻量 chrome。
pub struct PlayingHudUi {
    runtime: UiRuntime,
    brand_toast: BrandToast,
    minimap: MinimapChip,
    hotbar: [HotbarSlot; HOTBAR_SLOTS],
    bag: BagPanel,
    shop: ShopPanel,
    map: MapPanel,
    vitals: VitalsChrome,
}

/// `sync` 所需的一帧快照。
pub struct PlayingHudSnap<'a> {
    pub screen_w: f32,
    pub screen_h: f32,
    pub toast: &'a str,
    pub toast_t: f32,
    pub hotbar_sel: usize,
    pub hotbar_items: &'a [Option<ItemIconSnap>],
    pub biome_clock: &'a str,
    pub coords: &'a str,
    pub bag: Option<BagPanelSnap<'a>>,
    pub shop: Option<ShopPanelSnap<'a>>,
    pub map_open: bool,
    pub vitals: Option<VitalsSnap>,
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
            .child(MinimapChip::build())
            .child(BagPanel::build())
            .child(ShopPanel::build())
            .child(MapPanel::build())
            .child(VitalsChrome::build());

        for i in 0..HOTBAR_SLOTS {
            root = root.child(HotbarSlot::build(i));
        }

        let hud = runtime.mount_hud(root).expect("mount playing hud");
        let brand_toast = BrandToast::bind(&runtime.tree, hud).expect("bind brand/toast");
        let minimap = MinimapChip::bind(&runtime.tree, hud).expect("bind minimap");
        let bag = BagPanel::bind(&runtime.tree, hud).expect("bind bag panel");
        let shop = ShopPanel::bind(&runtime.tree, hud).expect("bind shop panel");
        let map = MapPanel::bind(&runtime.tree, hud).expect("bind map panel");
        let vitals = VitalsChrome::bind(&runtime.tree, hud).expect("bind vitals");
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
            bag,
            shop,
            map,
            vitals,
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
            let item = snap.hotbar_items.get(i).and_then(|s| s.as_ref());
            self.hotbar[i].sync(&mut self.runtime.tree, x, hy, slot_sz, selected, item);
        }

        match &snap.bag {
            Some(bag) => self.bag.sync(&mut self.runtime.tree, bag),
            None => self.bag.sync(
                &mut self.runtime.tree,
                &BagPanelSnap {
                    open: false,
                    screen_w: snap.screen_w,
                    screen_h: snap.screen_h,
                    bag_n: 0,
                    chest_open: false,
                    chest_filled: 0,
                    subtitle: "",
                    craft_rows: &[],
                    bag_items: &[],
                    chest_items: &[],
                    armor: None,
                    accessory: None,
                },
            ),
        }

        match &snap.shop {
            Some(shop) => self.shop.sync(&mut self.runtime.tree, shop),
            None => self.shop.sync(
                &mut self.runtime.tree,
                &ShopPanelSnap {
                    open: false,
                    screen_w: snap.screen_w,
                    subtitle: "",
                    rows: &[],
                },
            ),
        }

        self.map.sync(
            &mut self.runtime.tree,
            &MapPanelSnap {
                open: snap.map_open,
                screen_w: snap.screen_w,
                screen_h: snap.screen_h,
            },
        );

        if let Some(v) = &snap.vitals {
            self.vitals.sync(&mut self.runtime.tree, v);
        } else {
            self.vitals.hide(&mut self.runtime.tree);
        }

        self.runtime.invalidate_layout();
    }

    pub fn tick(&mut self, input: &Input, dt: f32, screen_w: f32, screen_h: f32, dpi_scale: f32) {
        let frame = UiFrame {
            dt,
            screen_size: Vec2::new(screen_w, screen_h),
            dpi_scale: dpi_scale.max(0.01),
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

    /// 安装当前帧 HUD 贴图（物品图标 / 心 / 魔力星 / 按钮），与世界层使用的图集句柄保持一致。
    pub fn install_textures(
        &mut self,
        icons: &crate::icons::IconAtlas,
        chrome: &crate::hud_chrome::HudChrome,
    ) {
        let mut textures = super::hud_textures::HudTextureResolver::new();
        textures.ingest_atlases(icons, chrome);
        self.runtime.set_texture_resolver(Box::new(textures));
    }

    /// 写入 UI 批次（不经世界 `DrawList`）。
    pub fn paint_into(&mut self, batch: &mut UiRenderBatch) {
        self.runtime.paint_into(batch);
    }
}

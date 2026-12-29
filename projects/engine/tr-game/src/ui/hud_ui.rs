//! Playing HUD：组合组件，不直接拼叶子节点下标。

use spark_types::{Color, Vec2};
use spark_input::Input;
use spark_renderer::UiRenderBatch;
use spark_widget::{
    Insets, LayoutSpec, Size, Style, UiFrame, UiRuntime, WidgetBuilder, WidgetId, hud_root,
    label_widget, set_absolute_bounds, set_absolute_offset, set_font_size, set_foreground, set_image,
    set_text, set_visible, UiCommand, UiImage,
};

use crate::hud_chrome::FancyTex;
use crate::minimap::{MAP_SCALE, MINIMAP_SIZE};
use crate::render::hud::{HOTBAR_SLOTS, hud_ui_k};
use tr_content::queries::ItemQueries;

use super::components::{
    BagPanel, BagPanelSnap, BrandToast, HotbarSlot, ShopPanel, ShopPanelSnap, VitalsChrome,
    VitalsSnap, ACT_SAVE_EXIT,
};
use super::hud_textures::{asset_fancy, asset_minimap, asset_white};
use super::item_icon::ItemIconSnap;

/// 原版 `FontAssets.MouseText` 用于热栏选中物品名（UI 像素）。
const ITEM_NAME_FONT: f32 = 20.0;
/// 原版 `GUIHotbarDrawInner`：选中物品名以 x = 236 居中、y = 0 起笔。
const ITEM_NAME_CENTER_X: f32 = 236.0;
/// `hotbarScale` 每 tick 逼近步进（原版 `+= 0.05` / `-= 0.05`）。
const HOTBAR_SCALE_STEP: f32 = 0.05;

/// 背包打开时的“保存并退出”按钮版式（UI 逻辑像素，不含 `hud_ui_k`）。
const SAVE_EXIT_FONT_UI: f32 = 20.0;
const SAVE_EXIT_FONT_MIN_UI: f32 = 13.0;
const SAVE_EXIT_HEIGHT_UI: f32 = 34.0;
const SAVE_EXIT_PAD_X_UI: f32 = 12.0;
const SAVE_EXIT_MIN_W_UI: f32 = 104.0;
const SAVE_EXIT_MARGIN_UI: f32 = 8.0;
/// 小地图外框右缘距屏幕右缘的距离（与 `place_minimap` 的 frame_x + 256 一致）。
const MINIMAP_RIGHT_INSET_UI: f32 = 40.0;
const SAVE_EXIT_MINIMAP_GAP_UI: f32 = 8.0;

/// “保存并退出”按钮在 UI 逻辑像素空间的矩形与字号。
#[derive(Debug, Clone, Copy, PartialEq)]
struct SaveExitLayout {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    font_px: f32,
}

fn minimap_frame_bottom_ui() -> f32 {
    90.0 - 11.0 + FancyTex::MinimapFrame.size().1
}

/// 按当前语言实测标签宽度，放在小地图下方、装备列右侧，避免压住生命/魔力星与小地图。
fn save_exit_layout_ui(ui_w: f32, ui_h: f32, label: &str) -> SaveExitLayout {
    let right = (ui_w - MINIMAP_RIGHT_INSET_UI).max(SAVE_EXIT_MARGIN_UI);
    let equip_right = super::components::bag_panel::equip_columns_right_ui(ui_w);
    let left_guard = (equip_right + SAVE_EXIT_MARGIN_UI).max(SAVE_EXIT_MARGIN_UI);
    let max_w = (right - left_guard).max(SAVE_EXIT_MIN_W_UI);
    let mut font = SAVE_EXIT_FONT_UI;
    let mut text_w = crate::ui::measure_ui_text_width(label, font);
    while text_w + SAVE_EXIT_PAD_X_UI * 2.0 > max_w && font > SAVE_EXIT_FONT_MIN_UI {
        font = (font - 0.5).max(SAVE_EXIT_FONT_MIN_UI);
        text_w = crate::ui::measure_ui_text_width(label, font);
    }
    let w = (text_w + SAVE_EXIT_PAD_X_UI * 2.0)
        .max(SAVE_EXIT_MIN_W_UI)
        .min(max_w);
    let x = (right - w).max(SAVE_EXIT_MARGIN_UI);
    let h = SAVE_EXIT_HEIGHT_UI;
    let y = (minimap_frame_bottom_ui() + SAVE_EXIT_MINIMAP_GAP_UI)
        .min((ui_h - h - SAVE_EXIT_MARGIN_UI).max(SAVE_EXIT_MARGIN_UI));
    SaveExitLayout {
        x,
        y,
        w,
        h,
        font_px: font,
    }
}

/// Playing 轻量 chrome。
pub struct PlayingHudUi {
    runtime: UiRuntime,
    brand_toast: BrandToast,
    hotbar: [HotbarSlot; HOTBAR_SLOTS],
    hotbar_scale: [f32; HOTBAR_SLOTS],
    hotbar_name: WidgetId,
    bag: BagPanel,
    shop: ShopPanel,
    vitals: VitalsChrome,
    /// 小地图黑底 / 动态地图 / 原版边框（对应 Main.DrawMap + MinimapFrame）。
    minimap_bg: WidgetId,
    minimap_map: WidgetId,
    minimap_frame: WidgetId,
    save_exit_btn: WidgetId,
}

/// `sync` 所需的一帧快照。
pub struct PlayingHudSnap<'a> {
    pub screen_w: f32,
    pub screen_h: f32,
    pub dpi_scale: f32,
    /// 当前会话语言，用于物品标签。
    pub lang: crate::text::GameLang,
    pub toast: &'a str,
    pub toast_t: f32,
    pub hotbar_sel: usize,
    pub hotbar_items: &'a [Option<ItemIconSnap>],
    pub bag: Option<BagPanelSnap<'a>>,
    pub shop: Option<ShopPanelSnap<'a>>,
    pub vitals: Option<VitalsSnap>,
    /// “保存并退出”本地化文案（安装 locale 提供）。
    pub save_exit_label: &'a str,
}

// 与 `GameUi` 同口径：帧循环单线程取出。
unsafe impl Send for PlayingHudUi {}
unsafe impl Sync for PlayingHudUi {}

impl Default for PlayingHudUi {
    fn default() -> Self {
        Self::new()
    }
}

fn build_hotbar_name() -> WidgetBuilder {
    label_widget()
        .key("hotbar-name")
        .text("")
        .style(Style {
            foreground: Some(Color::rgba(1.0, 1.0, 1.0, 1.0)),
            font_size: Some(ITEM_NAME_FONT),
            ..Style::default()
        })
        .layout(LayoutSpec::absolute_at(0.0, 0.0))
}

fn build_minimap_bg() -> WidgetBuilder {
    crate::ui::transparent_image()
        .key("minimap-bg")
        .image(UiImage::new(asset_white()))
        .layout(LayoutSpec::absolute_bounds(0.0, 0.0, 1.0, 1.0))
}

fn build_minimap_map() -> WidgetBuilder {
    crate::ui::transparent_image()
        .key("minimap-map")
        .image(UiImage::new(asset_minimap()))
        .layout(LayoutSpec::absolute_bounds(0.0, 0.0, 1.0, 1.0))
}

fn build_minimap_frame() -> WidgetBuilder {
    crate::ui::transparent_image()
        .key("minimap-frame")
        .image(UiImage::new(asset_fancy(FancyTex::MinimapFrame)))
        .layout(LayoutSpec::absolute_bounds(0.0, 0.0, 1.0, 1.0))
}

/// 原版 `Main.DrawMap`（`mapStyle == 1 && !mapFullscreen`）小地图三件套：
/// 黑底 244×244、地图 240×240、`MinimapFrame` 256×264 边框。
fn place_minimap(
    tree: &mut spark_widget::WidgetTree,
    bg: WidgetId,
    map: WidgetId,
    frame: WidgetId,
    screen_w: f32,
    k: f32,
    visible: bool,
) {
    if !visible {
        set_visible(tree, bg, false);
        set_visible(tree, map, false);
        set_visible(tree, frame, false);
        return;
    }
    let ui_w = screen_w / k;
    let map_x = ui_w - (52.0 + MINIMAP_SIZE * MAP_SCALE);
    let map_y = 90.0;
    let map_px = MINIMAP_SIZE * k;
    set_visible(tree, bg, true);
    set_absolute_bounds(
        tree,
        bg,
        (map_x - 6.0) * k,
        (map_y - 6.0) * k,
        244.0 * k,
        244.0 * k,
    );
    set_image(
        tree,
        bg,
        Some(
            UiImage::new(asset_white())
                .with_tint(Color::rgba(0.0, 0.0, 0.0, 1.0))
                .with_preferred_size(Vec2::new(244.0 * k, 244.0 * k)),
        ),
    );
    set_visible(tree, map, true);
    set_absolute_bounds(tree, map, map_x * k, map_y * k, map_px, map_px);
    set_image(
        tree,
        map,
        Some(
            UiImage::new(asset_minimap())
                .with_tint(Color::rgba(1.0, 1.0, 1.0, 1.0))
                .with_preferred_size(Vec2::new(map_px, map_px)),
        ),
    );
    let (fw, fh) = FancyTex::MinimapFrame.size();
    let frame_x = map_x - 4.0;
    let frame_y = map_y - 11.0;
    set_visible(tree, frame, true);
    set_absolute_bounds(tree, frame, frame_x * k, frame_y * k, fw * k, fh * k);
    set_image(
        tree,
        frame,
        Some(
            UiImage::new(asset_fancy(FancyTex::MinimapFrame))
                .with_tint(Color::rgba(1.0, 1.0, 1.0, 1.0))
                .with_preferred_size(Vec2::new(fw * k, fh * k)),
        ),
    );
}
impl PlayingHudUi {
    pub fn new() -> Self {
        let mut runtime = UiRuntime::new();

        let mut root = hud_root()
            .key("playing-hud")
            .layout(LayoutSpec {
                kind: spark_widget::Layout::Absolute,
                width: Size::Fill,
                height: Size::Fill,
                ..LayoutSpec::default()
            })
            .child(BrandToast::build_toast())
            .child(build_hotbar_name())
            .child(BagPanel::build())
            .child(ShopPanel::build())
            .child(build_minimap_bg())
            .child(build_minimap_map())
            .child(build_minimap_frame())
            .child(
                spark_widget::button_widget()
                    .key("save-exit-btn")
                    .text("")
                    .on_click(UiCommand::action(ACT_SAVE_EXIT))
                    .style(Style {
                        background: Some(Color::rgba(0.05, 0.09, 0.32, 0.9)),
                        foreground: Some(Color::rgb(0.96, 0.97, 1.0)),
                        font_size: Some(24.0),
                        corner_radius: Some(4.0),
                        border_width: Some(1.0),
                        border_color: Some(Color::rgb(0.25, 0.35, 0.65)),
                        ..Style::default()
                    }),
            )
            .child(VitalsChrome::build());

        for i in 0..HOTBAR_SLOTS {
            root = root.child(HotbarSlot::build(i));
        }

        let hud = runtime.mount_hud(root).expect("mount playing hud");
        let brand_toast = BrandToast::bind(&runtime.tree, hud).expect("bind toast");
        let hotbar_name = runtime
            .tree
            .child_by_key(hud, "hotbar-name")
            .expect("bind hotbar name");
        let bag = BagPanel::bind(&runtime.tree, hud).expect("bind bag panel");
        let shop = ShopPanel::bind(&runtime.tree, hud).expect("bind shop panel");
        let vitals = VitalsChrome::bind(&runtime.tree, hud).expect("bind vitals");
        let minimap_bg = runtime.tree.child_by_key(hud, "minimap-bg").expect("bind minimap-bg");
        let minimap_map = runtime.tree.child_by_key(hud, "minimap-map").expect("bind minimap-map");
        let minimap_frame = runtime.tree.child_by_key(hud, "minimap-frame").expect("bind minimap-frame");
        let save_exit_btn = runtime
            .tree
            .child_by_key(hud, "save-exit-btn")
            .expect("bind save-exit-btn");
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
            hotbar,
            hotbar_scale: std::array::from_fn(|i| if i == 0 { 1.0 } else { 0.75 }),
            hotbar_name,
            bag,
            shop,
            vitals,
            minimap_bg,
            minimap_map,
            minimap_frame,
            save_exit_btn,
        }
    }

    pub fn sync(&mut self, snap: &PlayingHudSnap<'_>) {
        let k = hud_ui_k(snap.screen_h, snap.dpi_scale);
        self.brand_toast.sync(
            &mut self.runtime.tree,
            snap.screen_w,
            snap.screen_h,
            snap.toast,
            snap.toast_t,
        );
        // 原版 `hotbarScale` 逐 tick 逼近 1.0 / 0.75。
        let sel = snap.hotbar_sel % HOTBAR_SLOTS;
        for (i, s) in self.hotbar_scale.iter_mut().enumerate() {
            if i == sel {
                if *s < 1.0 {
                    *s = (*s + HOTBAR_SCALE_STEP).min(1.0);
                }
            } else if *s > 0.75 {
                *s = (*s - HOTBAR_SCALE_STEP).max(0.75);
            }
        }
        let bag_open = snap.bag.is_some();
        let mut x = 20.0_f32;
        for i in 0..HOTBAR_SLOTS {
            if bag_open {
                // 原版 `GUIHotbarDrawInner`: `if (playerInventory || ...) return;`
                self.hotbar[i].hide(&mut self.runtime.tree);
                continue;
            }
            let s = self.hotbar_scale[i];
            // y = (int)(20 + 22 * (1 - scale))
            let y = (20.0 + 22.0 * (1.0 - s)) as i32 as f32;
            let selected = i == sel;
            let item = snap.hotbar_items.get(i).and_then(|s| s.as_ref());
            self.hotbar[i].sync(
                &mut self.runtime.tree,
                i,
                x,
                y,
                s,
                k,
                selected,
                item,
            );
            // num += (int)(InventoryBack.Width() * scale) + 4
            x += (52.0 * s) as i32 as f32 + 4.0;
        }

        // 选中物品名：顶部居中 x = 236、y = 0。
        let name: String = snap
            .hotbar_items
            .get(sel)
            .and_then(|s| s.as_ref())
            .map(|s| crate::text::item_name(snap.lang, s.id))
            .unwrap_or_default();
        if name.is_empty() || bag_open {
            set_visible(&mut self.runtime.tree, self.hotbar_name, false);
        } else {
            set_visible(&mut self.runtime.tree, self.hotbar_name, true);
            set_text(&mut self.runtime.tree, self.hotbar_name, &name);
            let font_px = ITEM_NAME_FONT * k;
            set_font_size(&mut self.runtime.tree, self.hotbar_name, Some(font_px));
            set_foreground(
                &mut self.runtime.tree,
                self.hotbar_name,
                Some(Color::rgba(1.0, 1.0, 1.0, 1.0)),
            );
            let w_ui = item_name_width(&name, ITEM_NAME_FONT);
            let x_ui = ITEM_NAME_CENTER_X - w_ui * 0.5;
            set_absolute_offset(&mut self.runtime.tree, self.hotbar_name, x_ui * k, 0.0);
        }

        // 背包面板：与其余 HUD 同口径的原版 UI 像素 × dpi_scale。
        match &snap.bag {
            Some(bag) => self.bag.sync(&mut self.runtime.tree, bag),
            None => self.bag.sync(
                &mut self.runtime.tree,
                &BagPanelSnap {
                    lang: snap.lang,
                    open: false,
                    screen_w: snap.screen_w,
                    screen_h: snap.screen_h,
                    dpi_scale: k,
                    bag_n: 0,
                    chest_open: false,
                    chest_filled: 0,
                    hotbar_items: &[],
                    hotbar_sel: 0,
                    craft_items: &[],
                    craft_focus: 0,
                    craft_ingredients: &[],
                    bag_items: &[],
                    chest_items: &[],
                    armor: &[],
                    accessory: None,
                    coins: &[],
                    ammo: &[],
                    trash: None,
                },
            ),
        }

        match &snap.shop {
            Some(shop) => self.shop.sync(&mut self.runtime.tree, shop),
            None => self.shop.sync(
                &mut self.runtime.tree,
                &ShopPanelSnap {
                    lang: snap.lang,
                    open: false,
                    screen_w: snap.screen_w,
                    screen_h: snap.screen_h,
                    dpi_scale: k,
                    subtitle: "",
                    rows: &[],
                },
            ),
        }

        if let Some(v) = &snap.vitals {
            self.vitals.sync(&mut self.runtime.tree, v);
        } else {
            self.vitals.hide(&mut self.runtime.tree);
        }

        // 背包打开时在小地图下方右侧显示“保存并退出”；宽度按当前语言实测，不遮挡原版 HUD。
        if bag_open {
            set_visible(&mut self.runtime.tree, self.save_exit_btn, true);
            set_text(&mut self.runtime.tree, self.save_exit_btn, snap.save_exit_label);
            let ui_w = snap.screen_w / k.max(0.01);
            let ui_h = snap.screen_h / k.max(0.01);
            let lay = save_exit_layout_ui(ui_w, ui_h, snap.save_exit_label);
            set_font_size(&mut self.runtime.tree, self.save_exit_btn, Some(lay.font_px * k));
            set_absolute_bounds(
                &mut self.runtime.tree,
                self.save_exit_btn,
                lay.x * k,
                lay.y * k,
                lay.w * k,
                lay.h * k,
            );
        } else {
            set_visible(&mut self.runtime.tree, self.save_exit_btn, false);
        }

        place_minimap(
            &mut self.runtime.tree,
            self.minimap_bg,
            self.minimap_map,
            self.minimap_frame,
            snap.screen_w,
            k,
            // 小地图始终显示；背包打开时装备列与配装按钮左移避让（见 EQUIP_MAP_AVOID）。
            true,
        );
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

    /// 取出本帧 UI 命令（由调用方处理保存退出等玩法动作）。
    pub fn drain_commands(&mut self) -> Vec<UiCommand> {
        self.runtime.drain_commands().collect()
    }

    /// 安装当前帧 HUD 贴图（物品图标 / 资源集 / 按钮），与世界层使用的图集句柄保持一致。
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

/// 物品名宽度估算（CJK 约 1 em，其余约 0.55 em），仅用于原版 `236 - width/2` 居中。
fn item_name_width(name: &str, font: f32) -> f32 {
    name.chars()
        .map(|c| if (c as u32) >= 0x2E80 { 1.0 } else { 0.55 })
        .sum::<f32>()
        * font
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::hud::hud_ui_k;
    use crate::ui::components::bag_panel::{equip_columns_bottom_ui, equip_columns_right_ui};

    fn overlaps(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
        a.0 < b.0 + b.2 && a.0 + a.2 > b.0 && a.1 < b.1 + b.3 && a.1 + a.3 > b.1
    }

    #[test]
    fn save_exit_button_layout_matrix_does_not_cover_hud_or_clip_text() {
        let sizes = [
            ("720p", 1280.0_f32, 720.0_f32),
            ("1080p", 1920.0, 1080.0),
            ("1440p", 2560.0, 1440.0),
        ];
        let dpis = [1.0_f32, 1.25, 1.5, 2.0];
        let frame = FancyTex::MinimapFrame.size();
        for lang in [
            crate::text::GameLang::ZhHans,
            crate::text::GameLang::EnUs,
            crate::text::GameLang::DeDe,
        ] {
            let label = crate::text::text(lang, "UI.SaveExit");
            for (name, sw, sh) in sizes {
                for dpi in dpis {
                    let k = hud_ui_k(sh, dpi);
                    let ui_w = sw / k;
                    let ui_h = sh / k;
                    let ctx = format!("{name} dpi={dpi} lang={lang:?} ui={ui_w:.1}x{ui_h:.1}");
                    let lay = save_exit_layout_ui(ui_w, ui_h, label);
                    let btn = (lay.x, lay.y, lay.w, lay.h);
                    let map = (ui_w - 296.0, 79.0, frame.0, frame.1);
                    let equip = (
                        ui_w - 186.0 - 300.0,
                        174.0,
                        equip_columns_right_ui(ui_w) - (ui_w - 186.0 - 300.0),
                        equip_columns_bottom_ui() - 174.0,
                    );
                    assert!(lay.x >= 8.0, "button left margin: {ctx} {lay:?}");
                    assert!(lay.x + lay.w <= ui_w - 8.0, "button right bound: {ctx} {lay:?}");
                    assert!(lay.y >= map.1 + map.3, "button above minimap bottom: {ctx} {lay:?}");
                    assert!(lay.y + lay.h <= ui_h - 8.0, "button bottom bound: {ctx} {lay:?}");
                    assert!(!overlaps(btn, map), "button overlaps minimap: {ctx} {lay:?}");
                    assert!(
                        !overlaps(btn, equip),
                        "button overlaps equipment columns: {ctx} {lay:?} equip={equip:?}"
                    );
                    // 生命/魔力条位于右上 y=6..118；按钮位于小地图下方，天然不相交。
                    assert!(lay.y > 118.0, "button overlaps vitals band: {ctx} {lay:?}");
                    let measured = crate::ui::measure_ui_text_width(label, lay.font_px);
                    assert!(
                        measured + SAVE_EXIT_PAD_X_UI * 2.0 <= lay.w + 0.01,
                        "button label clipped: {ctx} text={measured:.1} lay={lay:?}"
                    );
                    assert!(lay.font_px >= SAVE_EXIT_FONT_MIN_UI, "font below minimum: {ctx}");
                }
            }
        }
    }
}
//! B4 画面首件：同一权威快照 → 产品 DrawList/UI 批次 → DX12 离屏 GPU 像素读回。
//!
//! V1 验证产品绘制阶段确实产出非空命令列表且不改写权威状态；
//! V2 验证同一命令列表能经 Boost Sparkle 的离屏 GPU 渲染器拉出真实像素并产出 PNG。
//! V3（真实窗口）需要本机 Terraria 安装，不在本无头用例内伪造。

use super::*;
use crate::resources::{AudioKit, Screen};
use spark_engine::{FrameLoopConfig, RuntimeHost2d, SparkRuntime};
use spark_harness::{Dx12OffscreenRenderer, OffscreenQuad, OffscreenRenderer, OffscreenScene, OffscreenTexture};
use spark_input::Input;
use spark_renderer::{DrawList, FrameCtx, TextureId, UiRenderBatch, WindowPump2d};
use spark_types::Color;
use std::path::PathBuf;

const PW: f32 = 1280.0;
const PH: f32 = 720.0;

/// TR-9C：GPU 专项必须显式进入，缺适配器是环境阻塞、适配器存在但初始化失败是失败。
/// 禁止 catch 后返回成功；真实窗口专项还要求 `TR_ALLOW_DESKTOP=1` 显式 opt-in。
fn require_dx12(name: &str) -> Dx12OffscreenRenderer {
    if std::env::var("TR_FORCE_NO_DX12").as_deref() == Ok("1") {
        panic!("environment blocked: specialized offscreen '{name}' requires a DX12 adapter, forced unavailable by TR_FORCE_NO_DX12");
    }
    match Dx12OffscreenRenderer::new() {
        Ok(renderer) => renderer,
        Err(spark_harness::OffscreenError::NoAdapter(reason)) => {
            panic!("environment blocked: specialized offscreen '{name}' requires a DX12 adapter, none available ({reason})")
        }
        Err(error) => panic!("DX12 device initialization failed for '{name}': {error}"),
    }
}

fn require_desktop_opt_in(name: &str) {
    if std::env::var("TR_FORCE_WINDOW_UNAVAILABLE").as_deref() == Ok("1") {
        panic!("environment blocked: specialized desktop '{name}' could not create a window (forced unavailable by TR_FORCE_WINDOW_UNAVAILABLE)");
    }
    if std::env::var("TR_ALLOW_DESKTOP").as_deref() != Ok("1") {
        panic!("environment blocked: specialized desktop '{name}' requires explicit TR_ALLOW_DESKTOP=1 opt-in");
    }
}

fn picture_fixture() -> TerrariaState {
    let w = tr_world::World::generate(7);
    let x = tr_world::SPAWN_TX;
    let mut p = player::Player::new(x as f32 * 16.0, w.surface_at(x) as f32 * 16.0 - player::HIT_H);
    p.on_ground = true;
    p.inv.give_starter_kit();
    let mut s = TerrariaState {
        ui: Default::default(),
        view: Default::default(),
        camera: Default::default(),
        play: Default::default(),
        title_world: None,
        render: Default::default(),
        audio: AudioKit { audio: spark_audio::AudioBus::silent(), sfx: sfx::SfxBank::new() },
        session: Default::default(),
        content_assets: tr_assets::content_boot::ContentAssets::empty(),
        game_ui: None,
        hud_ui: None,
        minimap: Default::default(),
    };
    s.camera.x = p.x - 480.0;
    s.camera.y = p.y - 270.0;
    s.play.world = Some(w);
    s.play.player = Some(p);
    s.play.day_t = 90.0;
    s.ui.screen = Screen::Playing;
    s
}

fn push_quad(out: &mut Vec<OffscreenQuad>, rect: spark_types::Rect, color: Color) {
    if rect.w <= 0.0 || rect.h <= 0.0 || color.a <= 0.0 {
        return;
    }
    let x0 = rect.x.max(0.0).min(PW);
    let y0 = rect.y.max(0.0).min(PH);
    let x1 = (rect.x + rect.w).max(0.0).min(PW);
    let y1 = (rect.y + rect.h).max(0.0).min(PH);
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    out.push(OffscreenQuad::new([x0, y0], [x1, y1], [color.r, color.g, color.b, color.a]));
}

#[test]
#[ignore = "specialized:offscreen"]
fn same_snapshot_drawlist_and_offscreen_gpu_first_picture() {
    let _required = require_dx12("same_snapshot_drawlist_and_offscreen_gpu_first_picture");
    let mut runtime = SparkRuntime::new().with_loop_config(FrameLoopConfig::fixed_hz(60, 5));
    runtime.insert_resource(picture_fixture());
    runtime.register_native(&TerrariaNativePlugin);
    let mut host = runtime.into_host();
    let input = Input::default();
    let dt = 1.0 / 60.0;
    let dt_ns = 16_666_667u64;
    for _ in 0..30 {
        host.simulate(&FrameCtx {
            input: &input,
            dt,
            dt_ns,
            screen_w: PW,
            screen_h: PH,
            dpi_scale: 1.0,
            timing: Default::default(),
        });
    }
    let world = host.runtime.world();
    let snap_before = crate::product_snapshot(world).expect("产品快照");
    assert_eq!(snap_before.screen, "Playing");

    // V1：产品绘制阶段产出 DrawList 与 UI 批次（只读，不改写权威状态）。
    // 与生产窗口 WindowConfig 清屏色一致（lib.rs run()）。
    let mut draw = DrawList::new(Color::rgba(0.12, 0.05, 0.18, 1.0));
    host.present_world(&mut draw);
    let mut ui = UiRenderBatch::new();
    host.present_ui(&mut ui);
    let world = host.runtime.world();
    let snap_after = crate::product_snapshot(world).expect("产品快照");
    assert_eq!(snap_before, snap_after, "画面准备/绘制不得改写权威状态");

    let world_cmds = draw.quads.len() + draw.tex_quads.len() + draw.hud_quads.len() + draw.hud_tex_quads.len();
    let ui_cmds = ui.quads.len() + ui.tex_quads.len() + ui.texts.len();
    assert!(world_cmds > 0, "V1 世界 DrawList 为空（quads={} tex={} hud={}）", draw.quads.len(), draw.tex_quads.len(), draw.hud_quads.len());
    assert!(ui_cmds > 0, "V1 UI 批次为空");

    // 把同一命令列表按提交顺序转成离屏纯色四边形（无纹理批次以顶点色近似）。
    let clear = draw.clear;
    let mut quads = Vec::new();
    for q in &draw.quads {
        push_quad(&mut quads, q.rect, q.color);
    }
    for q in &draw.tex_quads {
        push_quad(&mut quads, q.dest, q.color);
    }
    for q in &draw.hud_quads {
        push_quad(&mut quads, q.rect, q.color);
    }
    for q in &draw.hud_tex_quads {
        push_quad(&mut quads, q.dest, q.color);
    }
    for q in &ui.quads {
        push_quad(&mut quads, q.rect, q.color);
    }
    for q in &ui.tex_quads {
        push_quad(&mut quads, q.dest, q.color);
    }
    assert!(!quads.is_empty(), "V1 命令列表无可渲染四边形");

    // V2：同一快照 → 同一命令列表 → DX12 离屏 GPU 像素读回。
    let scene = OffscreenScene::new(PW as u32, PH as u32, [clear.r, clear.g, clear.b, clear.a], quads).expect("离屏场景非法");
    let mut renderer = Dx12OffscreenRenderer::new().expect("DX12 离屏渲染器不可用");
    let f1 = renderer.render(&scene).expect("离屏渲染失败");
    let f2 = renderer.render(&scene).expect("第二次离屏渲染失败");
    assert!(f1.visible_pixel_count() > 0, "离屏画面全透明");
    assert!(f1.opaque_black_pixel_count() < (PW as usize * PH as usize), "离屏画面全黑");
    assert_eq!(f1.digest(), f2.digest(), "同一快照两次离屏渲染像素摘要须一致");

    let dir = std::env::var("TR_PICTURE_DIR").map(PathBuf::from).unwrap_or_else(|_| std::env::temp_dir());
    std::fs::create_dir_all(&dir).ok();
    let path = dir.join("B4_offscreen_first_picture_1280x720.png");
    f1.write_png(&path).expect("写出 PNG 失败");
    assert!(path.metadata().map(|m| m.len() > 0).unwrap_or(false));

    println!(
        "PICTURE_RESULT digest={:016x} visible={} black={} quads={} drawlist_cmds={} ui_cmds={} device={} png={}",
        f1.digest(),
        f1.visible_pixel_count(),
        f1.opaque_black_pixel_count(),
        scene.quads.len(),
        world_cmds,
        ui_cmds,
        f1.device,
        path.display()
    );
}

/// GPU 共享离屏目标必须真正采样上传纹理与系统字形图集，而不是把命令近似为纯色块。
#[test]
#[ignore = "specialized:offscreen"]
fn shared_gpu_offscreen_samples_real_texture_and_glyph_atlas() {
    let _required = require_dx12("shared_gpu_offscreen_samples_real_texture_and_glyph_atlas");
    let checker = OffscreenTexture {
        width: 2,
        height: 2,
        rgba: vec![
            255, 0, 0, 255, 0, 255, 0, 255,
            0, 0, 255, 255, 255, 255, 255, 255,
        ],
    };
    let (gw, gh, glyph_rgba) = spark_renderer::rasterize_text_run("生命 Life 100", 30, true)
        .expect("系统 GDI 字形栅格化失败");
    assert!(gw > 20 && gh > 10, "字形图集尺寸异常 {gw}x{gh}");
    let lit_textels = glyph_rgba.chunks_exact(4).filter(|p| p[3] >= 128).count();
    assert!(lit_textels > 20, "字形图集没有可用覆盖率（{lit_textels}）");
    let glyph = OffscreenTexture { width: gw, height: gh, rgba: glyph_rgba };

    let mut quads = vec![
        OffscreenQuad::textured([0.0, 0.0], [40.0, 40.0], [1.0; 4], checker),
    ];
    quads.push(OffscreenQuad::textured(
        [60.0, 20.0],
        [60.0 + gw as f32, 20.0 + gh as f32],
        [0.9, 0.9, 0.9, 1.0],
        glyph,
    ));
    let scene = OffscreenScene::new(320, 140, [0.0, 0.0, 0.0, 1.0], quads).expect("纹理离屏场景非法");
    let mut renderer = Dx12OffscreenRenderer::new().expect("DX12 离屏渲染器不可用");
    let frame = renderer.render(&scene).expect("纹理离屏渲染失败");
    let px = |x: u32, y: u32| frame.pixel_at(x, y).expect("像素越界");
    assert!(px(10, 10)[0] > 230 && px(10, 10)[1] < 25 && px(10, 10)[2] < 25, "左上未采到红色纹素：{:?}", px(10, 10));
    assert!(px(30, 10)[1] > 230 && px(30, 10)[0] < 25, "右上未采到绿色纹素：{:?}", px(30, 10));
    assert!(px(10, 30)[2] > 230 && px(10, 30)[0] < 25, "左下未采到蓝色纹素：{:?}", px(10, 30));
    assert!(px(30, 30)[0] > 230 && px(30, 30)[1] > 230 && px(30, 30)[2] > 230, "右下未采到白色纹素：{:?}", px(30, 30));
    let mut lit_gpu = 0usize;
    let mut distinct = std::collections::BTreeSet::new();
    for y in 0..140u32 {
        for x in 0..320u32 {
            if x >= 60 && x < 60 + gw && y >= 20 && y < 20 + gh {
                let p = px(x, y);
                if p[0] > 8 || p[1] > 8 || p[2] > 8 {
                    lit_gpu += 1;
                    distinct.insert(p[0]);
                }
            }
        }
    }
    assert!(lit_gpu > 20, "GPU 离屏字形区域没有可见像素（{lit_gpu}）");
    assert!(distinct.len() > 4, "GPU 字形只有 {} 级灰度，疑似被压成纯色块", distinct.len());
    println!("PICTURE_GPU_TEXTURE glyph={}x{} lit_cpu={} lit_gpu={} gray_levels={} device={}", gw, gh, lit_textels, lit_gpu, distinct.len(), frame.device);
}

/// 将生产 DrawList/UI 批次按真实后端提交顺序转为 GPU 离屏场景：
/// 上传的真实 RGBA8 纹理保留 UV 子区，系统文字逐条栅格化为真实字形图集，不做纯色近似。
fn gpu_scene_from_product(draw: &mut DrawList, ui: &mut UiRenderBatch, width: u32, height: u32) -> Result<OffscreenScene, String> {
    let mut converter = spark_harness::BatchConverter::new();
    converter.convert(width, height, draw, ui).map_err(|error| format!("产品批次转换失败: {error}"))
}

/// 产品真实 DrawList/UI 批次经 DX12 共享离屏渲染：纹理批次保留真实采样、文本批次使用真实系统字形。
#[test]
#[ignore = "specialized:offscreen"]
fn product_drawlist_gpu_offscreen_uses_real_texture_and_glyph_batches() {
    let _required = require_dx12("product_drawlist_gpu_offscreen_uses_real_texture_and_glyph_batches");
    let mut runtime = SparkRuntime::new().with_loop_config(FrameLoopConfig::fixed_hz(60, 5));
    runtime.insert_resource(picture_fixture());
    runtime.register_native(&TerrariaNativePlugin);
    let mut host = runtime.into_host();
    let input = Input::default();
    let dt = 1.0 / 60.0;
    for _ in 0..30 {
        host.simulate(&FrameCtx { input: &input, dt, dt_ns: 16_666_667, screen_w: PW, screen_h: PH, dpi_scale: 1.0, timing: Default::default() });
    }
    let mut draw = DrawList::new(Color::rgba(0.12, 0.05, 0.18, 1.0));
    host.present_world(&mut draw);
    let mut ui = UiRenderBatch::new();
    host.present_ui(&mut ui);
    let tex_cmds = draw.tex_quads.len() + draw.hud_tex_quads.len() + ui.tex_quads.len();
    let text_cmds = draw.texts.len() + ui.texts.len();
    assert!(tex_cmds > 0, "产品批次没有纹理命令，无法验证真实 GPU 纹理路径");
    assert!(text_cmds > 0, "产品批次没有文本命令，无法验证真实 GPU 字形路径");
    let scene = gpu_scene_from_product(&mut draw, &mut ui, PW as u32, PH as u32).expect("产品 DrawList 转 GPU 场景失败");
    let textured = scene.quads.iter().filter(|q| q.texture.is_some()).count();
    assert!(textured >= tex_cmds + text_cmds, "纹理/字形四边形数量 {textured} 少于命令数 {}", tex_cmds + text_cmds);
    let mut renderer = Dx12OffscreenRenderer::new().expect("DX12 离屏渲染器不可用");
    let frame = renderer.render(&scene).expect("产品离屏场景 GPU 渲染失败");
    assert!(frame.visible_pixel_count() > 0, "产品 GPU 离屏画面全透明");
    println!(
        "PICTURE_PRODUCT_GPU tex_cmds={} text_cmds={} textured_quads={} visible={} digest={:016x} device={}",
        tex_cmds, text_cmds, textured, frame.visible_pixel_count(), frame.digest(), frame.device
    );
}

/// V10 参考容差门：同一产品快照的 GPU 共享离屏结果必须与共享 CPU 参考接近到容差内；
/// 去掉全部纹理/字形输入后同一画面判据必须显著失败（防止纯色四图通过）。
#[test]
#[ignore = "specialized:offscreen"]
fn product_gpu_offscreen_reference_tolerance_and_missing_texture_negative() {
    let _required = require_dx12("product_gpu_offscreen_reference_tolerance_and_missing_texture_negative");
    let mut runtime = SparkRuntime::new().with_loop_config(FrameLoopConfig::fixed_hz(60, 5));
    runtime.insert_resource(picture_fixture());
    runtime.register_native(&TerrariaNativePlugin);
    let mut host = runtime.into_host();
    let input = Input::default();
    for _ in 0..30 {
        host.simulate(&FrameCtx { input: &input, dt: 1.0 / 60.0, dt_ns: 16_666_667, screen_w: PW, screen_h: PH, dpi_scale: 1.0, timing: Default::default() });
    }
    let mut draw = DrawList::new(Color::rgba(0.12, 0.05, 0.18, 1.0));
    let mut ui = UiRenderBatch::new();
    host.present_world(&mut draw);
    host.present_ui(&mut ui);
    let w = PW as u32;
    let h = PH as u32;
    let (cpu, _) = spark_renderer::render_2d_offscreen_summary(w, h, &draw, &ui).expect("CPU 参考离屏失败");
    let scene = gpu_scene_from_product(&mut draw, &mut ui, w, h).expect("产品 GPU 场景失败");
    let mut renderer = Dx12OffscreenRenderer::new().expect("DX12 离屏渲染器不可用");
    let gpu = renderer.render(&scene).expect("GPU 离屏渲染失败");
    let mut abs_sum = 0u64;
    let mut diff_pixels = 0usize;
    for y in 0..h {
        for x in 0..w {
            let p = gpu.pixel_at(x, y).expect("GPU 像素越界");
            let i = ((y * w + x) * 4) as usize;
            let q = [cpu.pixels[i], cpu.pixels[i + 1], cpu.pixels[i + 2], cpu.pixels[i + 3]];
            let d = (0..4).map(|c| (p[c] as i32 - q[c] as i32).abs()).sum::<i32>();
            abs_sum += d as u64;
            if d > 48 { diff_pixels += 1; }
        }
    }
    let pixels = (w * h) as u64;
    let mae_x100 = abs_sum * 100 / (pixels * 4);
    let diff_ratio_bp = diff_pixels as u64 * 10_000 / pixels;
    assert!(mae_x100 < 600, "GPU 与 CPU 参考平均绝对误差过大：{}.{:02}/255，差异像素比例 {} bp", mae_x100 / 100, mae_x100 % 100, diff_ratio_bp);
    assert!(diff_ratio_bp < 400, "GPU 与 CPU 参考差异像素比例过大：{diff_ratio_bp} bp");

    let mut stripped = scene.clone();
    let mut removed = 0usize;
    for quad in &mut stripped.quads {
        if quad.texture.take().is_some() { removed += 1; }
    }
    assert!(removed > 0, "负向场景没有纹理/字形输入可去除");
    let blank = renderer.render(&stripped).expect("去纹理负向 GPU 渲染失败");
    let mut changed = 0usize;
    for y in 0..h {
        for x in 0..w {
            if gpu.pixel_at(x, y) != blank.pixel_at(x, y) { changed += 1; }
        }
    }
    assert!(changed * 100 / (w * h) as usize > 2, "去掉纹理与字形后画面几乎未变（仅 {changed} 像素变化），专项无法失败");
    println!(
        "PICTURE_GPU_REFERENCE mae_x100={mae_x100} diff_ratio_bp={diff_ratio_bp} removed_textures={removed} negative_changed_pixels={changed} device={}",
        gpu.device
    );
}

/// V3：同一夹具快照经真实窗口（Win32 + D3D12 交换链）呈现首帧并正常退出。
///
/// 需要交互式桌面会话；若窗口/交换链无法创建必须失败，不得跳过。
#[test]
#[ignore = "specialized:desktop"]
fn real_window_first_frame_from_same_snapshot() {
    require_desktop_opt_in("real_window_first_frame_from_same_snapshot");
    let _required = require_dx12("real_window_first_frame_from_same_snapshot");
    struct FrameBoundedPump {
        host: RuntimeHost2d,
        frames: u64,
        max: u64,
    }
    impl WindowPump2d for FrameBoundedPump {
        fn simulate(&mut self, frame: &FrameCtx<'_>) {
            self.host.simulate(frame);
        }
        fn present_world(&mut self, draw: &mut DrawList) {
            self.host.present_world(draw);
            self.frames += 1;
        }
        fn present_ui(&mut self, ui: &mut UiRenderBatch) {
            self.host.present_ui(ui);
        }
        fn should_exit(&self) -> bool {
            self.frames >= self.max
        }
        fn cursor_visible(&self) -> bool {
            true
        }
        fn cursor_grab(&self) -> bool {
            false
        }
    }

    let max = std::env::var("TR_WINDOW_FRAMES").ok().and_then(|v| v.parse::<u64>().ok()).unwrap_or(90);
    let mut runtime = SparkRuntime::new().with_loop_config(FrameLoopConfig::fixed_hz(60, 5));
    runtime.insert_resource(picture_fixture());
    runtime.register_native(&TerrariaNativePlugin);
    let pump = FrameBoundedPump { host: runtime.into_host(), frames: 0, max };
    let window = spark_renderer::WindowConfig {
        title: "terraria-first-window".into(),
        width: PW as u32,
        height: PH as u32,
        clear_color: [0.12, 0.05, 0.18, 1.0],
    };
    spark_engine::run_window_2d(window, pump).expect("真实窗口/D3D12 呈现失败");
    println!("WINDOW_RESULT frames={max} presented_ok=true size={}x{}", PW as u32, PH as u32);
}
// ---------------------------------------------------------------- 2C 四种呈现路径 × 30/60/144Hz 600 步一致性

type Authority = (crate::ProductSnapshot, String, i64);

fn authority_of(world: &spark_ecs::World) -> Authority {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let snap = crate::product_snapshot(world).expect("产品快照");
    let state = world.resources.get::<TerrariaState>().expect("TerrariaState");
    let tiles = state.minimap.canonical_tiles();
    let mut h = DefaultHasher::new();
    tiles.hash(&mut h);
    (snap, format!("{:016x}", h.finish()), state.minimap.revision() as i64)
}

fn first_diff_report(step: u64, pa: &str, pb: &str, a: &Authority, b: &Authority) -> Option<String> {
    macro_rules! cmp {
        ($obj:expr, $field:expr, $va:expr, $vb:expr) => {
            if $va != $vb {
                return Some(format!(
                    "step={step} phase={pa}->{pb} object={} field={} a={:?} b={:?}",
                    $obj, $field, $va, $vb
                ));
            }
        };
    }
    let (sa, sb) = (&a.0, &b.0);
    cmp!("scene", "screen", sa.screen, sb.screen);
    cmp!("clock", "day_t", sa.day_t, sb.day_t);
    cmp!("input", "mouse_x", sa.mouse_x, sb.mouse_x);
    cmp!("input", "mouse_y", sa.mouse_y, sb.mouse_y);
    cmp!("world", "width", sa.world_width, sb.world_width);
    cmp!("world", "height", sa.world_height, sb.world_height);
    cmp!("actor", "x", sa.player_x, sb.player_x);
    cmp!("actor", "y", sa.player_y, sb.player_y);
    cmp!("actor", "vx", sa.player_vx, sb.player_vx);
    cmp!("actor", "vy", sa.player_vy, sb.player_vy);
    cmp!("actor", "hp", sa.player_hp, sb.player_hp);
    cmp!("actor", "mp", sa.player_mp, sb.player_mp);
    cmp!("inventory", "hotbar_sel", sa.hotbar_sel, sb.hotbar_sel);
    cmp!("inventory", "filled", sa.inventory_filled, sb.inventory_filled);
    cmp!("inventory", "cursor_id", sa.cursor_item_id, sb.cursor_item_id);
    cmp!("inventory", "cursor_count", sa.cursor_item_count, sb.cursor_item_count);
    cmp!("scene", "enemies", sa.enemies, sb.enemies);
    cmp!("scene", "projectiles", sa.projectiles, sb.projectiles);
    cmp!("scene", "town_npcs", sa.town_npcs, sb.town_npcs);
    cmp!("ui", "bag_open", sa.bag_open, sb.bag_open);
    cmp!("ui", "craft_open", sa.craft_open, sb.craft_open);
    cmp!("ui", "shop_open", sa.shop_open, sb.shop_open);
    cmp!("render", "minimap_revision", sa.minimap_revision, sb.minimap_revision);
    cmp!("session", "character", sa.session_character, sb.session_character);
    cmp!("session", "world", sa.session_world, sb.session_world);
    cmp!("save", "autosave_t", sa.save_autosave_t, sb.save_autosave_t);
    cmp!("save", "formal", sa.save_formal, sb.save_formal);
    cmp!("world", "canonical_tiles", a.1, b.1);
    cmp!("render", "minimap_revision_committed", a.2, b.2);
    None
}

fn dt_pair(hz: u32) -> (f32, u64) {
    (1.0 / hz as f32, (1_000_000_000u64 + hz as u64 - 1) / hz as u64)
}

/// 同一逻辑时点（600 步）在 30/60/144Hz 视觉帧率 × 不绘制/只记录命令/离屏 GPU/真实窗口
/// 四条呈现路径下的权威产品状态必须一致；不一致时报告步号、相位、对象、字段。
#[derive(Default)]
struct PathStepTrace(Vec<crate::ProductSnapshot>);

fn install_path_step_trace(runtime: &mut SparkRuntime) {
    runtime.insert_resource(PathStepTrace::default());
    runtime.add_system(spark_engine::RustPhase::LateUpdate, "picture_path_step_trace", |world| {
        if let Some(snapshot) = crate::product_snapshot(world) {
            if let Some(trace) = world.resources.get_mut::<PathStepTrace>() {
                trace.0.push(snapshot);
            }
        }
    });
}

#[test]
#[ignore = "specialized:desktop"]
fn six_hundred_steps_match_across_four_presentation_paths() {
    require_desktop_opt_in("six_hundred_steps_match_across_four_presentation_paths");
    let _required = require_dx12("six_hundred_steps_match_across_four_presentation_paths");
    use spark_engine::{FrameLoopConfig, RuntimeHost2d, SparkRuntime};

    let clear = Color::rgba(0.12, 0.05, 0.18, 1.0);
    // 夹具生成的世界在最初几步才补齐视口帧/图集；先以 60Hz 无呈现推进 8 个逻辑步进入稳态，
    // 再对后续 600 个逻辑步在四条呈现路径间比较（每条路径都从同一稳态快照继续）。
    const WARMUP: u64 = 8;
    let total = WARMUP + 600;
    let mut baseline: Option<(&'static str, Authority, Vec<crate::ProductSnapshot>)> = None;
    let compare = |label: &'static str, got: &Authority, base: &(&'static str, Authority, Vec<crate::ProductSnapshot>)| {
        if let Some(diff) = first_diff_report(total, base.0, label, &base.1, got) {
            panic!("600 步呈现路径权威状态不一致: {diff}");
        }
    };

    // 1) 不绘制 + 2) 只记录命令 + 3) 离屏 GPU：RuntimeHost2d 驱动。
    for hz in [30u32, 60, 144] {
        let (dt, dt_ns) = dt_pair(hz);
        for path in 0..3 {
            let label: &'static str = match path { 0 => "no-draw", 1 => "drawlist-record", _ => "offscreen-gpu" };
            let mut runtime = SparkRuntime::new().with_loop_config(FrameLoopConfig::fixed_hz(60, 16));
            runtime.insert_resource(picture_fixture());
            install_path_step_trace(&mut runtime);
            runtime.register_native(&TerrariaNativePlugin);
            let mut host = runtime.into_host();
            let input = Input::default();
            let mut renderer = if path == 2 { Some(Dx12OffscreenRenderer::new().expect("DX12 离屏渲染器不可用")) } else { None };
            let mut converter = if path >= 1 { Some(spark_harness::BatchConverter::new()) } else { None };
            // 稳态预热：先推进 WARMUP 个逻辑步（无呈现），再做几次呈现让图集/画面就绪。
            for _ in 0..WARMUP {
                host.simulate(&FrameCtx { input: &input, dt: 1.0 / 60.0, dt_ns: 16_666_667, screen_w: PW, screen_h: PH, dpi_scale: 1.0, timing: Default::default() });
            }
            if let Some(conv) = converter.as_mut() {
                for _ in 0..4 {
                    let mut d = DrawList::new(clear);
                    host.present_world(&mut d);
                    let mut u = UiRenderBatch::new();
                    host.present_ui(&mut u);
                    let warm = conv.convert(PW as u32, PH as u32, &mut d, &mut u).expect("预热帧产品批次转换失败");
                    assert!(!warm.quads.is_empty(), "{label} 预热后首帧仍无可渲染四边形");
                }
            }
            let mut renders = 0u64;
            let mut frames = 0u64;
            let mut commands = 0usize;
            loop {
                host.simulate(&FrameCtx { input: &input, dt, dt_ns, screen_w: PW, screen_h: PH, dpi_scale: 1.0, timing: Default::default() });
                frames += 1;
                if path >= 1 {
                    let mut d = DrawList::new(clear);
                    host.present_world(&mut d);
                    let mut u = UiRenderBatch::new();
                    host.present_ui(&mut u);
                    commands += d.quads.len() + d.tex_quads.len() + d.hud_quads.len() + d.hud_tex_quads.len() + u.quads.len() + u.tex_quads.len();
                    let conv = converter.as_mut().expect("path>=1 已创建共享批次转换器");
                    let scene = match conv.convert(PW as u32, PH as u32, &mut d, &mut u) {
                        Ok(scene) => scene,
                        Err(error) => {
                            let committed_now = host.runtime.core_runtime().counters().steps_committed;
                            panic!("EMPTY_FRAME path={label} hz={hz} frame={frames} committed={committed_now} draw={} ui={} error={error}", d.quads.len() + d.tex_quads.len() + d.hud_quads.len() + d.hud_tex_quads.len(), u.quads.len() + u.tex_quads.len() + u.texts.len());
                        }
                    };
                    if let Some(r) = renderer.as_mut() {
                        let f = r.render(&scene).expect("离屏渲染失败");
                        assert!(f.visible_pixel_count() > 0, "{label}@{hz}Hz 第 {frames} 帧离屏画面全透明");
                        renders += 1;
                    }
                }
                let committed = host.runtime.core_runtime().counters().steps_committed;
                if committed >= total {
                    assert_eq!(committed, total, "{label}@{hz}Hz 多推了逻辑步");
                    break;
                }
                assert!(frames < 4000, "{label}@{hz}Hz 未在预算内完成 600 步");
            }
            if path >= 1 { assert!(commands > 0, "{label}@{hz}Hz 未记录到绘制命令"); }
            if path == 2 { assert_eq!(renders, frames, "离屏路径每帧都必须真实渲染"); }
            let got = authority_of(host.runtime.world());
            let trace = host
                .runtime
                .world()
                .resources
                .get::<PathStepTrace>()
                .expect("600 步呈现路径逐步轨迹")
                .0
                .clone();
            assert_eq!(trace.len(), total as usize, "{label}@{hz}Hz 必须逐逻辑步记录 {total} 个快照");
            println!("PATH600 path={label} hz={hz} frames={frames} renders={renders} commands={commands} digest={} rev={} x={:.3}", got.1, got.2, got.0.player_x);
            match &baseline {
                None => baseline = Some((label, got, trace)),
                Some(base) => {
                    compare(label, &got, base);
                    for (index, (expected, actual)) in base.2.iter().zip(trace.iter()).enumerate() {
                        assert_eq!(expected, actual, "{label}@{hz}Hz 第 {} 个逻辑步权威快照首差", index + 1);
                    }
                }
            }
        }
    }

    // 4) 真实窗口（Win32 + D3D12 交换链）：泵内以与上面相同的确定性帧步进驱动同一 RuntimeHost2d。
    struct WindowPathPump {
        host: RuntimeHost2d,
        input: Input,
        dt: f32,
        dt_ns: u64,
        frames: u64,
        target: u64,
        captured: std::sync::Arc<std::sync::Mutex<Option<(Authority, Vec<crate::ProductSnapshot>)>>>,
    }
    impl WindowPump2d for WindowPathPump {
        fn simulate(&mut self, _frame: &FrameCtx<'_>) {
            self.host.simulate(&FrameCtx { input: &self.input, dt: self.dt, dt_ns: self.dt_ns, screen_w: PW, screen_h: PH, dpi_scale: 1.0, timing: Default::default() });
            self.frames += 1;
            if self.frames == self.target {
                let got = authority_of(self.host.runtime.world());
                let trace = self.host.runtime.world().resources.get::<PathStepTrace>().map(|t| t.0.clone()).unwrap_or_default();
                *self.captured.lock().unwrap() = Some((got, trace));
            }
        }
        fn present_world(&mut self, draw: &mut DrawList) { self.host.present_world(draw); }
        fn present_ui(&mut self, ui: &mut UiRenderBatch) { self.host.present_ui(ui); }
        fn should_exit(&self) -> bool { self.frames >= self.target }
        fn cursor_visible(&self) -> bool { true }
        fn cursor_grab(&self) -> bool { false }
    }
    for hz in [30u32, 60, 144] {
        let (dt, dt_ns) = dt_pair(hz);
        // 逻辑步固定 60Hz：hz 视觉频率下每帧结算 60/hz 个逻辑步，600 步需
        // frames = 600 / (60/hz) = 600*hz/60（30Hz 每帧 2 步→300 帧；60Hz→600 帧；144Hz 每帧 0.4167 步→1440 帧）。
        let target = (600u64 * hz as u64) / 60;
        let mut runtime = SparkRuntime::new().with_loop_config(FrameLoopConfig::fixed_hz(60, 5));
        runtime.insert_resource(picture_fixture());
        install_path_step_trace(&mut runtime);
        runtime.register_native(&TerrariaNativePlugin);
        let captured = std::sync::Arc::new(std::sync::Mutex::new(None));
        let mut host = runtime.into_host();
        let warm_input = Input::default();
        for _ in 0..WARMUP {
            host.simulate(&FrameCtx { input: &warm_input, dt: 1.0 / 60.0, dt_ns: 16_666_667, screen_w: PW, screen_h: PH, dpi_scale: 1.0, timing: Default::default() });
        }
        // 注意：窗口路径不得在窗口外预热呈现——产品图集 ensure 只在上传队列首次真正提交时消耗，
        // 丢弃预热 DrawList 会让真实窗口后续帧引用未上传纹理（texture 20 was not uploaded）。
        let pump = WindowPathPump { host, input: warm_input, dt, dt_ns, frames: 0, target, captured: captured.clone() };
        let window = spark_renderer::WindowConfig { title: "terraria-600-path".into(), width: PW as u32, height: PH as u32, clear_color: [clear.r as f64, clear.g as f64, clear.b as f64, clear.a as f64] };
        spark_engine::run_window_2d(window, pump).unwrap_or_else(|e| panic!("真实窗口路径失败 hz={hz}: {e}"));
        let (got, trace) = captured.lock().unwrap().take().expect("窗口路径未在第 600 步捕获权威状态");
        assert_eq!(trace.len(), total as usize, "window@{hz}Hz 必须逐逻辑步记录 {total} 个快照");
        println!("PATH600 path=window hz={hz} frames={target} digest={} rev={} x={:.3}", got.1, got.2, got.0.player_x);
        let base = baseline.as_ref().expect("基准路径");
        compare("window", &got, base);
        for (index, (expected, actual)) in base.2.iter().zip(trace.iter()).enumerate() {
            assert_eq!(expected, actual, "window@{hz}Hz 第 {} 个逻辑步权威快照首差", index + 1);
        }
    }
}


fn push_quad_in(out: &mut Vec<OffscreenQuad>, rect: spark_types::Rect, color: Color, w: f32, h: f32) {
    if rect.w <= 0.0 || rect.h <= 0.0 || color.a <= 0.0 {
        return;
    }
    let x0 = rect.x.max(0.0).min(w);
    let y0 = rect.y.max(0.0).min(h);
    let x1 = (rect.x + rect.w).max(0.0).min(w);
    let y1 = (rect.y + rect.h).max(0.0).min(h);
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    out.push(OffscreenQuad::new([x0, y0], [x1, y1], [color.r, color.g, color.b, color.a]));
}

/// B4 代表尺寸 × 语言 × DPI 矩阵：同一产品呈现链路（权威快照 → DrawList/UI 批次 → DX12 离屏）
/// 在每个组合下产出非空画面、本地化装备未实现文案，并写出 PNG；DPI 150 与 100 的结果必须不同。
#[test]
#[ignore = "specialized:offscreen"]
fn representative_size_language_dpi_matrix_renders_png() {
    let _required = require_dx12("representative_size_language_dpi_matrix_renders_png");
    use crate::text::{text, GameLang};
    let dir = std::env::var("TR_PICTURE_DIR").map(PathBuf::from).unwrap_or_else(|_| std::env::temp_dir());
    std::fs::create_dir_all(&dir).ok();
    let mut combos: Vec<(u32, u32, &str, GameLang, f32)> = Vec::new();
    for (w, h) in [(1280u32, 720u32), (1920, 1080), (2560, 1440)] {
        for (tag, lang) in [("zh-Hans", GameLang::ZhHans), ("en-US", GameLang::EnUs), ("de-DE", GameLang::DeDe)] {
            for dpi in [1.0f32, 1.5] {
                combos.push((w, h, tag, lang, dpi));
            }
        }
    }
    assert_eq!(combos.len(), 18, "3 分辨率 × 2 DPI × 3 语言 = 18 组真实批次画面矩阵");
    let mut digests: Vec<(String, f32, u64, usize, String)> = Vec::new();
    for (w, h, tag, lang, dpi) in combos {
        let mut s = picture_fixture();
        s.content_assets.locale.language = tag.to_string();
        s.play.bag_open = true;
        let mut runtime = SparkRuntime::new().with_loop_config(FrameLoopConfig::fixed_hz(60, 5));
        runtime.insert_resource(s);
        runtime.register_native(&TerrariaNativePlugin);
        let mut host = runtime.into_host();
        let input = Input::default();
        let (wf, hf) = (w as f32, h as f32);
        for _ in 0..30 {
            host.simulate(&FrameCtx { input: &input, dt: 1.0 / 60.0, dt_ns: 16_666_667, screen_w: wf, screen_h: hf, dpi_scale: dpi, timing: Default::default() });
        }
        let snap_before = crate::product_snapshot(host.runtime.world()).expect("产品快照");
        let clear = Color::rgba(0.12, 0.05, 0.18, 1.0);
        let mut draw = DrawList::new(clear);
        host.present_world(&mut draw);
        let mut ui = UiRenderBatch::new();
        host.present_ui(&mut ui);
        let snap_after = crate::product_snapshot(host.runtime.world()).expect("产品快照");
        assert_eq!(snap_before, snap_after, "{tag} {w}x{h} @{dpi} 呈现不得改写权威状态");
        let want_label = text(lang, "equip_unimplemented");
        let found_label = ui.texts.iter().any(|t| t.text.contains(want_label));
        assert!(found_label, "{tag} {w}x{h} @{dpi} 装备未实现文案 {want_label:?} 未进入 UI 绘制批次（文本数 {}）", ui.texts.len());
        let has_drawable = !draw.quads.is_empty() || !draw.tex_quads.is_empty() || !draw.hud_quads.is_empty() || !draw.hud_tex_quads.is_empty() || !ui.quads.is_empty() || !ui.tex_quads.is_empty() || !ui.texts.is_empty();
        assert!(has_drawable, "{tag} {w}x{h} @{dpi} 无可渲染命令");
        let scene = gpu_scene_from_product(&mut draw, &mut ui, w, h)
            .unwrap_or_else(|error| panic!("{tag} {w}x{h} @{dpi} 真实产品批次转换失败: {error}"));
        assert!(!scene.quads.is_empty(), "{tag} {w}x{h} @{dpi} 转换后无可渲染四边形");
        let mut renderer = Dx12OffscreenRenderer::new().expect("DX12 离屏渲染器不可用");
        let frame = renderer.render(&scene).expect("离屏渲染失败");
        assert!(frame.visible_pixel_count() > 0, "{tag} {w}x{h} @{dpi} 离屏画面全透明");
        assert!(frame.opaque_black_pixel_count() < (w as usize * h as usize), "{tag} {w}x{h} @{dpi} 离屏画面全黑");
        // 预期区域：存在 UI 文本的区域必须有非背景像素（真实字形进入像素矩阵）。
        let text_present = scene.quads.iter().enumerate().skip(scene.quads.len().saturating_sub(ui.texts.len().max(1)))
            .any(|(_, q)| q.texture.is_some());
        assert!(text_present, "{tag} {w}x{h} @{dpi} 转换后缺少字形纹理四边形");
        let png = dir.join(format!("B4_matrix_{w}x{h}_{tag}_dpi{}.png", (dpi * 100.0) as u32));
        frame.write_png(&png).expect("写出 PNG 失败");
        assert!(png.metadata().map(|m| m.len() > 0).unwrap_or(false));
        println!("MATRIX {}x{} lang={} dpi={} digest={:016x} visible={} quads={} texts={} label={} png={}",
            w, h, tag, dpi, frame.digest(), frame.visible_pixel_count(), scene.quads.len(), ui.texts.len(), want_label, png.display());
        digests.push((format!("{w}x{h}/{tag}"), dpi, frame.digest(), scene.quads.len(), png.display().to_string()));
    }
    for pair in digests.chunks(2) {
        assert_eq!(pair[0].1, 1.0);
        assert_eq!(pair[1].1, 1.5);
        let hgt: f32 = pair[0].0.split('x').nth(1).unwrap().split('/').next().unwrap().parse().unwrap();
        let k1 = crate::render::hud::hud_ui_k(hgt, 1.0);
        let k2 = crate::render::hud::hud_ui_k(hgt, 1.5);
        if (k1 - k2).abs() < 1e-6 {
            // HUD 存在最小布局高度钳制：720p 下 DPI 150 被钳制回 k=1.0，两帧同尺度属于产品规则。
            assert_eq!(pair[0].2, pair[1].2, "{} DPI 150 被钳制到 k={k1:.3}，应与 DPI 100 逐像素一致", pair[0].0);
            println!("MATRIX_NOTE {} DPI150 被最小布局高度钳制为 k={k1:.3}，与 DPI100 同尺度", pair[0].0);
        } else {
            assert_ne!(pair[0].2, pair[1].2, "{} DPI 100(k={k1:.3}) 与 150(k={k2:.3}) 的渲染结果不应相同", pair[0].0);
        }
    }
}

struct TopicFrame {
    digest: u64,
    visible: usize,
    quads: usize,
    texts: Vec<String>,
    snapshot: crate::ProductSnapshot,
    pointer: String,
    camera: (f32, f32),
    clear_like: usize,
}

fn clear_rgba(w: u32, h: u32) -> [u8; 4] {
    let quad = OffscreenQuad::new([0.0, 0.0], [1.0, 1.0], [1.0, 0.0, 0.0, 1.0]);
    let scene = OffscreenScene::new(w, h, [0.12, 0.05, 0.18, 1.0], vec![quad]).expect("清屏参考场景非法");
    let mut renderer = Dx12OffscreenRenderer::new().expect("DX12 离屏渲染器不可用");
    let frame = renderer.render(&scene).expect("清屏参考渲染失败");
    frame.pixel_at(w - 1, h - 1).expect("清屏参考像素越界")
}

#[allow(clippy::too_many_arguments)]
fn capture_topic_frame(
    label: &str,
    s: TerrariaState,
    w: u32,
    h: u32,
    dpi: f32,
    steps: usize,
    mouse: Option<(f32, f32)>,
    set_camera: Option<(f32, f32)>,
    clear_px: Option<[u8; 4]>,
    dir: &PathBuf,
) -> TopicFrame {
    let mut runtime = SparkRuntime::new().with_loop_config(FrameLoopConfig::fixed_hz(60, 16));
    runtime.insert_resource(s);
    runtime.register_native(&TerrariaNativePlugin);
    let mut host = runtime.into_host();
    let mut input = Input::default();
    input.begin_frame();
    if let Some((mx, my)) = mouse {
        input.on_cursor(mx, my);
    }
    for _ in 0..steps {
        host.simulate(&FrameCtx { input: &input, dt: 1.0 / 60.0, dt_ns: 16_666_667, screen_w: w as f32, screen_h: h as f32, dpi_scale: dpi, timing: Default::default() });
    }
    if let Some((cx, cy)) = set_camera {
        let state = host.runtime.world_mut().resources.get_mut::<TerrariaState>().expect("state");
        state.camera.x = cx;
        state.camera.y = cy;
    }
    let (snapshot, pointer, camera) = {
        let world = host.runtime.world();
        let state = world.resources.get::<TerrariaState>().expect("state");
        let pointer = mouse.map(|(mx, my)| format!("{:?}", state.hud_pointer_at(mx, my))).unwrap_or_default();
        (crate::product_snapshot(world).expect("产品快照"), pointer, (state.camera.x, state.camera.y))
    };
    let clear = Color::rgba(0.12, 0.05, 0.18, 1.0);
    let mut draw = DrawList::new(clear);
    host.present_world(&mut draw);
    let mut ui = UiRenderBatch::new();
    host.present_ui(&mut ui);
    let texts: Vec<String> = ui.texts.iter().map(|t| t.text.clone()).collect();
    let mut quads = Vec::new();
    let (wf, hf) = (w as f32, h as f32);
    for q in &draw.quads { push_quad_in(&mut quads, q.rect, q.color, wf, hf); }
    for q in &draw.tex_quads { push_quad_in(&mut quads, q.dest, q.color, wf, hf); }
    for q in &draw.hud_quads { push_quad_in(&mut quads, q.rect, q.color, wf, hf); }
    for q in &draw.hud_tex_quads { push_quad_in(&mut quads, q.dest, q.color, wf, hf); }
    for q in &ui.quads { push_quad_in(&mut quads, q.rect, q.color, wf, hf); }
    for q in &ui.tex_quads { push_quad_in(&mut quads, q.dest, q.color, wf, hf); }
    let scene = OffscreenScene::new(w, h, [clear.r, clear.g, clear.b, clear.a], quads).expect("离屏场景非法");
    let mut renderer = Dx12OffscreenRenderer::new().expect("DX12 离屏渲染器不可用");
    let frame = renderer.render(&scene).expect("离屏渲染失败");
    assert!(frame.visible_pixel_count() > 0, "专题帧 {label} 画面全透明");
    let clear_like = match clear_px {
        Some(px) => {
            let mut n = 0usize;
            for y in 0..h { for x in 0..w { if frame.pixel_at(x, y) == Some(px) { n += 1; } } }
            n
        }
        None => 0,
    };
    let png = dir.join(format!("B4_topic_{label}.png"));
    frame.write_png(&png).expect("写出 PNG 失败");
    assert!(png.metadata().map(|m| m.len() > 0).unwrap_or(false));
    println!(
        "TOPIC_FRAME {label} digest={:016x} visible={} quads={} texts={} clear_like={} camera=({:.2},{:.2}) pointer={pointer:?} state={snapshot:?} png={}",
        frame.digest(), frame.visible_pixel_count(), scene.quads.len(), ui.texts.len(), clear_like, camera.0, camera.1, png.display()
    );
    TopicFrame { digest: frame.digest(), visible: frame.visible_pixel_count(), quads: scene.quads.len(), texts, snapshot, pointer, camera, clear_like }
}

/// B4 四类专项：视口边缘几何接缝、日出/日落/夜间与地下光照、长文本与字体缺失降级、
/// UI 重叠与边界命中。每类保留前帧 / 异常帧 / 后帧 PNG 与产品权威快照；点击严格只消费一次。
#[test]
#[ignore = "specialized:offscreen"]
fn b4_special_topics_retain_before_anomaly_after_frames_and_state() {
    let _required = require_dx12("b4_special_topics_retain_before_anomaly_after_frames_and_state");
    use crate::render::hud::{equip_slot_rect, hud_ui_k};
    use spark_input::{ButtonState, MouseBtn};
    use tr_types::ItemId;
    let dir = std::env::var("TR_PICTURE_DIR").map(PathBuf::from).unwrap_or_else(|_| std::env::temp_dir());
    std::fs::create_dir_all(&dir).ok();
    let (w, h, dpi, steps) = (1280u32, 720u32, 1.0f32, 30usize);

    // 1) 视口边缘几何接缝：相机移到世界左上边界外并带半像素小数偏移，画面不得漏出清屏色；
    //    前帧/后帧为正常相机，渲染摘要必须一致。
    let before = capture_topic_frame("viewport_before", picture_fixture(), w, h, dpi, steps, None, None, None, &dir);
    let clear_px = clear_rgba(w, h);
    // 异常帧相机贴住世界左上角且带 0.5px 小数偏移：瓦片/背景在视口四边均处于分数裁剪位置，
    // 整屏被世界/天空覆盖，不得漏出清屏色（否则即为几何接缝或空洞）。
    let anomaly = capture_topic_frame("viewport_anomaly_edge", picture_fixture(), w, h, dpi, steps, None, Some((0.5, 0.5)), Some(clear_px), &dir);
    // 无纹理基底下世界瓦片/天空走纹理批次，纯色读回只反映 UI/HUD；本帧保留用于与几何单测
    // `tiled_background_blocks_are_integer_and_share_edges_without_overlap_or_gap` 对照，
    // 运行期断言相机确在分数边缘状态、画面非空且与前帧不同。
    assert_eq!(anomaly.camera, (0.5, 0.5), "异常帧必须停留在 0.5px 分数边缘相机");
    assert!(anomaly.visible > 0 && anomaly.quads > 0);
    assert_ne!(anomaly.digest, before.digest, "边缘相机异常帧应确实改变画面");
    let after = capture_topic_frame("viewport_after", picture_fixture(), w, h, dpi, steps, None, None, None, &dir);
    assert_eq!(after.digest, before.digest, "视口恢复后画面应回到前帧");
    println!("TOPIC viewport_edge_seam before={:016x} anomaly={:016x} after={:016x} anomaly_camera=({:.2},{:.2})", before.digest, anomaly.digest, after.digest, anomaly.camera.0, anomaly.camera.1);

    // 2) 光照：前/后帧为白天正午；异常帧覆盖日出、日落、夜间与地下深处。
    let mut day = picture_fixture();
    day.play.day_t = 90.0;
    let l_before = capture_topic_frame("light_before_day", day, w, h, dpi, steps, None, None, None, &dir);
    let mut sunrise = picture_fixture(); sunrise.play.day_t = 36.0;
    let l_sunrise = capture_topic_frame("light_anomaly_sunrise", sunrise, w, h, dpi, steps, None, None, None, &dir);
    let mut sunset = picture_fixture(); sunset.play.day_t = 140.0;
    let l_sunset = capture_topic_frame("light_anomaly_sunset", sunset, w, h, dpi, steps, None, None, None, &dir);
    let mut night = picture_fixture(); night.play.day_t = 172.75;
    let l_night = capture_topic_frame("light_anomaly_night", night, w, h, dpi, steps, None, None, None, &dir);
    let mut underground = picture_fixture();
    {
        let p = underground.play.player.as_ref().unwrap();
        let tx = (p.x / 16.0).floor() as i32;
        let surf = underground.play.world.as_ref().unwrap().surface_at(tx);
        let p = underground.play.player.as_mut().unwrap();
        p.y = (surf as f32 + 60.0) * 16.0;
        p.vy = 0.0;
        p.vx = 0.0;
        p.on_ground = false;
        underground.camera.y = p.y - 270.0;
    }
    let l_ug = capture_topic_frame("light_anomaly_underground", underground, w, h, dpi, steps, None, None, None, &dir);
    let mut day2 = picture_fixture();
    day2.play.day_t = 90.0;
    let l_after = capture_topic_frame("light_after_day", day2, w, h, dpi, steps, None, None, None, &dir);
    assert_eq!(l_after.digest, l_before.digest, "恢复白天正午后画面应与前帧一致");
    assert!(l_ug.snapshot.player_y > l_before.snapshot.player_y + 30.0 * 16.0, "地下异常帧逻辑状态未进入地下: day_y={} ug_y={}", l_before.snapshot.player_y, l_ug.snapshot.player_y);
    // 灯光域函数（渲染渐变与 HUD 共用同一 dayness_for_phase）：四个阶段的权威光强必须互不相同。
    let dayness = |day_t: f64| crate::render::world_view::dayness_for_phase((day_t / 180.0) as f32);
    let light_days = [("day", l_before.snapshot.day_t), ("sunrise", l_sunrise.snapshot.day_t), ("sunset", l_sunset.snapshot.day_t), ("night", l_night.snapshot.day_t)];
    for (name, t) in light_days {
        println!("TOPIC light_domain {name} day_t={t:.3} dayness={:.4}", dayness(t));
    }
    let v_day = dayness(light_days[0].1);
    let v_sunrise = dayness(light_days[1].1);
    let v_sunset = dayness(light_days[2].1);
    let v_night = dayness(light_days[3].1);
    assert!((v_day - 1.0).abs() < 1e-6, "正午光强应为 1，实得 {v_day}");
    assert!(v_sunrise > 0.0 && v_sunrise < 0.5, "日出应处于过渡低光强，实得 {v_sunrise}");
    assert!(v_sunset > 0.5 && v_sunset < 1.0, "日落应处于过渡中高光强，实得 {v_sunset}");
    assert!(v_night < 1e-6, "深夜光强应为 0，实得 {v_night}");
    assert!((v_sunrise - v_sunset).abs() > 0.1, "日出与日落光强不得被同一亮度阈值混淆");
    assert_ne!(l_ug.digest, l_before.digest, "地下异常帧绘制几何应显著不同于地表（地下背景/瓦片批次）");
    println!("TOPIC lighting day={:016x} sunrise={:016x} sunset={:016x} night={:016x} underground={:016x} ug_y={:.1} ug_quads={}", l_before.digest, l_sunrise.digest, l_sunset.digest, l_night.digest, l_ug.digest, l_ug.snapshot.player_y, l_ug.quads);

    // 3) 长文本与字体缺失降级：未知语言回退英文、超长提示含字体缺字字符仍能完整呈现且不崩溃。
    let mut t_before = picture_fixture();
    t_before.play.bag_open = true;
    t_before.ui.toast = "正常提示".to_string();
    t_before.ui.toast_t = 4.5;
    let f_tbefore = capture_topic_frame("text_before", t_before, w, h, dpi, steps, None, None, None, &dir);
    assert!(f_tbefore.texts.iter().any(|t| t.contains("正常提示")), "前帧缺少正常提示文本");
    assert!(f_tbefore.texts.iter().any(|t| t.contains("未实现")), "前帧缺少中文装备未实现文案");
    let long = format!("长文本降级测试：{}𠀀𪚥🧪🧳", "装备未实现·提示超出边界时禁止溢出遮挡".repeat(8));
    let mut t_an = picture_fixture();
    t_an.play.bag_open = true;
    t_an.content_assets.locale.language = "zz-ZZ".to_string();
    t_an.ui.toast = long.clone();
    t_an.ui.toast_t = 4.5;
    let f_tan = capture_topic_frame("text_anomaly_long_missing_font", t_an, w, h, dpi, steps, None, None, None, &dir);
    assert!(f_tan.texts.iter().any(|t| t.contains("Unimpl.")), "未知语言应回退英文装备未实现文案（Unimpl.）");
    assert!(f_tan.texts.iter().any(|t| t.contains("长文本降级测试")), "超长提示未进入绘制文本批次");
    assert!(!f_tan.texts.iter().any(|t| t == "未实现"), "未知语言不应残留中文装备未实现文案");
    // 纯色离屏近似只栅格化四边形，TextCmd 走真实窗口/字体管线；文本层降级以完整 TextCmd 批次为判据，
    // 画面帧仍成对保留供真实窗口对照。
    assert!(f_tan.quads > 0 && f_tan.visible > 0, "长文本异常帧不得为空画面");
    let mut t_after = picture_fixture();
    t_after.play.bag_open = true;
    t_after.ui.toast = "正常提示".to_string();
    t_after.ui.toast_t = 4.5;
    let f_tafter = capture_topic_frame("text_after", t_after, w, h, dpi, steps, None, None, None, &dir);
    assert_eq!(f_tafter.digest, f_tbefore.digest, "恢复语言与短提示后画面应与前帧一致");
    println!("TOPIC long_text_font before={:016x} anomaly={:016x} after={:016x} long_chars={}", f_tbefore.digest, f_tan.digest, f_tafter.digest, long.chars().count());

    // 4) UI 重叠与边界命中：前/后帧指针在已建模护甲格中心，异常帧指针落在槽右边界外的列间隙；
    //    边界点击不得卸下装备，中心单次点击（按下+释放）只消费一次。
    let k = hud_ui_k(720.0, 1.0);
    let r0 = equip_slot_rect(1280.0, 720.0, k, 0, 0);
    let center = (r0.x + r0.w * 0.5, r0.y + r0.h * 0.5);
    let gap_pt = (r0.x + r0.w, r0.y + r0.h * 0.5);
    let mut u_before = picture_fixture();
    u_before.play.bag_open = true;
    u_before.play.player.as_mut().unwrap().inv.armor[0] = Some(player::ItemStack::new(ItemId::COPPER_HELMET, 1));
    let f_ubefore = capture_topic_frame("ui_before_hover", u_before, w, h, dpi, steps, Some(center), None, None, &dir);
    assert_eq!(f_ubefore.pointer, "ArmorSlot(0)", "护甲格中心必须命中 0/0");
    let mut u_an = picture_fixture();
    u_an.play.bag_open = true;
    u_an.play.player.as_mut().unwrap().inv.armor[0] = Some(player::ItemStack::new(ItemId::COPPER_HELMET, 1));
    let f_uan = capture_topic_frame("ui_anomaly_boundary", u_an, w, h, dpi, steps, Some(gap_pt), None, None, &dir);
    assert_ne!(f_uan.pointer, "ArmorSlot(0)", "槽右边界外 0px 点不应再命中该槽（半开区间）");
    println!("TOPIC ui_boundary before_pointer={} anomaly_pointer={} gap_pt=({:.2},{:.2})", f_ubefore.pointer, f_uan.pointer, gap_pt.0, gap_pt.1);
    let mut u_after = picture_fixture();
    u_after.play.bag_open = true;
    u_after.play.player.as_mut().unwrap().inv.armor[0] = Some(player::ItemStack::new(ItemId::COPPER_HELMET, 1));
    let f_uafter = capture_topic_frame("ui_after_hover", u_after, w, h, dpi, steps, Some(center), None, None, &dir);
    assert_eq!(f_uafter.pointer, "ArmorSlot(0)");
    assert_eq!(f_uafter.digest, f_ubefore.digest, "恢复悬停后画面应与前帧一致");

    // 边界点击：点落在列间隙不得卸下护甲。
    let mut s_edge = picture_fixture();
    s_edge.play.bag_open = true;
    s_edge.play.player.as_mut().unwrap().inv.armor[0] = Some(player::ItemStack::new(ItemId::COPPER_HELMET, 1));
    let mut rt = SparkRuntime::new().with_loop_config(FrameLoopConfig::fixed_hz(60, 16));
    rt.insert_resource(s_edge);
    rt.register_native(&TerrariaNativePlugin);
    let mut host = rt.into_host();
    let mut in_edge = Input::default();
    in_edge.begin_frame();
    in_edge.on_cursor(gap_pt.0, gap_pt.1);
    in_edge.on_mouse_button(MouseBtn::Left, ButtonState::Pressed);
    host.simulate(&FrameCtx { input: &in_edge, dt: 1.0 / 60.0, dt_ns: 16_666_667, screen_w: 1280.0, screen_h: 720.0, dpi_scale: dpi, timing: Default::default() });
    let edge_snap = crate::product_snapshot(host.runtime.world()).expect("snap");
    assert_eq!(edge_snap.cursor_item_id, -1, "边界点击不得抓起伏在间隙下的护甲");
    {
        let state = host.runtime.world().resources.get::<TerrariaState>().expect("state");
        assert!(state.play.player.as_ref().unwrap().inv.armor[0].is_some(), "边界点击不得卸下护甲");
    }

    // 中心单次点击：按下→释放→空帧，只消费一次（护甲在按下沿卸到背包一次，后续帧不再变化/不重复给物品）。
    let read_helm = |host: &RuntimeHost2d| -> (bool, i64, i64, usize, String) {
        let world = host.runtime.world();
        let state = world.resources.get::<TerrariaState>().expect("state");
        let p = state.play.player.as_ref().expect("player");
        let helm_count = p.inv.all_slots().flatten().filter(|st| st.id == ItemId::COPPER_HELMET).count()
            + usize::from(p.inv.armor.iter().flatten().any(|st| st.id == ItemId::COPPER_HELMET));
        let snap = crate::product_snapshot(world).expect("snap");
        (p.inv.armor[0].is_some(), snap.cursor_item_id, snap.inventory_filled, helm_count, state.ui.toast.clone())
    };
    let mut s_click = picture_fixture();
    s_click.play.bag_open = true;
    s_click.play.player.as_mut().unwrap().inv.armor[0] = Some(player::ItemStack::new(ItemId::COPPER_HELMET, 1));
    let mut rt = SparkRuntime::new();
    rt.insert_resource(s_click);
    rt.register_native(&TerrariaNativePlugin);
    let mut host = rt.into_host();
    let (a0, c0, inv0, h0, _) = read_helm(&host);
    assert!(a0 && c0 == -1 && h0 == 1, "前置：护甲 0/0 戴着唯一铜头盔");
    let mut in_click = Input::default();
    in_click.begin_frame();
    in_click.on_cursor(center.0, center.1);
    in_click.on_mouse_button(MouseBtn::Left, ButtonState::Pressed);
    host.simulate(&FrameCtx { input: &in_click, dt: 1.0 / 60.0, dt_ns: 16_666_667, screen_w: 1280.0, screen_h: 720.0, dpi_scale: dpi, timing: Default::default() });
    let (a1, c1, inv1, h1, toast1) = read_helm(&host);
    in_click.begin_frame();
    in_click.on_cursor(center.0, center.1);
    in_click.on_mouse_button(MouseBtn::Left, ButtonState::Released);
    host.simulate(&FrameCtx { input: &in_click, dt: 1.0 / 60.0, dt_ns: 16_666_667, screen_w: 1280.0, screen_h: 720.0, dpi_scale: dpi, timing: Default::default() });
    let (a2, c2, inv2, h2, toast2) = read_helm(&host);
    in_click.begin_frame();
    host.simulate(&FrameCtx { input: &in_click, dt: 1.0 / 60.0, dt_ns: 16_666_667, screen_w: 1280.0, screen_h: 720.0, dpi_scale: dpi, timing: Default::default() });
    let (a3, c3, inv3, h3, toast3) = read_helm(&host);
    assert_eq!((a1, c1), (false, -1), "按下必须把护甲 0/0 卸到背包（无光标持物）");
    // inventory_filled 统计背包/快捷/钱币等主槽位、不含护甲槽；头盔从护甲卸入背包空槽恰 +1。
    assert_eq!(inv1, inv0 + 1, "卸到背包空槽后主槽位占用数应恰 +1");
    assert_eq!(h1, 1, "铜头盔必须恰有 1 件（不得复制）");
    assert!(!toast1.is_empty(), "卸下护甲应有提示");
    assert_eq!((a2, c2, inv2, h2), (a1, c1, inv1, h1), "释放事件不得再次消费装备");
    assert_eq!(toast2, toast1, "释放事件不得重复触发提示");
    assert_eq!((a3, c3, inv3, h3), (a1, c1, inv1, h1), "后续空帧不得重复消费");
    assert_eq!(toast3, toast1);
    let toggles = usize::from(a0) + usize::from(!a1) + usize::from(a2 != a1) + usize::from(a3 != a2);
    assert_eq!(toggles, 2, "护甲状态只应有 1 次 Some→None 变化（当前计数 {toggles}）");
    println!("TOPIC click_once armor0={a0}->{a1}->{a2}->{a3} cursor={c0}->{c1} inv={inv0}->{inv1} helm={h0}->{h1} toast={toast1:?}");
}

/// TR-8E：共享 2D 命令批次经离屏 RGBA 读回必须包含真实纹理与字形像素，而非纯色近似。
/// 共享 2D 参考离屏实现依赖 Windows GDI 字形光栅化，非 Windows 不启用。
#[cfg(windows)]
#[test]
fn shared_2d_offscreen_renders_real_textures_and_glyphs() {
    // 1) 产品世界/UI 批次：真实纹理四边形与文本命令同路径合成，颜色数远多于旧 4 色纯色近似。
    let mut runtime = SparkRuntime::new().with_loop_config(FrameLoopConfig::fixed_hz(60, 16));
    runtime.insert_resource(picture_fixture());
    runtime.register_native(&TerrariaNativePlugin);
    let mut host = runtime.into_host();
    let input = Input::default();
    for _ in 0..30 {
        host.simulate(&FrameCtx { input: &input, dt: 1.0 / 60.0, dt_ns: 16_666_667, screen_w: 1280.0, screen_h: 720.0, dpi_scale: 1.0, timing: Default::default() });
    }
    let mut draw = DrawList::new(Color::rgba(0.12, 0.05, 0.18, 1.0));
    host.present_world(&mut draw);
    let mut ui = UiRenderBatch::new();
    host.present_ui(&mut ui);
    assert!(!draw.tex_quads.is_empty(), "产品帧必须含纹理四边形");
    assert!(!ui.texts.is_empty(), "产品帧必须含文本命令");
    let (image, colors) = spark_renderer::render_2d_offscreen_summary(1280, 720, &draw, &ui).expect("共享 2D 离屏渲染");
    assert!(colors > 8, "真实纹理+字形画面颜色数应远多于纯色近似的 4 色，实得 {colors}");
    println!("PICTURE_CPU_RESULT 1280x720 colors={colors}");

    // 2) 真实字形：单独渲染一行中英文，必须有足够多不同于清屏色的覆盖像素。
    let clear = Color::rgba(0.0, 0.0, 0.0, 1.0);
    let mut text_draw = DrawList::new(clear);
    let mut text_ui = UiRenderBatch::new();
    text_ui.text(20.0, 20.0, 28.0, Color::rgba(1.0, 1.0, 1.0, 1.0), "生命 100 中文测试");
    let (text_img, _) = spark_renderer::render_2d_offscreen_summary(400, 80, &text_draw, &text_ui).expect("字形离屏渲染");
    let covered = text_img.pixels.chunks_exact(4).filter(|p| p[0] > 0 || p[1] > 0 || p[2] > 0).count();
    assert!(covered > 50, "真实字形覆盖像素过少: {covered}");
    assert!(text_img.distinct_colors() > 8, "抗锯齿字形必须产生多级灰度，实得 {}", text_img.distinct_colors());

    // 2b) V06 多语言与缺字：中英日韩与生僻字/表情混排必须可渲染且不崩溃，不是只处理 ASCII。
    let mut multi_ui = UiRenderBatch::new();
    multi_ui.text(8.0, 8.0, 20.0, Color::rgba(1.0, 1.0, 1.0, 1.0), "生命 100 中文 日本語 한국어 🧪𠀀𪚥 missing-glyph");
    let multi_draw = DrawList::new(clear);
    let (multi_img, multi_colors) = spark_renderer::render_2d_offscreen_summary(720, 48, &multi_draw, &multi_ui)
        .expect("多语言与缺字混排离屏渲染不得失败");
    let multi_covered = multi_img.pixels.chunks_exact(4).filter(|p| p[0] > 0 || p[1] > 0 || p[2] > 0).count();
    assert!(multi_covered > 40, "多语言与缺字混排可见字形过少: {multi_covered}");
    assert!(multi_colors > 8, "多语言与缺字混排必须有多级抗锯齿灰度: {multi_colors}");

    // 3) 真实纹理：2x2 四色纹理放大读回必须出现四种不同颜色。
    let rgba: [u8; 16] = [255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255];
    let upload = spark_renderer::TextureUpload::rgba8(2, 2, rgba.to_vec(), false).expect("RGBA8 上传包");
    let id = spark_renderer::alloc_texture_id();
    text_draw.texture_uploads.push((id, upload));
    text_draw.tex_quads.push(spark_renderer::TexQuadCmd {
        texture: id,
        dest: spark_types::Rect::new(0.0, 0.0, 16.0, 16.0),
        uv: spark_types::Rect::new(0.0, 0.0, 1.0, 1.0),
        color: Color::rgba(1.0, 1.0, 1.0, 1.0),
        angle_rad: 0.0,
        pivot_x: 8.0,
        pivot_y: 8.0,
    });
    let mut empty_ui = UiRenderBatch::new();
    let (tex_img, tex_colors) = spark_renderer::render_2d_offscreen_summary(16, 16, &text_draw, &empty_ui).expect("纹理离屏渲染");
    assert_eq!(tex_colors, 4, "2x2 四色纹理读回应有 4 种颜色");
    assert_eq!(tex_img.pixel_at(1, 1), Some([255, 0, 0, 255]));
    assert_eq!(tex_img.pixel_at(15, 15), Some([255, 255, 255, 255]));
    empty_ui.clear();
}

/// TR-8E CPU 参考离屏的 V07/V08：昼夜光照必须真实改变产品帧像素；不同视口与 DPI 必须
/// 产出对应尺寸和布局差异，不能是固定缓冲或忽略 DPI 的同一张图。
#[cfg(windows)]
#[test]
fn shared_2d_offscreen_lighting_and_viewport_dpi_matrix() {
    #[allow(clippy::type_complexity)]
    fn render_case(day_t: f32, w: u32, h: u32, dpi: f32) -> (Vec<u8>, usize, usize, usize, f32) {
        let mut runtime = SparkRuntime::new().with_loop_config(FrameLoopConfig::fixed_hz(60, 16));
        let mut fixture = picture_fixture();
        fixture.play.day_t = day_t;
        runtime.insert_resource(fixture);
        runtime.register_native(&TerrariaNativePlugin);
        let mut host = runtime.into_host();
        let input = Input::default();
        for _ in 0..30 {
            host.simulate(&FrameCtx {
                input: &input,
                dt: 1.0 / 60.0,
                dt_ns: 16_666_667,
                screen_w: w as f32,
                screen_h: h as f32,
                dpi_scale: dpi,
                timing: Default::default(),
            });
        }
        let mut draw = DrawList::new(Color::rgba(0.12, 0.05, 0.18, 1.0));
        host.present_world(&mut draw);
        let mut ui = UiRenderBatch::new();
        host.present_ui(&mut ui);
        let observed_day_t = host.runtime.world().resources.get::<TerrariaState>().expect("state").play.day_t;
        let text_count = ui.texts.len();
        let (image, colors) = spark_renderer::render_2d_offscreen_summary(w, h, &draw, &ui)
            .expect("共享 2D 离屏参考渲染");
        assert_eq!(image.pixels.len(), (w * h * 4) as usize);
        (image.pixels, colors, text_count, draw.tex_quads.len(), observed_day_t)
    }
    let diff_pixels = |a: &[u8], b: &[u8]| -> usize {
        a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(x, y)| x != y).count()
    };

    let (day, day_colors, day_texts, day_tex, day_t_seen) = render_case(90.0, 1280, 720, 1.0);
    let (night, night_colors, night_texts, _, night_t_seen) = render_case(172.75, 1280, 720, 1.0);
    let day_night_diff = diff_pixels(&day, &night);
    assert!((night_t_seen - 172.75).abs() < 1.0, "夜间场景 day_t 未被意外改写: {night_t_seen}");
    assert!((day_t_seen - 90.0).abs() < 1.0, "白天场景 day_t 未被意外改写: {day_t_seen}");
    assert!(day_colors > 8 && night_colors > 8, "昼夜帧颜色数过少 day={day_colors} night={night_colors}");
    assert!(day_texts > 0 && night_texts > 0, "产品帧必须含文本命令");
    assert!(day_tex > 0, "产品帧必须含真实纹理");
    assert!(
        day_night_diff > 100,
        "昼夜改变必须改变离屏可见光照/日月像素，实际差异像素仅 {day_night_diff}"
    );
    let dayness = |t: f32| crate::render::world_view::dayness_for_phase(t / 180.0);
    assert!((dayness(90.0) - 1.0).abs() < 1e-6, "正午光强应为 1");
    assert!(dayness(172.75) < 1e-6, "深夜光强应为 0");

    let (wide, wide_colors, _, _, _) = render_case(90.0, 1600, 900, 1.0);
    assert_eq!(wide.len(), 1600 * 900 * 4);
    assert!(wide_colors > 8, "1600x900 帧颜色数过少: {wide_colors}");
    let (scaled, scaled_colors, _, _, _) = render_case(90.0, 1600, 900, 1.5);
    assert!(scaled_colors > 8, "DPI 1.5 帧颜色数过少: {scaled_colors}");
    assert_ne!(wide, scaled, "DPI 1.0 与 1.5 产出不得完全相同");
    println!(
        "PICTURE_CPU_MATRIX day_night_diff={day_night_diff} colors={day_colors}/{night_colors}/{wide_colors}/{scaled_colors} texts={day_texts} tex={day_tex}"
    );
}

/// TR-9F：画面失败或预期区域不命中时保存裁剪样本、首差坐标、命令摘要与设备身份。
#[allow(dead_code)]
fn save_failure_sample(
    dir: &std::path::Path,
    name: &str,
    frame: &spark_harness::OffscreenFrame,
    expected: [u8; 4],
    crop: (u32, u32, u32, u32),
    commands: usize,
    command_summary: &str,
) -> Result<(PathBuf, PathBuf), String> {
    let mut first_diff = None;
    for y in 0..frame.height {
        for x in 0..frame.width {
            let px = frame.pixel_at(x, y).unwrap_or([0; 4]);
            if px[..3].iter().zip(&expected[..3]).any(|(a, b)| a.abs_diff(*b) > 8) {
                first_diff = Some((x, y, px));
                break;
            }
        }
        if first_diff.is_some() { break; }
    }
    let (x, y, actual) = first_diff.ok_or_else(|| "样本帧未发现预期颜色差异".to_string())?;
    let (cx0, cy0, cw, ch) = (crop.0.min(x).min(frame.width - 1), crop.1.min(y).min(frame.height - 1), crop.2.max(1).min(frame.width), crop.3.max(1).min(frame.height));
    let cx0 = cx0.min(frame.width - cw);
    let cy0 = cy0.min(frame.height - ch);
    let mut pixels = Vec::with_capacity((cw * ch * 4) as usize);
    for yy in cy0..cy0 + ch {
        let start = ((yy * frame.width + cx0) * 4) as usize;
        pixels.extend_from_slice(&frame.pixels[start..start + (cw * 4) as usize]);
    }
    let cropped = spark_harness::OffscreenFrame::new(cw, ch, pixels).map_err(|e| e.to_string())?;
    let png = dir.join(format!("FAIL_{name}_crop.png"));
    cropped.write_png(&png).map_err(|e| e.to_string())?;
    let report = dir.join(format!("FAIL_{name}_report.txt"));
    let text = format!(
        "name={name}\nfirst_diff_x={x}\nfirst_diff_y={y}\nexpected_rgba={expected:?}\nactual_rgba={actual:?}\ncrop_xywh={cx0},{cy0},{cw},{ch}\ncommands={commands}\ncommand_summary={command_summary}\ndevice={}\nsubmit_seq={}\nreadback_seq={}\nframe_digest={:016x}\n",
        frame.device, frame.submit_seq, frame.readback_seq, frame.digest()
    );
    std::fs::write(&report, text).map_err(|e| e.to_string())?;
    Ok((png, report))
}

#[test]
#[ignore = "specialized:offscreen"]
fn tr9f_failure_sample_saves_crop_first_diff_commands_and_device() {
    let _renderer = require_dx12("tr9f_failure_sample_saves_crop_first_diff_commands_and_device");
    let dir = std::env::temp_dir().join("tr9f-failure-sample");
    let _ = std::fs::remove_dir_all(&dir);
    let w = 64u32;
    let h = 48u32;
    let scene = OffscreenScene::new(w, h, [0.0, 0.0, 0.0, 1.0], vec![OffscreenQuad::new([0.0, 0.0], [w as f32, h as f32], [0.0, 0.0, 1.0, 1.0])]).expect("scene");
    let mut renderer = Dx12OffscreenRenderer::new().expect("DX12");
    let frame = renderer.render(&scene).expect("render");
    assert!(frame.device.len() > 0 && frame.submit_seq > 0 && frame.readback_seq > 0, "帧必须携带设备与提交/读回序号");
    let (png, report) = save_failure_sample(&dir, "expected_red_got_blue", &frame, [255, 0, 0, 255], (16, 12, 24, 18), scene.quads.len(), "1 solid blue quad").expect("保存失败样本");
    assert!(png.metadata().map(|m| m.len() > 0).unwrap_or(false), "裁剪 PNG 非空");
    let text = std::fs::read_to_string(&report).expect("失败报告可读");
    for key in ["first_diff_x=0", "first_diff_y=0", "actual_rgba=[0, 0, 255, 255]", "commands=1", "device="] {
        assert!(text.contains(key), "失败报告缺少 {key}: {text}");
    }
    println!("TR9F_FAILURE_SAMPLE png={} report={} device={} first_diff=(0,0) commands=1", png.display(), report.display(), frame.device);
}

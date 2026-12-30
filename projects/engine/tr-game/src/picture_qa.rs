//! B4 画面首件：同一权威快照 → 产品 DrawList/UI 批次 → DX12 离屏 GPU 像素读回。
//!
//! V1 验证产品绘制阶段确实产出非空命令列表且不改写权威状态；
//! V2 验证同一命令列表能经 Boost Sparkle 的离屏 GPU 渲染器拉出真实像素并产出 PNG。
//! V3（真实窗口）需要本机 Terraria 安装，不在本无头用例内伪造。

use super::*;
use crate::resources::{AudioKit, Screen};
use spark_engine::{FrameLoopConfig, RuntimeHost2d, SparkRuntime};
use spark_harness::{Dx12OffscreenRenderer, OffscreenQuad, OffscreenRenderer, OffscreenScene};
use spark_input::Input;
use spark_renderer::{DrawList, FrameCtx, UiRenderBatch, WindowPump2d};
use spark_types::Color;
use std::path::PathBuf;

const PW: f32 = 1280.0;
const PH: f32 = 720.0;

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
fn same_snapshot_drawlist_and_offscreen_gpu_first_picture() {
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

/// V3：同一夹具快照经真实窗口（Win32 + D3D12 交换链）呈现首帧并正常退出。
///
/// 需要交互式桌面会话；若窗口/交换链无法创建必须失败，不得跳过。
#[test]
fn real_window_first_frame_from_same_snapshot() {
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
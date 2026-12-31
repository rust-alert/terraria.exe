// In-crate test only, no window, GPU, user data, CLI or install. No alternative loop.
use super::*;
use crate::resources::{AudioKit, Screen};
use spark_input::{Input, Key, ButtonState};
use spark_renderer::{WindowPump2d, DrawList, UiRenderBatch, FrameCtx};
use spark_engine::{FrameLoopConfig, FrameSnapshot, InputEventKind, RuntimeHost2d};
use spark_harness::{HeadlessDriver, ProbeValue};
use spark_types::Color;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
fn fixture()->TerrariaState {
    let w=tr_world::World::generate(7);
    let x=tr_world::SPAWN_TX;
    let mut p=player::Player::new(x as f32*16.0,w.surface_at(x) as f32*16.0-player::HIT_H);
    p.on_ground=true; p.inv.give_starter_kit();
    let mut s=TerrariaState { ui:Default::default(),view:Default::default(),camera:Default::default(),play:Default::default(),title_world:None,render:Default::default(),audio:AudioKit{audio:spark_audio::AudioBus::silent(),sfx:sfx::SfxBank::new()},session:Default::default(),content_assets:tr_assets::content_boot::ContentAssets::empty(),game_ui:None,hud_ui:None,minimap:Default::default() };
    s.camera.x=p.x-480.0;s.camera.y=p.y-270.0;
    s.play.world=Some(w);s.play.player=Some(p);s.play.day_t=90.0;s.ui.screen=Screen::Playing;s }
#[derive(Default)]
struct StepTrace(Vec<crate::ProductSnapshot>);

/// 每个逻辑步末尾记录权威产品快照，用于逐逻辑步比较而非只比末态。
fn install_step_trace(runtime: &mut SparkRuntime) {
    runtime.insert_resource(StepTrace::default());
    runtime.add_system(spark_engine::RustPhase::LateUpdate, "qa_step_trace", |world| {
        if let Some(snapshot) = crate::product_snapshot(world) {
            if let Some(trace) = world.resources.get_mut::<StepTrace>() {
                trace.0.push(snapshot);
            }
        }
    });
}

#[test]
fn schedule_compare(){
    let mut outcomes=vec![];
    for mode in [0,1,2] {
        let mut r=SparkRuntime::new(); r.insert_resource(fixture());  r.register_native(&TerrariaNativePlugin);
        let mut host=r.into_host(); let mut input=Input::default(); let mut uploads=0; let mut renders=0;
        for i in 0..120 {
            input.begin_frame();
            match i { 4=>input.on_key(Key::D, ButtonState::Pressed), 76=>input.on_key(Key::D,ButtonState::Released), 82|89|108=>input.on_key(Key::Escape,ButtonState::Pressed),83|90|109=>input.on_key(Key::Escape,ButtonState::Released),85|95=>input.on_key(Key::Digit3,ButtonState::Pressed),86|96=>input.on_key(Key::Digit3,ButtonState::Released),_=>{} }
            let (sw,sh)=if (108..=111).contains(&i) {(1280.,720.)} else {(1920.,1080.)};
            host.simulate(&FrameCtx{input:&input,dt:1./60.,dt_ns:16_666_666,screen_w:sw,screen_h:sh,dpi_scale:1.5,timing:Default::default()});
            if (mode==1 && i==119) || (mode==2 && (i%10==0 || i>=118)) {
                let mut d=DrawList::new(Color::rgb(0.,0.,0.)); host.present_world(&mut d);
                let mut u=UiRenderBatch::new();host.present_ui(&mut u);
                uploads+=d.texture_uploads.len(); renders+=1;
                if i>=118 {println!("DRAW mode={mode} i={i} uploads={} ui_texts={}",d.texture_uploads.len(),u.texts.len());}
            }
            let s=host.runtime.world().resources.get::<TerrariaState>().unwrap();let p=s.play.player.as_ref().unwrap();
            assert_eq!(s.ui.screen,Screen::Playing);
            if [0,81,85,91,96,110,119].contains(&i) {
                println!("FRAME mode={mode} i={i} x={} y={} bag={} slot={} w={sw} map_center={:?} under_map={:?} craft={:?}",p.x,p.y,s.play.bag_open,p.inv.hotbar_sel,s.hud_pointer_at(sw-260.,320.),s.hud_pointer_at(sw-105.,294.),s.hud_pointer_at(68.,if sh<800.{585.}else{698.}));
            }
            if i==85 {assert!(s.play.bag_open);assert_eq!(p.inv.hotbar_sel,0);}
            if i==96 {assert!(!s.play.bag_open);assert_eq!(p.inv.hotbar_sel,2);}
        }
        let s=host.runtime.world().resources.get::<TerrariaState>().unwrap();let p=s.play.player.as_ref().unwrap();
        let buf=s.minimap.rasterize(420,180,210.,90.,1.);
        let visible=buf.chunks_exact(4).filter(|v|v[3]>0).count();
        println!("RESULT mode={mode} renders={renders} upload_commands={uploads} revealed={visible} x={} y={} slot={} hp={}",p.x,p.y,p.inv.hotbar_sel,p.hp);
        outcomes.push((p.x,p.y,p.inv.hotbar_sel,p.hp,s.play.bag_open,visible));
    }
    assert!(outcomes.windows(2).all(|a|a[0].0==a[1].0 && a[0].1==a[1].1 && a[0].2==a[1].2 && a[0].3==a[1].3 && a[0].4==a[1].4));
    assert!(outcomes.windows(2).all(|a|a[0].5==a[1].5),"render cadence changed exploration");
}

fn fixed_step_digest(s: &TerrariaState) -> String {
    let p = s.play.player.as_ref().unwrap();
    let w = s.play.world.as_ref().unwrap();
    let mut h = DefaultHasher::new();
    p.x.to_bits().hash(&mut h);
    p.y.to_bits().hash(&mut h);
    p.vx.to_bits().hash(&mut h);
    p.vy.to_bits().hash(&mut h);
    p.hp.to_bits().hash(&mut h);
    p.mp.to_bits().hash(&mut h);
    s.play.day_t.to_bits().hash(&mut h);
    s.play.enemies.len().hash(&mut h);
    w.encode_blocks().hash(&mut h);
    for i in 0..crate::player::TOTAL_INV_SLOTS {
        match p.inv.slot_ref(i).and_then(|v| v.as_ref()) {
            Some(st) => format!("{}:{}:{}:{}", st.id.0, st.count, st.prefix, st.favorite).hash(&mut h),
            None => 0u8.hash(&mut h),
        }
    }
    format!("x={:.6} y={:.6} hp={:.4} mp={:.4} day={:.6} enemies={} hash={:016x}",
        p.x, p.y, p.hp, p.mp, s.play.day_t, s.play.enemies.len(), h.finish())
}

#[test]
fn six_hundred_fixed_steps_match_at_30_60_144_visual_hz() {
    let mut results = Vec::new();
    for rate in [30u32, 60, 144] {
        let mut r = SparkRuntime::new();
        r.insert_resource(fixture());
        
        r.register_native(&TerrariaNativePlugin);
        let mut host = RuntimeHost2d::new(r, FrameLoopConfig::fixed_hz(60, 5));
        let mut input = Input::default();
        let mut captured = None;
        let dt = 1.0 / rate as f32;
        let mut steps = 0u64;
        for frame_idx in 0..(rate as usize * 15) {
            input.begin_frame();
            host.simulate(&FrameCtx {
                input: &input,
                dt,
                dt_ns: (1_000_000_000 + u64::from(rate) - 1) / u64::from(rate),
                screen_w: 1280.0,
                screen_h: 720.0,
                dpi_scale: 1.0,
                timing: Default::default(),
            });
            steps += u64::from(host.frame_loop().last_report().committed_steps);
            if frame_idx == 0 {
                assert!(host.frame_loop().last_report().committed_steps <= 5, "单帧不得超过最大追帧预算");
            }
            if steps >= 600 {
                let state = host.runtime.world().resources.get::<TerrariaState>().unwrap();
                captured = Some(fixed_step_digest(state));
                break;
            }
        }
        let digest = captured.unwrap_or_else(|| panic!("{rate} Hz 未推进到第 600 步"));
        println!("FIXED_STEPS rate={rate} steps={steps} {digest}");
        results.push(digest);
    }
    assert_eq!(results[0], results[1], "30/60 Hz 600 步结果不一致");
    assert_eq!(results[1], results[2], "60/144 Hz 600 步结果不一致");
}

#[test]
fn harness_headless_drives_product_with_read_only_observer() {
    let mut runtime = SparkRuntime::new().with_loop_config(FrameLoopConfig::fixed_hz(60, 5));
    runtime.insert_resource(fixture());
    runtime.insert_resource(FrameSnapshot {
        dt: 0.0,
        dt_ns: 0,
        screen_w: 1920.0,
        screen_h: 1080.0,
        dpi_scale: 1.0,
        input_from_host: false,
        input: Input::default(),
    });
    runtime.register_native(&TerrariaNativePlugin);
    let mut driver = HeadlessDriver::new(runtime.into_core_runtime());
    crate::install_product_probes(driver.inspectors_mut());
    driver
        .runtime_mut()
        .push_input_at_step(10, InputEventKind::Key { code: Key::D.code() as u32, pressed: true })
        .expect("排程第 10 步按下 D");
    driver
        .runtime_mut()
        .push_input_at_step(13, InputEventKind::Key { code: Key::D.code() as u32, pressed: false })
        .expect("排程第 13 步释放 D");

    let before = crate::product_snapshot(driver.runtime().world()).expect("产品快照");
    assert_eq!(before.schema, crate::PRODUCT_OBSERVER_SCHEMA);
    assert_eq!(before.screen, "Playing");
    assert!(before.world_width > 0);

    let run_1 = driver.step(9).expect("Harness 无头推进 9 步");
    assert!(run_1.failure.is_none());
    let before_press = crate::product_snapshot(driver.runtime().world()).expect("产品快照");
    assert_eq!(before_press.player_x, before.player_x);
    let run_2 = driver.step(1).expect("第 10 步");
    assert!(run_2.failure.is_none());
    let pressed = crate::product_snapshot(driver.runtime().world()).expect("产品快照");
    assert!(pressed.player_x > before_press.player_x, "第 10 步按下 D 必须驱动玩家向右移动");
    let run_3 = driver.step(3).expect("第 11-13 步");
    assert!(run_3.failure.is_none());
    let run_4 = driver.step(17).expect("第 14-30 步");
    assert!(run_4.failure.is_none());
    assert_eq!(run_1.frames_run + run_2.frames_run + run_3.frames_run + run_4.frames_run, 30);
    assert_eq!(driver.runtime().counters().steps_committed, 30);
    assert_eq!(driver.runtime().counters().frames_completed, 30);
    assert_eq!(driver.runtime().delivered_inputs().len(), 2, "第 10 步按下与第 13 步释放各交付一次");
    assert_eq!(driver.runtime().delivered_inputs()[0].step, 10);
    assert_eq!(driver.runtime().delivered_inputs()[1].step, 13);

    let fields_before = driver.snapshot_fields();
    for field in [
        "observer.schema",
        "scene.screen",
        "clock.day_t",
        "actor.x",
        "actor.y",
        "actor.hp",
        "inventory.hotbar_sel",
        "inventory.filled",
        "world.width",
        "ui.bag_open",
        "render.minimap_revision",
        "session.character",
        "session.world",
        "save.autosave_t",
        "save.formal",
    ] {
        assert!(fields_before.contains_key(field), "缺少产品只读探针 {field}");
    }
    assert_eq!(fields_before["observer.schema"], ProbeValue::Text(crate::PRODUCT_OBSERVER_SCHEMA.to_string()));
    let after = crate::product_snapshot(driver.runtime().world()).expect("产品快照");
    assert!(after.day_t > before.day_t, "30 个逻辑步后权威时间必须推进: before={} after={}", before.day_t, after.day_t);
    assert_eq!(after.inventory_filled, before.inventory_filled);
    // 读取全部探针不得修改权威产品状态。
    let again = driver.snapshot_fields();
    assert_eq!(fields_before, again);
    assert!(driver.observations().iter().all(|obs| obs.fields.contains_key("actor.x")));
}



#[test]
fn boost_harness_formal_scenario_runs_terraria_product() {
    let report = crate::run_terraria_harness_smoke();
    assert_eq!(report.status, spark_harness::RunStatus::Passed, "{} fail={:?} diff={:?}", report.summary(), report.assertions, report.first_diff);
    assert_eq!(report.frames_completed, 30);
    assert_eq!(report.steps_committed, 30);
    assert_eq!(report.windows_created, 0);
    assert_eq!(report.pending_inputs, 0);
    assert!(report.observations > 0);
}

#[test]
fn draw_phase_never_mutates_authoritative_state() {
    use spark_engine::RuntimeHost2d;
    let mut runtime = SparkRuntime::new().with_loop_config(FrameLoopConfig::fixed_hz(60, 5));
    runtime.insert_resource(fixture());
    runtime.register_native(&TerrariaNativePlugin);
    let mut host = runtime.into_host();
    let input = Input::default();
    host.simulate(&FrameCtx {
        input: &input,
        dt: 1.0 / 60.0,
        dt_ns: 16_666_667,
        screen_w: 1920.0,
        screen_h: 1080.0,
        dpi_scale: 1.0,
        timing: Default::default(),
    });
    let world = host.runtime.world();
    let before_snap = crate::product_snapshot(world).expect("产品快照");
    let state = world.resources.get::<TerrariaState>().expect("TerrariaState");
    let before_map = state.minimap.canonical_tiles();
    let before_rev = state.minimap.revision();
    let mut draw = DrawList::new(Color::rgb(0.0, 0.0, 0.0));
    host.present_world(&mut draw);
    let world = host.runtime.world();
    let after_snap = crate::product_snapshot(world).expect("产品快照");
    let state = world.resources.get::<TerrariaState>().expect("TerrariaState");
    assert_eq!(before_snap, after_snap, "绘制不得改写权威产品状态");
    assert_eq!(before_map, state.minimap.canonical_tiles(), "绘制不得改写小地图已揭示数据");
    assert_eq!(before_rev, state.minimap.revision());
}

#[test]
fn harness_600_steps_match_across_30_60_144hz_and_scheduled_input() {
    let mut baseline: Option<(Vec<crate::ProductSnapshot>, Vec<((i32, i32), [u8; 4])>)> = None;
    for hz in [30u64, 60, 144] {
        let mut runtime = SparkRuntime::new().with_loop_config(FrameLoopConfig::fixed_hz(60, 16));
        runtime.insert_resource(fixture());
        runtime.insert_resource(FrameSnapshot {
            dt: 0.0,
            dt_ns: 0,
            screen_w: 1920.0,
            screen_h: 1080.0,
            dpi_scale: 1.0,
            input_from_host: false,
            input: Input::default(),
        });
        install_step_trace(&mut runtime);
        runtime.register_native(&TerrariaNativePlugin);
        let mut driver = HeadlessDriver::new(runtime.into_core_runtime());
        crate::install_product_probes(driver.inspectors_mut());
        driver.runtime_mut().push_input_at_step(10, InputEventKind::Key { code: Key::D.code() as u32, pressed: true }).unwrap();
        driver.runtime_mut().push_input_at_step(13, InputEventKind::Key { code: Key::D.code() as u32, pressed: false }).unwrap();
        let dt_ns = (1_000_000_000u64 + hz - 1) / hz;
        let mut committed = 0u64;
        let mut frames = 0u64;
        let mut zero_step_frames = 0u64;
        while committed < 600 {
            let before = committed;
            let exec = driver.frame(dt_ns).expect("单帧推进");
            assert!(exec.failure.is_none(), "hz={hz}: {:?}", exec.failure);
            committed = exec.committed_steps;
            frames += 1;
            if committed == before { zero_step_frames += 1; }
            assert!(frames < 4000, "hz={hz} 未在预算内完成");
        }
        assert_eq!(committed, 600, "hz={hz} 不得多推逻辑步");
        if hz == 144 { assert!(zero_step_frames > 0, "144Hz 必须覆盖零逻辑步视觉帧"); }
        let world = driver.runtime().world();
        let snap = crate::product_snapshot(world).expect("产品快照");
        let trace = world.resources.get::<StepTrace>().expect("逐步权威轨迹").0.clone();
        assert_eq!(trace.len(), 600, "hz={hz} 必须逐逻辑步记录 600 个快照");
        assert_eq!(trace.last(), Some(&snap), "hz={hz} 末步轨迹必须等于末态快照");
        let map = world.resources.get::<TerrariaState>().unwrap().minimap.canonical_tiles();
        if let Some((base_trace, base_map)) = &baseline {
            for (index, (expected, actual)) in base_trace.iter().zip(trace.iter()).enumerate() {
                assert_eq!(expected, actual, "hz={hz} 第 {} 步权威快照出现首差", index + 1);
            }
            assert_eq!(base_map, &map, "hz={hz} 的小地图规范数据须一致");
        } else {
            baseline = Some((trace, map));
        }
    }
    let (trace, _) = baseline.unwrap();
    let snap = trace.last().unwrap();
    assert!(snap.player_x > 0.0);
    assert_eq!(snap.screen, "Playing");
}

#[test]
fn host_600_steps_draw_cadence_never_changes_authority() {
    use spark_engine::RuntimeHost2d;
    let mut baseline: Option<(Vec<crate::ProductSnapshot>, Vec<((i32, i32), [u8; 4])>, u64)> = None;
    for hz in [30u64, 60, 144] {
        for draw_every in [0u64, 60] {
            let mut runtime = SparkRuntime::new().with_loop_config(FrameLoopConfig::fixed_hz(60, 16));
            runtime.insert_resource(fixture());
            install_step_trace(&mut runtime);
            runtime.register_native(&TerrariaNativePlugin);
            let mut host = runtime.into_host();
            let input = Input::default();
            let dt_ns = (1_000_000_000u64 + hz - 1) / hz;
            let dt = 1.0 / hz as f32;
            let mut frames = 0u64;
            let mut committed = 0u64;
            while committed < 600 {
                host.simulate(&FrameCtx { input: &input, dt, dt_ns, screen_w: 1920.0, screen_h: 1080.0, dpi_scale: 1.0, timing: Default::default() });
                frames += 1;
                if draw_every > 0 && frames % draw_every == 0 {
                    let mut d = DrawList::new(Color::rgb(0.0, 0.0, 0.0));
                    host.present_world(&mut d);
                    let mut u = UiRenderBatch::new();
                    host.present_ui(&mut u);
                }
                committed = host.runtime.core_runtime().counters().steps_committed;
                assert!(frames < 4000, "hz={hz} draw={draw_every} 未在预算内完成");
            }
            assert_eq!(committed, 600, "hz={hz} draw={draw_every}");
            let world = host.runtime.world();
            let snap = crate::product_snapshot(world).expect("产品快照");
            let trace = world.resources.get::<StepTrace>().expect("逐步权威轨迹").0.clone();
            assert_eq!(trace.len(), 600, "hz={hz} draw={draw_every} 逐步轨迹长度");
            let state = world.resources.get::<TerrariaState>().unwrap();
            let map = state.minimap.canonical_tiles();
            let rev = state.minimap.revision();
            if let Some((b_trace, b_map, b_rev)) = &baseline {
                for (index, (expected, actual)) in b_trace.iter().zip(trace.iter()).enumerate() {
                    assert_eq!(expected, actual, "hz={hz} draw={draw_every} 第 {} 步首差", index + 1);
                }
                assert_eq!(b_map, &map, "hz={hz} draw={draw_every} 小地图规范数据须一致");
                assert_eq!(b_rev, &rev, "hz={hz} draw={draw_every} 小地图版本须一致");
            } else {
                baseline = Some((trace, map, rev));
            }
            let _ = snap;
        }
    }
}

#[derive(Default, Clone, Debug, PartialEq)]
struct KeyCount {
    step: u32,
    press: u32,
    hold: u32,
    release: u32,
    down_steps: Vec<u32>,
}

impl KeyCount {
    fn record(&mut self, pressed: bool, down: bool, released: bool) {
        self.step += 1;
        if pressed {
            self.press += 1;
        }
        if down {
            self.hold += 1;
            self.down_steps.push(self.step);
        }
        if released {
            self.release += 1;
        }
    }
}

fn counting_key_update(world: &mut spark_ecs::World) {
    let Some(snap) = world.resources.get::<FrameSnapshot>().cloned() else {
        return;
    };
    let pressed = snap.input.key_pressed(Key::D);
    let down = snap.input.key_down(Key::D);
    let released = snap.input.key_released(Key::D);
    let mut count = world.resources.remove::<KeyCount>().unwrap_or_default();
    count.record(pressed, down, released);
    world.resources.insert(count);
}

struct KeyCountingPlugin;

impl spark_engine::NativeGamePlugin for KeyCountingPlugin {
    fn build(&self, runtime: &mut SparkRuntime) {
        runtime.add_system(spark_engine::RustPhase::Update, "counting_plugin", counting_key_update);
    }
}

/// 2C 独立计数插件：第 10 步按下 D、第 13 步释放 → 按下沿 1 次、保持 3 个逻辑步、释放沿 1 次。
#[test]
fn counting_plugin_press_step10_release_step13_edges_once() {
    let mut runtime = SparkRuntime::new().with_loop_config(FrameLoopConfig::fixed_hz(60, 16));
    runtime.insert_resource(fixture());
    runtime.insert_resource(KeyCount::default());
    runtime.insert_resource(FrameSnapshot {
        dt: 0.0,
        dt_ns: 0,
        screen_w: 1920.0,
        screen_h: 1080.0,
        dpi_scale: 1.0,
        input_from_host: false,
        input: Input::default(),
    });
    runtime.register_native(&KeyCountingPlugin);
    runtime.register_native(&TerrariaNativePlugin);
    let mut driver = HeadlessDriver::new(runtime.into_core_runtime());
    driver
        .runtime_mut()
        .push_input_at_step(10, InputEventKind::Key { code: Key::D.code() as u32, pressed: true })
        .unwrap();
    driver
        .runtime_mut()
        .push_input_at_step(13, InputEventKind::Key { code: Key::D.code() as u32, pressed: false })
        .unwrap();
    let exec = driver.step(30).expect("Harness 推进 30 步");
    assert!(exec.failure.is_none(), "计数插件运行失败: {:?}", exec.failure);
    let count = driver.runtime().world().resources.get::<KeyCount>().expect("计数插件资源").clone();
    println!("COUNTING_RESULT press={} hold={} release={} down_steps={:?} steps={}", count.press, count.hold, count.release, count.down_steps, count.step);
    assert_eq!(count.step, 30);
    assert_eq!(count.press, 1, "按下沿必须只交付一次");
    assert_eq!(count.release, 1, "释放沿必须只交付一次");
    assert_eq!(count.hold, 3, "保持步数必须为 3（第 10/11/12 步）");
    assert_eq!(count.down_steps, vec![10, 11, 12], "按住的逻辑步必须为 10..12");
}

/// TR-8C：窗口宿主输入经 144Hz 零逻辑步视觉帧时，按下/释放沿只进入下一个有效逻辑步一次。
#[test]
fn host_input_144hz_zero_step_frames_deliver_once_per_edge() {
    let mut runtime = SparkRuntime::new().with_loop_config(FrameLoopConfig::fixed_hz(60, 16));
    runtime.insert_resource(fixture());
    runtime.insert_resource(KeyCount::default());
    runtime.insert_resource(FrameSnapshot {
        dt: 0.0,
        dt_ns: 0,
        screen_w: 1920.0,
        screen_h: 1080.0,
        dpi_scale: 1.0,
        input_from_host: true,
        input: Input::default(),
    });
    runtime.register_native(&KeyCountingPlugin);
    runtime.register_native(&TerrariaNativePlugin);
    let mut host = runtime.into_host();
    let mut input = Input::default();
    let mut sent_press = false;
    let mut sent_release = false;
    let mut visual_frames = 0u64;
    let mut zero_step_frames = 0u64;
    let mut last_steps = 0u32;
    loop {
        let current = host.runtime.world().resources.get::<KeyCount>().expect("count").step;
        if current >= 30 {
            break;
        }
        input.begin_frame();
        if current == 9 && !sent_press {
            input.on_key(Key::D, ButtonState::Pressed);
            sent_press = true;
        }
        if current == 12 && !sent_release {
            input.on_key(Key::D, ButtonState::Released);
            sent_release = true;
        }
        host.simulate(&FrameCtx {
            input: &input,
            dt: 1.0 / 144.0,
            dt_ns: 6_944_444,
            screen_w: 1920.0,
            screen_h: 1080.0,
            dpi_scale: 1.0,
            timing: Default::default(),
        });
        let steps = host.runtime.world().resources.get::<KeyCount>().expect("count").step;
        if steps == last_steps {
            zero_step_frames += 1;
        }
        last_steps = steps;
        visual_frames += 1;
        assert!(visual_frames < 200, "144Hz 宿主输入测试未在预算内完成");
    }
    let count = host.runtime.world().resources.get::<KeyCount>().expect("count").clone();
    println!(
        "HOST_INPUT_RESULT press={} hold={} release={} down_steps={:?} steps={} frames={} zero_step_frames={}",
        count.press, count.hold, count.release, count.down_steps, count.step, visual_frames, zero_step_frames
    );
    assert!(zero_step_frames > 0, "144Hz 必须覆盖零逻辑步视觉帧");
    assert_eq!(count.press, 1, "宿主输入按下沿只能交付一次");
    assert_eq!(count.release, 1, "宿主输入释放沿只能交付一次");
    assert_eq!(count.hold, 3, "宿主输入保持步数必须为 3");
    assert_eq!(count.down_steps, vec![10, 11, 12], "宿主输入按住逻辑步必须为 10..12");
}

fn authority_trace(corrupt_step: Option<u64>) -> Vec<(u64, crate::ProductSnapshot)> {
    let mut runtime = SparkRuntime::new().with_loop_config(FrameLoopConfig::fixed_hz(60, 5));
    runtime.insert_resource(fixture());
    runtime.insert_resource(FrameSnapshot {
        dt: 0.0,
        dt_ns: 0,
        screen_w: 1920.0,
        screen_h: 1080.0,
        dpi_scale: 1.0,
        input_from_host: false,
        input: Input::default(),
    });
    runtime.register_native(&TerrariaNativePlugin);
    let mut driver = HeadlessDriver::new(runtime.into_core_runtime());
    let mut trace = Vec::new();
    for step in 1..=45u64 {
        let exec = driver.frame(16_666_667).expect("逐逻辑步推进");
        assert!(exec.failure.is_none(), "step={step}: {:?}", exec.failure);
        assert_eq!(exec.committed_steps, step, "每次视觉帧必须恰好提交一个逻辑步");
        if corrupt_step == Some(step) {
            let state = driver.runtime_mut().world_mut().resources.get_mut::<TerrariaState>().expect("state");
            if let Some(player) = state.play.player.as_mut() {
                player.hp -= 1.0;
            }
        }
        let snapshot = crate::product_snapshot(driver.runtime().world()).expect("产品快照");
        if corrupt_step == Some(step) {
            let state = driver.runtime_mut().world_mut().resources.get_mut::<TerrariaState>().expect("state");
            if let Some(player) = state.play.player.as_mut() {
                player.hp += 1.0;
            }
        }
        trace.push((step, snapshot));
    }
    trace
}

/// TR-8D：逐逻辑步比较产品权威快照，并在第 37 步注入单步错误、第 38 步恢复时定位首个差异。
#[test]
fn harness_locates_transient_first_diff_at_step_37_and_recovers_at_38() {
    let baseline = authority_trace(None);
    let injected = authority_trace(Some(37));
    let mut report: Option<String> = None;
    for (expected, actual) in baseline.iter().zip(injected.iter()) {
        assert_eq!(expected.0, actual.0);
        if let Some(diff) = crate::first_snapshot_diff(&expected.1, &actual.1) {
            report = Some(format!(
                "step={}\nphase=update\nobject=actor\n{}\nlast_consumed_input=none\nsnapshot_revision={}",
                expected.0, diff, expected.0
            ));
            break;
        }
    }
    let report = report.expect("必须定位到第 37 步注入的差异");
    assert!(report.contains("step=37"), "{report}");
    assert!(report.contains("field=actor.hp"), "{report}");
    assert!(report.contains("expected=100.0 actual=99.0"), "{report}");
    assert!(
        crate::first_snapshot_diff(&baseline[37].1, &injected[37].1).is_none(),
        "第 38 步必须恢复与基线一致"
    );
    println!("FIRST_DIFF_REPORT\n{report}");
}

/// TR-8D：Terraria 场景通过 Harness 公开 CLI 适配器执行 `test` 并输出结构化报告。
#[test]
fn harness_cli_resolves_terraria_product_scenario() {
    use spark_harness::{CliCommand, CliContext, TestCommand, execute_cli};
    let resolver = crate::TerrariaHarnessResolver;
    let work_dir = std::env::temp_dir().join("terraria-harness-cli-qa");
    let ctx = CliContext { resolver: Some(&resolver), launcher: None, work_dir: &work_dir };
    let outcome = execute_cli(
        CliCommand::Test(TestCommand {
            game: Some("terraria".to_string()),
            case: Some("product-smoke".to_string()),
            json: true,
            ..Default::default()
        }),
        &ctx,
    )
    .expect("公开 CLI test 路径必须可解析 Terraria 场景");
    assert_eq!(outcome.exit_code, 0, "output={}", outcome.output);
    assert!(outcome.output.contains("\"status\":\"passed\""), "output={}", outcome.output);
    assert!(outcome.output.contains("\"frames_completed\":30"), "output={}", outcome.output);
}

/// TR-8D：失败报告可经公开 CLI `debug` 检查字段，并经 `replay` 复跑同一产品场景。
#[test]
fn harness_cli_debug_and_replay_product_failure() {
    use spark_harness::{CliCommand, CliContext, DebugCommand, ReplayCommand, TestCommand, execute_cli};
    let resolver = crate::TerrariaHarnessResolver;
    let work_dir = std::env::temp_dir().join("terraria-harness-cli-debug-qa");
    let _ = std::fs::create_dir_all(&work_dir);
    let report_path = work_dir.join("product-fail.json");
    let ctx = CliContext { resolver: Some(&resolver), launcher: None, work_dir: &work_dir };
    let test = execute_cli(
        CliCommand::Test(TestCommand {
            game: Some("terraria".to_string()),
            case: Some("product-fail".to_string()),
            report: Some(report_path.clone()),
            json: true,
            ..Default::default()
        }),
        &ctx,
    )
    .expect("CLI test 失败场景必须生成报告");
    assert_eq!(test.exit_code, 1, "错误期望必须报告失败: {}", test.output);
    assert!(report_path.exists(), "失败报告必须写到指定路径");

    let debug = execute_cli(
        CliCommand::Debug(DebugCommand {
            from: report_path.clone(),
            break_tick: Some(10),
            break_phase: None,
            break_event: None,
            break_field: None,
            break_script_error: false,
            max_frames: 100,
            steps: 1,
            inspect: vec!["actor.hp".to_string()],
            json: true,
        }),
        &ctx,
    )
    .expect("CLI debug 必须可读取失败报告并解析产品场景");
    assert!(debug.output.contains("\"schema\":\"sparkle.harness.debug/v1\""), "output={}", debug.output);
    assert!(debug.output.contains("\"actor.hp\""), "output={}", debug.output);
    assert!(debug.output.contains("\"committed_step\":10") || debug.output.contains("\"committed_step\":9") || debug.output.contains("\"committed_step\":11"), "output={}", debug.output);

    let replay = execute_cli(CliCommand::Replay(ReplayCommand { from: report_path, until_tick: None, json: true }), &ctx)
        .expect("CLI replay 必须可复跑产品场景");
    assert!(replay.output.contains("\"schema\":\"sparkle.harness.replay/v1\""), "output={}", replay.output);
    assert!(replay.output.contains("\"steps_committed\":30"), "output={}", replay.output);
    assert!(replay.output.contains("\"diff\":null"), "复跑必须与录制观察一致: {}", replay.output);
    assert!(replay.output.contains("\"execution_error\":null"), "复跑不得出现执行错误: {}", replay.output);
    assert_eq!(replay.exit_code, 0, "两次会话产品语义一致时应无差异复跑: {}", replay.output);
}

/// 子进程入口：由 `harness_cli_two_process_sessions_are_isolated` 以独立 OS 进程调用，
/// 分别执行产品 `test` 写报告或 `replay` 读取报告，输出中带结构化边界供父进程校验。
#[test]
#[ignore]
fn cli_process_helper() {
    use spark_harness::{CliCommand, CliContext, ReplayCommand, TestCommand, execute_cli};
    let Ok(role) = std::env::var("TR_HARNESS_PROC_ROLE") else { return; };
    let work = std::path::PathBuf::from(std::env::var("TR_HARNESS_PROC_WORK").expect("work dir"));
    let report = work.join("product-fail.json");
    let resolver = crate::TerrariaHarnessResolver;
    let ctx = CliContext { resolver: Some(&resolver), launcher: None, work_dir: &work };
    let command = if role == "produce" {
        CliCommand::Test(TestCommand {
            game: Some("terraria".to_string()),
            case: Some("product-fail".to_string()),
            report: Some(report),
            json: true,
            ..Default::default()
        })
    } else {
        CliCommand::Replay(ReplayCommand { from: report, until_tick: None, json: true })
    };
    let outcome = execute_cli(command, &ctx).expect("CLI 子进程命令");
    println!("PROC_ROLE={role}");
    println!("PROC_CLI_EXIT={}", outcome.exit_code);
    println!("PROC_OUTPUT_BEGIN\n{}\nPROC_OUTPUT_END", outcome.output);
}

/// TR-8D：产品失败录制与回放分别运行在两个独立操作系统进程中，回放仍与录制观测零差异。
#[test]
fn harness_cli_two_process_sessions_are_isolated() {
    let work = std::env::temp_dir().join(format!("terraria-harness-two-process-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).unwrap();
    let exe = std::env::current_exe().expect("current test exe");
    let run_child = |role: &str| {
        let output = std::process::Command::new(&exe)
            .args(["--exact", "runtime_qa::cli_process_helper", "--ignored", "--nocapture"])
            .env("TR_HARNESS_PROC_ROLE", role)
            .env("TR_HARNESS_PROC_WORK", &work)
            .output()
            .expect("spawn harness child process");
        assert!(output.status.success(), "child {role} failed: {:?}", String::from_utf8_lossy(&output.stderr));
        String::from_utf8_lossy(&output.stdout).to_string()
    };
    let produced = run_child("produce");
    assert!(produced.contains("PROC_ROLE=produce"), "{produced}");
    assert!(produced.contains("PROC_CLI_EXIT=1"), "{produced}");
    assert!(work.join("product-fail.json").exists(), "子进程必须写出失败报告");
    let replayed = run_child("replay");
    assert!(replayed.contains("PROC_ROLE=replay"), "{replayed}");
    assert!(replayed.contains("PROC_CLI_EXIT=0"), "独立进程回放应无差异通过: {replayed}");
    assert!(replayed.contains("\"steps_committed\":30"), "{replayed}");
    assert!(replayed.contains("\"diff\":null"), "独立进程回放必须与录制观测一致: {replayed}");
    assert!(replayed.contains("\"execution_error\":null"), "{replayed}");
    let _ = std::fs::remove_dir_all(&work);
}

//! 正式产品的 Boost Harness 无头场景入口（只读观察、按逻辑步排程输入）。

use spark_engine::{FrameLoopConfig, FrameSnapshot, InputEventKind, SparkRuntime};
use spark_harness::{Expectation, FramePlan, HarnessError, InputChannel, ProbeValue, Scenario, ScenarioId, ScenarioSpec, TestMode, TestReport, Tolerance};
use spark_input::Input;

use crate::resources::{AudioKit, Screen, TerrariaState};
use crate::{player, runtime::TerrariaNativePlugin, sfx};

/// Terraria 最小正式产品 Harness 场景。
pub struct TerrariaHarnessScenario {
    spec: ScenarioSpec,
}

impl Default for TerrariaHarnessScenario {
    fn default() -> Self {
        Self::new()
    }
}

fn playing_fixture() -> TerrariaState {
    let world = tr_world::World::generate(7);
    let x = tr_world::SPAWN_TX;
    let mut player = player::Player::new(
        x as f32 * 16.0,
        world.surface_at(x) as f32 * 16.0 - player::HIT_H,
    );
    player.on_ground = true;
    player.inv.give_starter_kit();
    let mut state = TerrariaState {
        ui: Default::default(),
        view: Default::default(),
        camera: Default::default(),
        play: Default::default(),
        title_world: None,
        render: Default::default(),
        audio: AudioKit {
            audio: spark_audio::AudioBus::silent(),
            sfx: sfx::SfxBank::new(),
        },
        session: Default::default(),
        content_assets: tr_assets::content_boot::ContentAssets::empty(),
        game_ui: None,
        hud_ui: None,
        minimap: Default::default(),
    };
    state.camera.x = player.x - 480.0;
    state.camera.y = player.y - 270.0;
    state.play.world = Some(world);
    state.play.player = Some(player);
    state.play.day_t = 90.0;
    state.ui.screen = Screen::Playing;
    state
}

impl TerrariaHarnessScenario {
    /// 构造 30 逻辑步、第 10 步按下 D、第 13 步释放 D 的无头产品场景。
    pub fn new() -> Self {
        let mut spec = ScenarioSpec::new("terraria", "product-smoke", TestMode::Sim);
        spec.seed = 7;
        spec.step_hz = 60;
        spec.max_steps_per_frame = 5;
        spec.plan = FramePlan::Steps(30);
        spec.input_channel = InputChannel::RawInput;
        spec.wall_timeout_ms = 30_000;
        spec.step_timeout_ms = 5_000;
        spec.inputs = vec![
            (10, InputEventKind::Key { code: spark_input::Key::D.code() as u32, pressed: true }),
            (13, InputEventKind::Key { code: spark_input::Key::D.code() as u32, pressed: false }),
        ];
        Self { spec }
    }
}

impl Scenario for TerrariaHarnessScenario {
    fn spec(&self) -> &ScenarioSpec {
        &self.spec
    }

    fn build(&self) -> Result<spark_engine::Runtime, HarnessError> {
        let mut runtime = SparkRuntime::new().with_loop_config(FrameLoopConfig::fixed_hz(60, 5));
        runtime.insert_resource(playing_fixture());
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
        Ok(runtime.into_core_runtime())
    }

    fn register_probes(&self, inspectors: &mut spark_harness::Inspectors) {
        crate::install_product_probes(inspectors);
    }

    fn expectations(&self) -> Vec<Expectation> {
        vec![
            Expectation::NoRuntimeFailure,
            Expectation::FieldAtEnd {
                field: "scene.screen".to_string(),
                expected: ProbeValue::Text("Playing".to_string()),
                tolerance: Tolerance::exact(),
            },
            Expectation::FieldAtEnd {
                field: "actor.hp".to_string(),
                expected: ProbeValue::Float(100.0),
                tolerance: Tolerance::new(1e-3, 0.0),
            },
            Expectation::FieldAtEnd {
                field: "clock.day_t".to_string(),
                expected: ProbeValue::Float(90.0625),
                tolerance: Tolerance::new(2e-3, 0.0),
            },
        ]
    }
}

/// 当前版本化场景覆盖名；旧版本名（如 `product-transient@terraria.scene/v1`）必须被解析器拒绝。
pub const TRANSIENT_CASE_V2: &str = "product-transient@terraria.scene/v2";

#[derive(Default)]
struct TransientProbe {
    step: u64,
    original_hp: f32,
}

/// TR-9E 仅测试场景：在正式 Update 相位（terraria_update 之后）让第 37 步出现已知生命差异、第 38 步恢复。
fn transient_update_system(world: &mut spark_ecs::World) {
    let Some(mut probe) = world.resources.remove::<TransientProbe>() else {
        return;
    };
    probe.step += 1;
    if probe.step == 37 {
        if let Some(state) = world.resources.get_mut::<TerrariaState>() {
            if let Some(player) = state.play.player.as_mut() {
                probe.original_hp = player.hp;
                player.hp = probe.original_hp - 1.0;
            }
        }
    } else if probe.step == 38 {
        if let Some(state) = world.resources.get_mut::<TerrariaState>() {
            if let Some(player) = state.play.player.as_mut() {
                player.hp = probe.original_hp;
            }
        }
    }
    world.resources.insert(probe);
}

/// 第 37 步出现 actor.hp 瞬时差异、第 38 步恢复的产品场景（跨进程 debug/replay 证据）。
pub struct TerrariaHarnessTransientScenario {
    spec: ScenarioSpec,
}

impl TerrariaHarnessTransientScenario {
    pub fn new() -> Self {
        let mut spec = ScenarioSpec::new("terraria", TRANSIENT_CASE_V2, TestMode::Sim);
        spec.seed = 7;
        spec.step_hz = 60;
        spec.max_steps_per_frame = 5;
        spec.plan = FramePlan::Steps(40);
        spec.input_channel = InputChannel::RawInput;
        spec.inputs = Vec::new();
        Self { spec }
    }
}

impl Default for TerrariaHarnessTransientScenario {
    fn default() -> Self {
        Self::new()
    }
}

impl Scenario for TerrariaHarnessTransientScenario {
    fn spec(&self) -> &ScenarioSpec {
        &self.spec
    }

    fn build(&self) -> Result<spark_engine::Runtime, HarnessError> {
        let mut runtime = SparkRuntime::new().with_loop_config(FrameLoopConfig::fixed_hz(60, 5));
        runtime.insert_resource(playing_fixture());
        runtime.insert_resource(TransientProbe::default());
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
        runtime.add_system(spark_engine::RustPhase::Update, "tr9e_transient_probe", transient_update_system);
        Ok(runtime.into_core_runtime())
    }

    fn register_probes(&self, inspectors: &mut spark_harness::Inspectors) {
        crate::install_product_probes(inspectors);
    }

    fn expectations(&self) -> Vec<Expectation> {
        vec![
            Expectation::NoRuntimeFailure,
            Expectation::FieldAtStep {
                step: 37,
                field: "actor.hp".to_string(),
                expected: ProbeValue::Float(100.0),
                tolerance: Tolerance::new(1e-3, 0.0),
            },
            Expectation::FieldAtEnd {
                field: "actor.hp".to_string(),
                expected: ProbeValue::Float(100.0),
                tolerance: Tolerance::new(1e-3, 0.0),
            },
        ]
    }
}

/// 用 Boost Harness 正式 `run_scenario` 路径运行产品无头冒烟场景并返回结构化报告。
pub fn run_terraria_harness_smoke() -> TestReport {
    spark_harness::run_scenario(&TerrariaHarnessScenario::new())
}

/// 故意使用错误期望的产品场景，用于验证 Harness 失败报告、`debug` 与 `replay` 闭环。
struct TerrariaHarnessFailScenario {
    inner: TerrariaHarnessScenario,
}

impl Scenario for TerrariaHarnessFailScenario {
    fn spec(&self) -> &ScenarioSpec {
        self.inner.spec()
    }

    fn build(&self) -> Result<spark_engine::Runtime, HarnessError> {
        self.inner.build()
    }

    fn register_probes(&self, inspectors: &mut spark_harness::Inspectors) {
        self.inner.register_probes(inspectors);
    }

    fn expectations(&self) -> Vec<Expectation> {
        vec![
            Expectation::NoRuntimeFailure,
            Expectation::FieldAtEnd {
                field: "actor.hp".to_string(),
                expected: ProbeValue::Float(999.0),
                tolerance: Tolerance::new(1e-3, 0.0),
            },
        ]
    }
}

/// 供 Harness CLI (`test`/`debug`/`replay`) 解析 Terraria 正式产品场景的适配器。
pub struct TerrariaHarnessResolver;

impl spark_harness::ScenarioResolver for TerrariaHarnessResolver {
    fn resolve(&self, spec: &ScenarioSpec) -> Result<Box<dyn Scenario>, HarnessError> {
        if spec.product.as_str() != "terraria" {
            return Err(HarnessError::InvalidSpec(format!("unsupported Terraria harness product `{}`", spec.product)));
        }
        match spec.case.as_str() {
            "product-smoke" => Ok(Box::new(TerrariaHarnessScenario::new())),
            "product-fail" => {
                let mut inner = TerrariaHarnessScenario::new();
                inner.spec.case = ScenarioId::new("product-fail");
                Ok(Box::new(TerrariaHarnessFailScenario { inner }))
            }
            TRANSIENT_CASE_V2 => Ok(Box::new(TerrariaHarnessTransientScenario::new())),
            other => Err(HarnessError::InvalidSpec(format!(
                "unsupported Terraria harness case `{other}`"
            ))),
        }
    }
}
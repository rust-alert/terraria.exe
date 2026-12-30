
use crate::resources::AudioKit;
fn fixture()->TerrariaState {
    let w=tr_world::World::generate(7);
    let x=tr_world::SPAWN_TX;
    let mut p=player::Player::new(x as f32*16.0,w.surface_at(x) as f32*16.0-player::HIT_H);
    p.on_ground=true; p.inv.give_starter_kit();
    let mut s=TerrariaState { ui:Default::default(),view:Default::default(),camera:Default::default(),play:Default::default(),title_world:None,render:Default::default(),audio:AudioKit{audio:spark_audio::AudioBus::silent(),sfx:sfx::SfxBank::new()},session:Default::default(),content_assets:tr_assets::content_boot::ContentAssets::empty(),game_ui:None,hud_ui:None,minimap:Default::default() };
    s.camera.x=p.x-480.0;s.camera.y=p.y-270.0;
    s.play.world=Some(w);s.play.player=Some(p);s.play.day_t=90.0;s.ui.screen=crate::resources::Screen::Playing;s }
use super::*;
use spark_input::{Input,ButtonState,Key,MouseBtn};
use spark_renderer::{WindowPump2d,FrameCtx};
use tr_types::ItemId;
fn run(mut s:TerrariaState,sw:f32,sh:f32,mouse:(f32,f32),aim:bool)->TerrariaState {
    let mut r=SparkRuntime::new(); s.play.bag_open=!aim; r.insert_resource(s);r.register_native(&TerrariaNativePlugin);
    let mut h=r.into_host();let mut input=Input::default();input.begin_frame();input.on_cursor(mouse.0,mouse.1);
    if aim {input.on_key(Key::Q,ButtonState::Pressed)} else {input.on_mouse_button(MouseBtn::Left,ButtonState::Pressed)}
    h.simulate(&FrameCtx{input:&input,dt:1./60.,dt_ns:16_666_666,screen_w:sw,screen_h:sh,dpi_scale:1.5,timing:Default::default()});
    h.runtime.world_mut().resources.remove::<TerrariaState>().unwrap()
}
#[test]
fn map_must_not_remove_helmet(){
    let mut s=fixture();s.play.player.as_mut().unwrap().inv.armor[0]=Some(player::ItemStack::new(ItemId::COPPER_HELMET,1));
    let s=run(s,1920.,1080.,(1815.,294.),false);let p=s.play.player.as_ref().unwrap();
    println!("HELMET before=1 after={:?} msg={:?}",p.inv.armor[0],s.ui.toast); assert!(p.inv.armor[0].is_some());
}
#[test]
fn recipe_center(){
    let mut hits=vec![];
    for (w,h) in [(1920.,1080.),(1600.,900.),(1280.,720.)] {
        let r=render::hud::craft_row_rect(0,0,h,1.5).unwrap(); let pt=(r.x+39.,r.y+39.);
        let s=run(fixture(),w,h,pt,false);let hit=s.hud_pointer_at(pt.0,pt.1);
        println!("CRAFT w={w} h={h} center={pt:?} hit={hit:?} msg={:?}",s.ui.toast);hits.push(hit);
    }
    assert!(hits.iter().all(|h|matches!(h,render::hud::HudPointer::BagCraft(_))));
}
#[test]
fn aim_left(){
    let mut s=fixture();let p=s.play.player.as_mut().unwrap();p.inv.hotbar[0]=Some(player::ItemStack::new(ItemId::GRAPPLE,1));p.inv.hotbar_sel=0;
    let from=p.x+player::HIT_W/2.;let target=tr_world::world_of_screen(800.,s.camera.x);assert!(target<from);
    let s=run(s,1920.,1080.,(800.,540.),true);let p=s.play.player.as_ref().unwrap();
    println!("AIM mouse=(800,540) from={from} target={target} grapple={:?}",p.grapple);
    assert!(matches!(p.grapple.as_ref().unwrap().phase,grapple::GrapplePhase::Flying{vx,..} if vx<0.));
}

#[test]
fn hud_layout_matrix_is_consistent_across_sizes_and_dpi() {
    use crate::render::hud::{equip_armor_rect, hud_ui_k, minimap_screen_rect, trash_slot_rect, HudPointer};
    let mut n = 0;
    for (w, h) in [(1920., 1080.), (1600., 900.), (1280., 720.)] {
        for dpi in [1.0_f32, 1.25, 1.5] {
            let k = hud_ui_k(h, dpi);
            for bag in [false, true] {
                let mut s = fixture();
                s.view.screen_w = w; s.view.screen_h = h; s.view.dpi_scale = dpi;
                s.play.bag_open = bag;
                // 小地图中心始终归最上层 Chrome，不穿透到装备/世界。
                let mr = minimap_screen_rect(w, k);
                let mp = (mr.x + mr.w * 0.5, mr.y + mr.h * 0.5);
                assert_eq!(s.hud_pointer_at(mp.0, mp.1), HudPointer::Chrome,
                    "minimap center {w}x{h} dpi={dpi} bag={bag}");
                if bag {
                    // 制作格中心必须进入配方命中，不能被大矩形 Chrome 截走。
                    let cr = render::hud::craft_row_rect(0, 0, h, dpi).unwrap();
                    let cp = (cr.x + cr.w * 0.5, cr.y + cr.h * 0.5);
                    assert!(matches!(s.hud_pointer_at(cp.0, cp.1), HudPointer::BagCraft(0)),
                        "craft {w}x{h} dpi={dpi} k={k}");
                    // 装备槽绘制/命中同一布局函数，且所有尺寸 8 行装备完整落在屏内。
                    let ar = equip_armor_rect(w, h, k, 0);
                    let ap = (ar.x + ar.w * 0.5, ar.y + ar.h * 0.5);
                    assert_eq!(s.hud_pointer_at(ap.0, ap.1), HudPointer::ArmorSlot(0));
                    let last = equip_armor_rect(w, h, k, 7);
                    assert!(last.y + last.h <= h + 0.01, "equip row7 off-screen {w}x{h} dpi={dpi} bottom={}", last.y + last.h);
                    assert!(ar.x >= 0.0 && ar.x + ar.w <= w);
                    // 原版丢弃槽绘制/命中同源：背包打开时可命中运行期垃圾桶。
                    let tr = trash_slot_rect(k, false);
                    let tp = (tr.x + tr.w * 0.5, tr.y + tr.h * 0.5);
                    assert_eq!(s.hud_pointer_at(tp.0, tp.1), HudPointer::TrashSlot,
                        "trash {w}x{h} dpi={dpi}");
                    // 背包大包围盒里的空白处不吞键。
                    let blank = (530.0 * k, 300.0 * k);
                    assert_eq!(s.hud_pointer_at(blank.0, blank.1), HudPointer::None,
                        "blank {w}x{h} dpi={dpi} at {blank:?}");
                }
                n += 1;
            }
        }
    }
    assert_eq!(n, 18);
}

#[test]
fn aim_follows_mouse_in_all_quadrants_and_cameras() {
    for (dx, dy, cam_dx, cam_dy) in [
        (180.0_f32, -120.0_f32, -200.0_f32, -80.0_f32),
        (-180.0, -110.0, 150.0, -60.0),
        (-170.0, 130.0, 90.0, 40.0),
        (170.0, 120.0, -120.0, 70.0),
    ] {
        let mut s = fixture();
        let p = s.play.player.as_mut().unwrap();
        p.inv.hotbar[0] = Some(player::ItemStack::new(ItemId::GRAPPLE, 1));
        p.inv.hotbar_sel = 0;
        let ox = p.x + player::HIT_W / 2.0;
        let oy = p.y + player::HIT_H * 0.35;
        s.camera.x += cam_dx; s.camera.y += cam_dy;
        let tx = ox + dx; let ty = oy + dy;
        let cam = (s.camera.x, s.camera.y);
        let mouse = (tr_world::screen_of(tx, cam.0), tr_world::screen_of(ty, cam.1));
        let s = run(s, 1920., 1080., mouse, true);
        let p = s.play.player.as_ref().unwrap();
        let grapple::GrapplePhase::Flying { vx, vy, .. } = p.grapple.as_ref().unwrap().phase else {
            panic!("grapple did not launch");
        };
        assert_eq!(vx.signum(), dx.signum(), "dx={dx} vx={vx}");
        assert_eq!(vy.signum(), dy.signum(), "dy={dy} vy={vy}");
        // 真实瞄准世界点与目标同象限且方向误差小。
        let aim_x = tr_world::world_of_screen(mouse.0, cam.0);
        let aim_y = tr_world::world_of_screen(mouse.1, cam.1);
        assert!((aim_x - tx).abs() < 0.01 && (aim_y - ty).abs() < 0.01);
    }
}



#[test]
fn equip_ledger_marks_only_three_armor_and_one_accessory_interactive() {
    use crate::render::hud::{equip_cell_spec, equip_cells, equip_slot_rect, hud_ui_k, EquipCellKind, HudPointer};
    let cells = equip_cells();
    assert_eq!(cells.len(), 24);
    assert_eq!(cells.len(), crate::render::hud::EQUIP_COLS * crate::render::hud::EQUIP_ROWS);
    let interactive: Vec<(usize, usize, EquipCellKind)> = cells.iter().filter(|c| c.interactable()).map(|c| (c.col, c.row, c.kind)).collect();
    assert_eq!(
        interactive,
        vec![(0, 0, EquipCellKind::Armor(0)), (0, 1, EquipCellKind::Armor(1)), (0, 2, EquipCellKind::Armor(2)), (0, 3, EquipCellKind::Accessory)],
        "运行期只建模 3 护甲 + 1 饰品，其余 20 格必须标未实现"
    );
    for c in cells {
        assert_eq!(c.cell, c.col * 8 + c.row);
        assert_eq!(equip_cell_spec(c.col, c.row), c);
        assert_eq!(c.interactable(), !matches!(c.kind, EquipCellKind::Unimplemented));
    }
    let mut s = fixture();
    s.play.bag_open = true;
    s.view.screen_w = 1920.0; s.view.screen_h = 1080.0; s.view.dpi_scale = 1.5;
    let k = hud_ui_k(1080.0, 1.5);
    for c in cells {
        let r = equip_slot_rect(1920.0, 1080.0, k, c.col, c.row);
        let hit = s.hud_pointer_at(r.x + r.w * 0.5, r.y + r.h * 0.5);
        let want = match c.kind {
            EquipCellKind::Armor(i) => HudPointer::ArmorSlot(i),
            EquipCellKind::Accessory => HudPointer::AccessorySlot,
            EquipCellKind::Unimplemented => HudPointer::EquipUnimplemented { col: c.col, row: c.row },
        };
        assert_eq!(hit, want, "装备格 {}/{} 命中必须与统一账本一致", c.col, c.row);
    }
}

#[test]
fn clicking_unimplemented_equip_cells_keeps_equipment_and_shows_hint() {
    use crate::render::hud::{equip_slot_rect, hud_ui_k, HudPointer};
    let k = hud_ui_k(1080.0, 1.5);
    let center = |col: usize, row: usize| {
        let r = equip_slot_rect(1920.0, 1080.0, k, col, row);
        (r.x + r.w * 0.5, r.y + r.h * 0.5)
    };
    for (col, row) in [(0, 4), (0, 7), (1, 0), (1, 3), (2, 0), (2, 7)] {
        let mut s = fixture();
        s.play.bag_open = true;
        s.view.screen_w = 1920.0; s.view.screen_h = 1080.0; s.view.dpi_scale = 1.5;
        {
            let p = s.play.player.as_mut().unwrap();
            p.inv.armor[0] = Some(player::ItemStack::new(ItemId::COPPER_HELMET, 1));
            p.inv.accessory = Some(player::ItemStack::new(ItemId(285), 1));
        }
        let (mx, my) = center(col, row);
        assert!(matches!(s.hud_pointer_at(mx, my), HudPointer::EquipUnimplemented { col: c, row: r } if c == col && r == row));
        let s = run(s, 1920.0, 1080.0, (mx, my), false);
        let p = s.play.player.as_ref().unwrap();
        assert!(p.inv.armor[0].is_some(), "点未实现格 {col}/{row} 不得卸下护甲");
        assert!(p.inv.accessory.is_some(), "点未实现格 {col}/{row} 不得卸下饰品");
        let want = crate::text::text(p.lang, "equip_unimplemented");
        assert_eq!(s.ui.toast, want, "未实现格 {col}/{row} 必须给出明确未实现提示");
        assert!(!want.is_empty());
    }
    // 已建模的主护甲格仍可交互：点击后确实卸下。
    let mut s = fixture();
    s.play.player.as_mut().unwrap().inv.armor[0] = Some(player::ItemStack::new(ItemId::COPPER_HELMET, 1));
    let (mx, my) = center(0, 0);
    let s = run(s, 1920.0, 1080.0, (mx, my), false);
    assert!(s.play.player.as_ref().unwrap().inv.armor[0].is_none(), "主护甲槽 0/0 仍应可卸下");
}

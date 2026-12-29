
use crate::resources::AudioKit;
fn fixture()->TerrariaState {
    let w=tr_world::World::generate(7);
    let x=tr_world::SPAWN_TX;
    let mut p=player::Player::new(x as f32*16.0,w.surface_at(x) as f32*16.0-player::HIT_H);
    p.on_ground=true; p.inv.give_starter_kit();
    let mut s=TerrariaState { ui:Default::default(),view:Default::default(),camera:Default::default(),play:Default::default(),title_world:None,render:Default::default(),audio:AudioKit{audio:spark_audio::AudioBus::silent(),sfx:sfx::SfxBank::new()},session:Default::default(),content_assets:tr_assets::content_boot::ContentAssets::empty(),game_ui:None,hud_ui:None,minimap:Default::default() };
    s.camera.x=p.x-480.0;s.camera.y=p.y-270.0;
    s.play.world=Some(w);s.play.player=Some(p);s.play.day_t=90.0;s
}
use super::*;
use spark_input::{Input,ButtonState,Key,MouseBtn};
use spark_renderer::{WindowPump2d,FrameCtx};
use tr_types::ItemId;
fn run(mut s:TerrariaState,sw:f32,sh:f32,mouse:(f32,f32),aim:bool)->TerrariaState {
    let mut r=SparkRuntime::new(); s.play.bag_open=!aim; r.insert_resource(s);register_terraria_scenes(&mut r);r.register_native(&TerrariaNativePlugin);r.load_scene(scenes::id::PLAYING);
    let mut h=r.into_host();let mut input=Input::default();input.begin_frame();input.on_cursor(mouse.0,mouse.1);
    if aim {input.on_key(Key::Q,ButtonState::Pressed)} else {input.on_mouse_button(MouseBtn::Left,ButtonState::Pressed)}
    h.simulate(&FrameCtx{input:&input,dt:1./60.,screen_w:sw,screen_h:sh,dpi_scale:1.5,timing:Default::default()});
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
    use crate::render::hud::{equip_armor_rect_bag, hud_ui_k, minimap_screen_rect, trash_slot_rect, HudPointer};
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
                    // 装备槽绘制/命中同一偏移，且 8 行装备在 720p 也完整落在屏内。
                    let ar = equip_armor_rect_bag(w, k, 0);
                    let ap = (ar.x + ar.w * 0.5, ar.y + ar.h * 0.5);
                    assert_eq!(s.hud_pointer_at(ap.0, ap.1), HudPointer::ArmorSlot(0));
                    let last = equip_armor_rect_bag(w, k, 7);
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

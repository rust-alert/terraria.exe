//! 标题 / 角色 / 世界选择 / 暂停。
//!
//! 根菜单布局对齐正版主界面：Logo、垂直文字项、左下版本号。
//! 选角界面布局对齐正版「选择玩家」：大面板列表卡 + 底栏「返回 / 新建」。

use spark_core::{Color, Rect, Vec2};
use spark_input::{Input, Key, MouseBtn};
use spark_renderer::DrawList;
use spark_widget::{label, panel};
use tr_world::PlrSummary;

use crate::resources::{Screen, TerrariaState};
use crate::title_chrome::estimate_text_w;

const ROW_H: f32 = 92.0;
const ROW_GAP: f32 = 10.0;

/// 正版主菜单文案与行为。未实装项点选后 toast，不进入假页面。
const ROOT_MENU: &[(&str, RootAction)] = &[
    ("单人模式", RootAction::SinglePlayer),
    ("多人模式", RootAction::Stub("多人模式尚未实装")),
    ("成就", RootAction::Stub("成就尚未实装")),
    ("创意工坊", RootAction::Stub("创意工坊尚未实装")),
    ("设置", RootAction::Stub("设置尚未实装")),
    ("制作人员", RootAction::Stub("制作人员尚未实装")),
    ("退出", RootAction::Exit),
];

#[derive(Debug, Clone, Copy)]
enum RootAction {
    SinglePlayer,
    Exit,
    Stub(&'static str),
}

/// 内容对照版本标签（用户安装常见为 1.4.5.8）。
const ROOT_VERSION: &str = "v1.4.5.8";

impl TerrariaState {
    pub(crate) fn hit(input: &Input, rect: Rect) -> bool {
        let (mx, my) = input.mouse_pos();
        input.mouse_pressed(MouseBtn::Left) && rect.contains(Vec2::new(mx, my))
    }

    pub(crate) fn ui_title(&mut self, input: &Input) {
        let sw = self.view.screen_w;
        let sh = self.view.screen_h;
        let (mx, my) = input.mouse_pos();
        if input.key_pressed(Key::Enter) || input.key_pressed(Key::Space) {
            self.activate_root(RootAction::SinglePlayer);
            return;
        }
        if !input.mouse_pressed(MouseBtn::Left) {
            return;
        }
        for (i, (_, action)) in ROOT_MENU.iter().enumerate() {
            if root_item_rect(sw, sh, i).contains(Vec2::new(mx, my)) {
                self.activate_root(*action);
                return;
            }
        }
    }

    fn activate_root(&mut self, action: RootAction) {
        match action {
            RootAction::SinglePlayer => match self.session.refresh_characters() {
                Ok(()) => self.ui.screen = Screen::CharacterSelect,
                Err(e) => self.set_toast(e),
            },
            RootAction::Exit => self.ui.exit = true,
            RootAction::Stub(msg) => self.set_toast(msg),
        }
    }

    pub(crate) fn ui_character_select(&mut self, input: &Input) {
        let sw = self.view.screen_w;
        let sh = self.view.screen_h;
        let list = player_list_panel(sw, sh);
        let n = self.session.characters.len().min(visible_player_rows(list.h));
        for i in 0..n {
            let row = player_row_rect(list, i);
            if Self::hit(input, player_play_rect(row)) || Self::hit(input, row) {
                self.session.selected_character = Some(i);
                match self.session.refresh_worlds() {
                    Ok(()) => {
                        self.session.selected_world = None;
                        self.ui.screen = Screen::WorldSelect;
                    }
                    Err(e) => self.set_toast(e),
                }
                return;
            }
            if Self::hit(input, player_icon_rect(row, 0))
                || Self::hit(input, player_icon_rect(row, 1))
            {
                self.set_toast("收藏 / 云存档尚未实装");
                return;
            }
            if Self::hit(input, player_icon_rect(row, 2)) {
                self.set_toast("请在正版游戏中删除角色");
                return;
            }
        }
        let (back, new_btn) = player_footer(sw, sh);
        if Self::hit(input, new_btn) {
            self.set_toast("新建角色尚未实现。请用正版游戏创建");
        }
        if Self::hit(input, back) || input.key_pressed(Key::Escape) {
            self.ui.screen = Screen::Title;
        }
    }

    pub(crate) fn ui_character_create(&mut self, input: &Input) {
        if input.key_pressed(Key::Escape)
            || input.key_pressed(Key::Enter)
            || Self::hit(input, Rect::new(40.0, self.view.screen_h - 70.0, 140.0, 44.0))
        {
            self.session.clear_draft();
            self.ui.screen = Screen::CharacterSelect;
        }
    }

    pub(crate) fn ui_world_select(&mut self, input: &Input) {
        let sw = self.view.screen_w;
        let sh = self.view.screen_h;
        let list = player_list_panel(sw, sh);
        let n = self.session.worlds.len().min(visible_player_rows(list.h));
        for i in 0..n {
            let row = player_row_rect(list, i);
            if Self::hit(input, player_play_rect(row)) || Self::hit(input, row) {
                self.session.selected_world = Some(i);
                self.start_game();
                return;
            }
        }
        let (back, new_btn) = player_footer(sw, sh);
        if Self::hit(input, new_btn) {
            self.set_toast("新建世界尚未实现。请用正版游戏创建");
        }
        if Self::hit(input, Rect::new(list.x + list.w - 120.0, list.y + list.h - 44.0, 100.0, 36.0))
            && self.session.selected_world.is_some()
        {
            self.start_game();
        }
        if Self::hit(input, back) || input.key_pressed(Key::Escape) {
            self.ui.screen = Screen::CharacterSelect;
        }
        if input.key_pressed(Key::Enter) {
            if self.session.selected_world.is_some() {
                self.start_game();
            } else {
                self.set_toast("请先选择世界");
            }
        }
    }

    pub(crate) fn ui_world_create(&mut self, input: &Input) {
        if input.key_pressed(Key::Escape)
            || input.key_pressed(Key::Enter)
            || Self::hit(input, Rect::new(40.0, self.view.screen_h - 70.0, 140.0, 44.0))
        {
            self.session.clear_draft();
            self.ui.screen = Screen::WorldSelect;
        }
    }

    pub(crate) fn ui_pause(&mut self, input: &Input) {
        let sw = self.view.screen_w;
        let sh = self.view.screen_h;
        let bx = sw * 0.5 - 130.0;
        if Self::hit(input, Rect::new(bx, sh * 0.42, 260.0, 48.0)) {
            self.ui.screen = Screen::Playing;
        }
        if Self::hit(input, Rect::new(bx, sh * 0.42 + 64.0, 260.0, 48.0)) {
            self.clear_play_session();
            self.ui.screen = Screen::Title;
        }
    }

    pub(crate) fn paint_btn(draw: &mut DrawList, x: f32, y: f32, w: f32, h: f32, text: &str) {
        let rect = Rect::new(x, y, w, h);
        draw.fill_rect(
            Rect::new(rect.x - 2.0, rect.y - 2.0, rect.w + 4.0, rect.h + 4.0),
            Color::rgb(0.45, 0.70, 0.95),
        );
        draw.fill_rect(rect, Color::rgb(0.12, 0.22, 0.38));
        let size = 22.0;
        let est_w = text.chars().count() as f32 * size * 0.55;
        let tx = rect.x + (rect.w - est_w).max(0.0) * 0.5;
        let ty = rect.y + (rect.h - size) * 0.5;
        draw.text(tx, ty, size, Color::rgb(0.92, 0.96, 1.0), text);
    }

    fn paint_menu_bg(&self, draw: &mut DrawList) {
        self.render.title_chrome
            .paint_backdrop(draw, self.view.screen_w, self.view.screen_h, self.ui.title_t);
    }

    fn paint_toast_overlay(&self, draw: &mut DrawList) {
        if self.ui.toast_t > 0.0 && !self.ui.toast.is_empty() {
            // 避开左下版本号。
            let y = if matches!(self.ui.screen, Screen::Title) {
                self.view.screen_h - 56.0
            } else {
                self.view.screen_h - 36.0
            };
            label(
                draw,
                40.0,
                y,
                14.0,
                Color::rgb(0.95, 0.85, 0.45),
                &self.ui.toast,
            );
        }
    }

    pub(crate) fn paint_title(&self, draw: &mut DrawList) {
        let sw = self.view.screen_w;
        let sh = self.view.screen_h;
        let (mx, my) = self.view.mouse;
        self.paint_menu_bg(draw);
        self.render.title_chrome.paint_logo(draw, sw, sh);

        let size = root_item_font(sh);
        for (i, (text, _)) in ROOT_MENU.iter().enumerate() {
            let rect = root_item_rect(sw, sh, i);
            let hovered = rect.contains(Vec2::new(mx, my));
            let color = if hovered {
                Color::rgb(1.0, 1.0, 0.55)
            } else {
                Color::rgba(0.88, 0.90, 0.92, 0.92)
            };
            let tw = estimate_text_w(text, size);
            let tx = rect.x + (rect.w - tw) * 0.5;
            let ty = rect.y + (rect.h - size) * 0.5;
            // 轻阴影，保证暮色背景上可读。
            draw.text(tx + 1.0, ty + 1.0, size, Color::rgba(0.0, 0.0, 0.0, 0.55), *text);
            draw.text(tx, ty, size, color, *text);
        }

        label(
            draw,
            18.0,
            sh - 28.0,
            14.0,
            Color::rgba(0.95, 0.95, 0.95, 0.9),
            ROOT_VERSION,
        );
        self.paint_toast_overlay(draw);
        self.render.title_chrome.paint_cursor(draw, mx, my);
    }

    pub(crate) fn paint_character_select(&self, draw: &mut DrawList) {
        let sw = self.view.screen_w;
        let sh = self.view.screen_h;
        self.paint_menu_bg(draw);
        // 顶栏 LOGO + 「选择玩家」条，对齐正版选角页。
        label(
            draw,
            sw * 0.5 - 120.0,
            28.0,
            44.0,
            Color::rgb(0.92, 0.96, 1.0),
            "Terraria",
        );
        let title = Rect::new(sw * 0.5 - 78.0, 88.0, 156.0, 30.0);
        draw.fill_rect(
            Rect::new(title.x - 3.0, title.y - 3.0, title.w + 6.0, title.h + 6.0),
            Color::rgb(0.12, 0.28, 0.55),
        );
        draw.fill_rect(title, Color::rgb(0.18, 0.34, 0.58));
        label(
            draw,
            title.x + 28.0,
            title.y + 5.0,
            18.0,
            Color::rgb(0.97, 0.98, 1.0),
            "选择玩家",
        );

        let list = player_list_panel(sw, sh);
        draw.fill_rect(
            Rect::new(list.x - 5.0, list.y - 5.0, list.w + 10.0, list.h + 10.0),
            Color::rgba(0.25, 0.55, 0.85, 0.28),
        );
        draw.fill_rect(list, Color::rgba(0.05, 0.10, 0.20, 0.94));

        if self.session.characters.is_empty() {
            label(
                draw,
                list.x + 24.0,
                list.y + 24.0,
                16.0,
                Color::rgb(0.7, 0.78, 0.9),
                "没有玩家存档。请先用正版游戏创建角色",
            );
        }

        let n = self.session.characters.len().min(visible_player_rows(list.h));
        for i in 0..n {
            let ch = &self.session.characters[i];
            let row = player_row_rect(list, i);
            let selected = self.session.selected_character == Some(i);
            // 行底 + 分隔线
            draw.fill_rect(
                row,
                if selected {
                    Color::rgba(0.16, 0.38, 0.34, 0.95)
                } else {
                    Color::rgba(0.09, 0.16, 0.28, 0.9)
                },
            );
            if i + 1 < n {
                draw.fill_rect(
                    Rect::new(row.x + 8.0, row.y + row.h + 3.0, row.w - 16.0, 1.0),
                    Color::rgba(0.35, 0.55, 0.75, 0.35),
                );
            }
            // 左侧角色预览框（正版是合成精灵；暂用色块占位）。
            let portrait = Rect::new(row.x + 12.0, row.y + 12.0, 56.0, 68.0);
            draw.fill_rect(
                Rect::new(portrait.x - 2.0, portrait.y - 2.0, portrait.w + 4.0, portrait.h + 4.0),
                Color::rgb(0.35, 0.55, 0.8),
            );
            draw.fill_rect(portrait, Color::rgb(0.14, 0.22, 0.34));
            // 简易小人剪影
            draw.fill_rect(
                Rect::new(portrait.x + 18.0, portrait.y + 10.0, 20.0, 18.0),
                Color::rgb(0.85, 0.72, 0.55),
            );
            draw.fill_rect(
                Rect::new(portrait.x + 14.0, portrait.y + 30.0, 28.0, 28.0),
                Color::rgb(0.35, 0.55, 0.85),
            );

            label(
                draw,
                row.x + 84.0,
                row.y + 10.0,
                22.0,
                Color::rgb(1.0, 1.0, 1.0),
                &ch.name,
            );
            if let Some(sum) = ch.summary.as_ref() {
                paint_player_card_stats(draw, row, sum);
            } else {
                label(
                    draw,
                    row.x + 84.0,
                    row.y + 40.0,
                    14.0,
                    Color::rgb(0.75, 0.55, 0.45),
                    "无法读取存档摘要",
                );
            }
            // 底行操作：播放 / 收藏 / 云 / 删除
            let labels = ["▶", "★", "☁", "🗑"];
            for (k, t) in labels.iter().enumerate() {
                let r = if k == 0 {
                    player_play_rect(row)
                } else {
                    player_icon_rect(row, k - 1)
                };
                draw.fill_rect(r, Color::rgb(0.14, 0.26, 0.40));
                label(
                    draw,
                    r.x + 7.0,
                    r.y + 3.0,
                    14.0,
                    Color::rgb(0.92, 0.95, 1.0),
                    t,
                );
            }
        }

        let (back, new_btn) = player_footer(sw, sh);
        Self::paint_btn(draw, back.x, back.y, back.w, back.h, "返回");
        Self::paint_btn(draw, new_btn.x, new_btn.y, new_btn.w, new_btn.h, "新建");
        self.paint_toast_overlay(draw);
    }

    pub(crate) fn paint_character_create(&self, draw: &mut DrawList) {
        let sw = self.view.screen_w;
        let sh = self.view.screen_h;
        self.paint_menu_bg(draw);
        label(
            draw,
            sw * 0.5 - 160.0,
            200.0,
            22.0,
            Color::rgb(0.9, 0.95, 1.0),
            "创建角色尚未实现",
        );
        Self::paint_btn(draw, 40.0, sh - 70.0, 140.0, 44.0, "返回");
        self.paint_toast_overlay(draw);
    }

    pub(crate) fn paint_world_select(&self, draw: &mut DrawList) {
        let sw = self.view.screen_w;
        let sh = self.view.screen_h;
        self.paint_menu_bg(draw);
        label(
            draw,
            sw * 0.5 - 120.0,
            36.0,
            42.0,
            Color::rgb(0.9, 0.95, 1.0),
            "Terraria",
        );
        let title = Rect::new(sw * 0.5 - 70.0, 92.0, 140.0, 28.0);
        draw.fill_rect(title, Color::rgb(0.16, 0.28, 0.48));
        label(
            draw,
            title.x + 22.0,
            title.y + 5.0,
            16.0,
            Color::rgb(0.95, 0.97, 1.0),
            "选择世界",
        );
        let who = self
            .session
            .current_character()
            .map(|c| c.name.as_str())
            .unwrap_or("?");
        label(
            draw,
            sw * 0.5 - 80.0,
            124.0,
            14.0,
            Color::rgb(0.6, 0.7, 0.85),
            &format!("玩家：{who}"),
        );

        let list = player_list_panel(sw, sh);
        draw.fill_rect(
            Rect::new(list.x - 4.0, list.y - 4.0, list.w + 8.0, list.h + 8.0),
            Color::rgba(0.2, 0.45, 0.75, 0.35),
        );
        draw.fill_rect(list, Color::rgba(0.06, 0.12, 0.22, 0.92));
        if self.session.worlds.is_empty() {
            label(
                draw,
                list.x + 24.0,
                list.y + 24.0,
                16.0,
                Color::rgb(0.7, 0.78, 0.9),
                "没有世界存档。请先用正版游戏创建世界",
            );
        }
        let n = self.session.worlds.len().min(visible_player_rows(list.h));
        for i in 0..n {
            let w = &self.session.worlds[i];
            let row = player_row_rect(list, i);
            let selected = self.session.selected_world == Some(i);
            draw.fill_rect(
                row,
                if selected {
                    Color::rgb(0.14, 0.32, 0.28)
                } else {
                    Color::rgb(0.10, 0.18, 0.30)
                },
            );
            label(
                draw,
                row.x + 20.0,
                row.y + 20.0,
                22.0,
                Color::rgb(1.0, 1.0, 1.0),
                &w.name,
            );
            label(
                draw,
                row.x + 20.0,
                row.y + 52.0,
                14.0,
                Color::rgb(0.65, 0.75, 0.9),
                "点击进入",
            );
            let play = player_play_rect(row);
            draw.fill_rect(play, Color::rgb(0.16, 0.28, 0.42));
            label(
                draw,
                play.x + 8.0,
                play.y + 4.0,
                14.0,
                Color::rgb(0.92, 0.95, 1.0),
                "▶",
            );
        }
        let (back, new_btn) = player_footer(sw, sh);
        Self::paint_btn(draw, back.x, back.y, back.w, back.h, "返回");
        Self::paint_btn(draw, new_btn.x, new_btn.y, new_btn.w, new_btn.h, "新建");
        self.paint_toast_overlay(draw);
    }

    pub(crate) fn paint_world_create(&self, draw: &mut DrawList) {
        let sw = self.view.screen_w;
        let sh = self.view.screen_h;
        self.paint_menu_bg(draw);
        label(
            draw,
            sw * 0.5 - 160.0,
            200.0,
            22.0,
            Color::rgb(0.9, 0.95, 1.0),
            "创建世界尚未实现",
        );
        Self::paint_btn(draw, 40.0, sh - 70.0, 140.0, 44.0, "返回");
        self.paint_toast_overlay(draw);
    }

    pub(crate) fn paint_pause(&self, draw: &mut DrawList) {
        let sw = self.view.screen_w;
        let sh = self.view.screen_h;
        panel(
            draw,
            Rect::new(0.0, 0.0, sw, sh),
            Color::rgba(0.0, 0.0, 0.0, 0.55),
        );
        label(
            draw,
            sw * 0.5 - 40.0,
            sh * 0.28,
            36.0,
            Color::rgb(1.0, 1.0, 1.0),
            "暂停",
        );
        let bx = sw * 0.5 - 130.0;
        Self::paint_btn(draw, bx, sh * 0.42, 260.0, 48.0, "继续");
        Self::paint_btn(draw, bx, sh * 0.42 + 64.0, 260.0, 48.0, "退出到标题");
    }
}

fn root_item_font(sh: f32) -> f32 {
    (sh * 0.038).clamp(22.0, 34.0)
}

fn root_item_rect(sw: f32, sh: f32, index: usize) -> Rect {
    let size = root_item_font(sh);
    let row_h = size + 14.0;
    let total_h = ROOT_MENU.len() as f32 * row_h;
    // Logo 下方居中，对齐正版主菜单垂直带。
    let y0 = (sh * 0.42).max(sh * 0.28).min(sh - total_h - 48.0);
    let w = (sw * 0.36).clamp(220.0, 360.0);
    Rect::new((sw - w) * 0.5, y0 + index as f32 * row_h, w, row_h)
}

fn player_list_panel(sw: f32, sh: f32) -> Rect {
    let w = (sw * 0.72).clamp(520.0, 860.0);
    let h = (sh * 0.52).clamp(280.0, 420.0);
    Rect::new((sw - w) * 0.5, 140.0, w, h)
}

fn visible_player_rows(list_h: f32) -> usize {
    ((list_h - 16.0) / (ROW_H + ROW_GAP)).floor().max(1.0) as usize
}

fn player_row_rect(list: Rect, index: usize) -> Rect {
    Rect::new(
        list.x + 12.0,
        list.y + 12.0 + index as f32 * (ROW_H + ROW_GAP),
        list.w - 24.0,
        ROW_H,
    )
}

fn player_play_rect(row: Rect) -> Rect {
    Rect::new(row.x + 72.0, row.y + ROW_H - 30.0, 32.0, 22.0)
}

fn player_icon_rect(row: Rect, index: usize) -> Rect {
    Rect::new(
        row.x + 112.0 + index as f32 * 36.0,
        row.y + ROW_H - 30.0,
        32.0,
        22.0,
    )
}

fn player_footer(sw: f32, sh: f32) -> (Rect, Rect) {
    let y = sh - 78.0;
    let w = 200.0;
    let gap = 24.0;
    let total = w * 2.0 + gap;
    let x0 = (sw - total) * 0.5;
    (
        Rect::new(x0, y, w, 48.0),
        Rect::new(x0 + w + gap, y, w, 48.0),
    )
}

fn paint_player_card_stats(draw: &mut DrawList, row: Rect, sum: &PlrSummary) {
    // 生命 / 魔力：正版在名字下方一排。
    label(
        draw,
        row.x + 84.0,
        row.y + 38.0,
        15.0,
        Color::rgb(0.95, 0.42, 0.42),
        &format!("♥ {}生命", sum.max_life),
    );
    label(
        draw,
        row.x + 220.0,
        row.y + 38.0,
        15.0,
        Color::rgb(0.45, 0.72, 1.0),
        &format!("★ {}魔力", sum.max_mana),
    );
    // 旅行模式用品红，其余白色（对齐正版选角）。
    let mode_color = if sum.difficulty == 3 {
        Color::rgb(1.0, 0.45, 0.85)
    } else {
        Color::rgb(0.92, 0.95, 1.0)
    };
    label(
        draw,
        row.x + 370.0,
        row.y + 12.0,
        18.0,
        mode_color,
        sum.difficulty_label(),
    );
    label(
        draw,
        row.x + row.w - 118.0,
        row.y + 12.0,
        18.0,
        Color::rgb(0.9, 0.93, 1.0),
        &sum.playtime_hms(),
    );
}

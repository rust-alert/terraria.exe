//! 标题 / 选角 / 选世界 / 暂停的 DrawList 装饰层。
//!
//! 交互与控件树由 [`crate::ui::GameUi`]（retained `UiRuntime`）负责。
//! 本文件只画 TitleChrome 背景、Logo 与自定义光标。
//! 标题必需资源失败时画诊断层，仍保留菜单以便退出。

use spark_renderer::DrawList;

use crate::resources::{Screen, TerrariaState};

impl TerrariaState {
    fn paint_menu_bg(&self, draw: &mut DrawList) {
        self.render.title_chrome.paint_backdrop(
            draw,
            self.view.screen_w,
            self.view.screen_h,
            self.ui.title_t,
        );
    }

    /// 菜单屏：背景 + retained UI +（标题）Logo / 光标。
    pub(crate) fn paint_menu_screen(&mut self, draw: &mut DrawList) {
        let (mx, my) = self.view.mouse;
        let sw = self.view.screen_w;
        let sh = self.view.screen_h;
        let chrome_ok = self.render.title_chrome.is_healthy();
        match self.ui.screen {
            Screen::Title => {
                if chrome_ok {
                    self.paint_menu_bg(draw);
                    self.render.title_chrome.paint_logo(draw, sw, sh);
                } else {
                    self.render.title_chrome.paint_diagnostic(draw, sw, sh);
                }
                self.game_ui.paint(draw);
                if chrome_ok {
                    self.render.title_chrome.paint_cursor(draw, mx, my);
                }
            }
            Screen::CharacterSelect
            | Screen::CharacterCreate
            | Screen::WorldSelect
            | Screen::WorldCreate => {
                if chrome_ok {
                    self.paint_menu_bg(draw);
                    self.render.title_chrome.paint_logo(draw, sw, sh);
                } else {
                    self.render.title_chrome.paint_diagnostic(draw, sw, sh);
                }
                self.render.hud_chrome.ensure(draw, &self.content_assets);
                self.game_ui
                    .paint_with_chrome(draw, &self.render.hud_chrome);
                if chrome_ok {
                    self.render.title_chrome.paint_cursor(draw, mx, my);
                }
            }
            Screen::Pause => {
                self.game_ui.paint(draw);
            }
            Screen::Playing => {}
        }
    }
}

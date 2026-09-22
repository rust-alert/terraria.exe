//! 标题 / 选角 / 选世界 / 暂停的装饰层。
//!
//! - `DrawList`：仅用于 TitleChrome / HudChrome 纹理 `ensure`（`create_texture`）
//! - `UiRenderBatch`（`HudCanvas`）：TitleChrome 远景 / Logo / Footer / toast / 光标 + retained 菜单

use spark_renderer::{DrawList, UiRenderBatch};

use crate::resources::{Screen, TerrariaState};

impl TerrariaState {
    fn paint_menu_bg(&self, batch: &mut UiRenderBatch) {
        self.render.title_chrome.paint_backdrop(
            batch,
            self.view.screen_w,
            self.view.screen_h,
            self.ui.title_t,
        );
    }

    /// 菜单屏：装饰与控件树均写入 `ui_batch`（屏幕空间，无世界相机）。
    pub(crate) fn paint_menu_screen(
        &mut self,
        draw: &mut DrawList,
        ui_batch: &mut UiRenderBatch,
    ) {
        let (mx, my) = self.view.mouse;
        let sw = self.view.screen_w;
        let sh = self.view.screen_h;
        let title_ok = self.render.title_chrome.is_healthy();

        match self.ui.screen {
            Screen::Title => {
                if title_ok {
                    self.paint_menu_bg(ui_batch);
                    self.render.title_chrome.paint_logo(ui_batch, sw, sh);
                    self.render.title_chrome.paint_footer(
                        ui_batch,
                        sw,
                        sh,
                        self.content_assets.install_version.as_deref(),
                    );
                } else {
                    self.render.title_chrome.paint_diagnostic(ui_batch, sw, sh);
                }
                if let Some(ui) = self.game_ui.as_mut() {
                    ui.paint_into(ui_batch);
                }
                self.render.title_chrome.paint_toast(
                    ui_batch,
                    sw,
                    sh,
                    &self.ui.toast,
                    self.ui.toast_t,
                );
                if title_ok {
                    self.render.title_chrome.paint_cursor(ui_batch, mx, my);
                }
            }
            Screen::CharacterSelect
            | Screen::CharacterCreate
            | Screen::WorldSelect
            | Screen::WorldCreate => {
                if title_ok {
                    self.paint_menu_bg(ui_batch);
                    self.render.title_chrome.paint_logo(ui_batch, sw, sh);
                    self.render.title_chrome.paint_footer(
                        ui_batch,
                        sw,
                        sh,
                        self.content_assets.install_version.as_deref(),
                    );
                } else {
                    // 选角/世界仍可用，但背景缺图时用诊断底，避免灰屏误判。
                    self.render.title_chrome.paint_diagnostic(ui_batch, sw, sh);
                }
                self.render.hud_chrome.ensure(draw, &self.content_assets);
                if let Some(ui) = self.game_ui.as_mut() {
                    ui.paint_with_chrome_into(ui_batch, &self.render.hud_chrome);
                }
                self.render.title_chrome.paint_toast(
                    ui_batch,
                    sw,
                    sh,
                    &self.ui.toast,
                    self.ui.toast_t,
                );
                if title_ok {
                    self.render.title_chrome.paint_cursor(ui_batch, mx, my);
                }
            }
            Screen::Pause => {
                if let Some(ui) = self.game_ui.as_mut() {
                    ui.paint_into(ui_batch);
                }
                self.render.title_chrome.paint_toast(
                    ui_batch,
                    sw,
                    sh,
                    &self.ui.toast,
                    self.ui.toast_t,
                );
            }
            Screen::Playing => {}
        }
    }
}

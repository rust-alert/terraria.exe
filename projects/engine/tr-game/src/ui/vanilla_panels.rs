//! 原版 `UIPanel` 9-slice 面板绘制（`Images/UI/PanelBackground` + `PanelBorder`）。
//!
//! `spark-widget` 的 `UiImage` 目前只做整图拉伸，不支持九宫格；这里在
//! `UiRuntime::paint_into` 之前遍历控件树，按节点 key 给菜单容器、行卡片、
//! 徽章与底部按钮画原版 28×28 alpha 蒙版 9-slice（corner=12、bar=4，
//! 对应反编译 `UIPanel._cornerSize = 12` / `_barSize = 4`），文字与图标仍由
//! retained 控件树叠在上层。

use spark_renderer::{HudCanvas, TextureId, UiRenderBatch};
use spark_types::{Color, Rect};
use spark_widget::tree::WidgetTree;
use spark_widget::WidgetId;

use crate::hud_chrome::HudChrome;
use crate::ui::components::chrome::{
    MENU_BADGE_FILL, MENU_FAVORITE_BORDER, MENU_HOVER_FILL, MENU_LIST_FILL, MENU_PANEL_BORDER,
    MENU_PANEL_FILL, MENU_ROW_BORDER, MENU_ROW_HOVER_BORDER,
};

const CORNER: f32 = 12.0;
const BAR: f32 = 4.0;
type Tex = (TextureId, f32, f32);

/// 列表行信息条/分隔线贴图（`InnerPanelBackground` 24×27、`Divider` 8×4）。
struct ListRowTex {
    inner: Option<Tex>,
    divider: Option<Tex>,
}

/// 遍历 retained 树并在 `batch` 中先画所有原版 9-slice 面板。
pub fn paint_panels(tree: &WidgetTree, chrome: &HudChrome, batch: &mut UiRenderBatch) {
    let Some(bg) = chrome.panel_background_tex() else {
        return;
    };
    let Some(border) = chrome.panel_border_tex() else {
        return;
    };
    let row_tex = ListRowTex {
        inner: chrome.inner_panel_background_tex(),
        divider: chrome.divider_tex(),
    };
    paint_node(tree, tree.root(), bg, border, &row_tex, batch);
}

fn paint_node(
    tree: &WidgetTree,
    id: WidgetId,
    bg: Tex,
    border: Tex,
    row_tex: &ListRowTex,
    batch: &mut UiRenderBatch,
) {
    let Some(node) = tree.node(id) else {
        return;
    };
    if node.state.visible {
        if let Some(key) = node.key.as_deref() {
            let rect = node.computed.rect;
            let hover = node.state.hovered
                || node.state.focused
                || node.children.iter().any(|&c| subtree_hovered(tree, c));
            match key {
                "player-list" | "world-list" => {
                    draw_panel(batch, rect, bg, border, MENU_LIST_FILL, MENU_PANEL_BORDER);
                }
                "menu-badge" => {
                    draw_panel(batch, rect, bg, border, MENU_BADGE_FILL, MENU_PANEL_BORDER);
                }
                "menu-back" | "menu-new" => {
                    let fill = if hover { MENU_HOVER_FILL } else { MENU_PANEL_FILL };
                    let edge = if hover { MENU_FAVORITE_BORDER } else { MENU_PANEL_BORDER };
                    draw_panel(batch, rect, bg, border, fill, edge);
                }
                _ if key.starts_with("char-card-") || key.starts_with("world-card-") => {
                    // 原版 `UICharacterListItem.MouseOver`：背景 (73,94,171)，边框 (89,116,213)。
                    let fill = if hover { MENU_HOVER_FILL } else { MENU_PANEL_FILL };
                    let edge = if hover {
                        MENU_ROW_HOVER_BORDER
                    } else {
                        MENU_ROW_BORDER
                    };
                    draw_panel(batch, rect, bg, border, fill, edge);
                }
                _ if key.starts_with("char-chip-") || key.starts_with("world-chip-") => {
                    if let Some(tex) = row_tex.inner {
                        three_slice_h(batch, tex, rect, 8.0);
                    }
                }
                _ if key.contains("-divider-") => {
                    if let Some(tex) = row_tex.divider {
                        batch.tex_rect(
                            tex.0,
                            Rect::new(rect.x, rect.y, rect.w, rect.h),
                            Rect::new(0.0, 0.0, 1.0, 1.0),
                            Color::rgb(1.0, 1.0, 1.0),
                        );
                    }
                }
                _ => {}
            }
        }
    }
    for &child in &node.children {
        paint_node(tree, child, bg, border, row_tex, batch);
    }
}

/// 原版 `UICharacterListItem.DrawPanel` / `UIWorldListItem.DrawPanel`：
/// 24×27 贴图横向三段（左 8、中 8 拉伸、右 8），高度保持 27。
fn three_slice_h<C: HudCanvas>(canvas: &mut C, (tex, tex_w, _tex_h): Tex, rect: Rect, cap: f32) {
    if rect.w <= 0.0 || rect.h <= 0.0 || tex_w <= 0.0 {
        return;
    }
    let c = cap.min(rect.w * 0.5);
    let u = cap / tex_w;
    let white = Color::rgb(1.0, 1.0, 1.0);
    canvas.tex_rect(tex, Rect::new(rect.x, rect.y, c, rect.h), Rect::new(0.0, 0.0, u, 1.0), white);
    canvas.tex_rect(tex, Rect::new(rect.x + c, rect.y, rect.w - c * 2.0, rect.h), Rect::new(u, 0.0, u, 1.0), white);
    canvas.tex_rect(tex, Rect::new(rect.x + rect.w - c, rect.y, c, rect.h), Rect::new(u * 2.0, 0.0, u, 1.0), white);
}

fn subtree_hovered(tree: &WidgetTree, id: WidgetId) -> bool {
    let Some(node) = tree.node(id) else {
        return false;
    };
    if node.state.hovered || node.state.focused {
        return true;
    }
    node.children.iter().any(|&c| subtree_hovered(tree, c))
}

pub(crate) fn draw_panel<C: HudCanvas>(
    canvas: &mut C,
    rect: Rect,
    background_tex: (TextureId, f32, f32),
    border_tex: (TextureId, f32, f32),
    fill: Color,
    edge: Color,
) {
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    nine_slice(canvas, background_tex, rect, fill);
    nine_slice(canvas, border_tex, rect, edge);
}

/// 把 28×28 的 9-slice 贴图铺到 `rect`：四角 12×12、四边中段 4px、中心 4×4。
/// 右/下角源矩形必须从 `tex - CORNER`（16/28）起，否则会与中段条重叠产生接缝。
pub(crate) fn nine_slice<C: HudCanvas>(
    canvas: &mut C,
    (tex, tex_w, tex_h): (TextureId, f32, f32),
    rect: Rect,
    tint: Color,
) {
    if tex_w <= 0.0 || tex_h <= 0.0 {
        return;
    }
    let c = CORNER.min(rect.w * 0.5).min(rect.h * 0.5);
    let sx = CORNER / tex_w;
    let sy = CORNER / tex_h;
    let ex = (tex_w - CORNER) / tex_w;
    let ey = (tex_h - CORNER) / tex_h;
    let bx = BAR / tex_w;
    let by = BAR / tex_h;
    let mid_w = (rect.w - c * 2.0).max(0.0);
    let mid_h = (rect.h - c * 2.0).max(0.0);
    let x0 = rect.x;
    let y0 = rect.y;
    let x1 = rect.x + c;
    let y1 = rect.y + c;
    let x2 = rect.x + rect.w - c;
    let y2 = rect.y + rect.h - c;

    // 四角。
    canvas.tex_rect(tex, Rect::new(x0, y0, c, c), Rect::new(0.0, 0.0, sx, sy), tint);
    canvas.tex_rect(tex, Rect::new(x2, y0, c, c), Rect::new(ex, 0.0, sx, sy), tint);
    canvas.tex_rect(tex, Rect::new(x0, y2, c, c), Rect::new(0.0, ey, sx, sy), tint);
    canvas.tex_rect(tex, Rect::new(x2, y2, c, c), Rect::new(ex, ey, sx, sy), tint);

    // 四边中段。
    if mid_w > 0.0 {
        canvas.tex_rect(tex, Rect::new(x1, y0, mid_w, c), Rect::new(sx, 0.0, bx, sy), tint);
        canvas.tex_rect(tex, Rect::new(x1, y2, mid_w, c), Rect::new(sx, ey, bx, sy), tint);
    }
    if mid_h > 0.0 {
        canvas.tex_rect(tex, Rect::new(x0, y1, c, mid_h), Rect::new(0.0, sy, sx, by), tint);
        canvas.tex_rect(tex, Rect::new(x2, y1, c, mid_h), Rect::new(ex, sy, sx, by), tint);
    }

    // 中心。
    if mid_w > 0.0 && mid_h > 0.0 {
        canvas.tex_rect(tex, Rect::new(x1, y1, mid_w, mid_h), Rect::new(sx, sy, bx, by), tint);
    }
}
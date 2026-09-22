//! Terraria 游戏层 UI 组件：自包含 subtree（`build`）+ 按 key 绑定（`bind`）+ `sync`。

mod bag_panel;
mod brand_toast;
mod chrome;
mod cmds;
mod hotbar_slot;
mod inv_slot;
mod map_panel;
mod menu_rows;
mod minimap_chip;
mod shop_panel;
mod vitals;

pub use bag_panel::{BagPanel, BagPanelSnap, BAG_SLOT_CAP, CRAFT_ROW_CAP};
pub use brand_toast::BrandToast;
pub use chrome::{
    bordered_list, chrome_btn, chrome_btn_sized, logo_top_pad, menu_footer_btns, menu_title_badge,
    select_panel_with_badge, text_btn, toast_label, version_label,
};
pub use cmds::*;
pub use hotbar_slot::HotbarSlot;
pub use inv_slot::InvSlotChrome;
pub use map_panel::{MapPanel, MapPanelSnap};
pub use menu_rows::{character_row_from_state, world_row_from_state};
pub use minimap_chip::MinimapChip;
pub use shop_panel::{ShopPanel, ShopPanelSnap};
pub use vitals::{VitalsChrome, VitalsSnap, heart_rows_for, vitals_from_player};

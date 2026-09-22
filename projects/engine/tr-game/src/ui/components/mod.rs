//! Terraria 游戏层 UI 组件：自包含 subtree（`build`）+ 按 key 绑定（`bind`）+ `sync`。

mod bag_panel;
mod brand_toast;
mod chrome;
mod hotbar_slot;
mod inv_slot;
mod map_panel;
mod minimap_chip;
mod shop_panel;

pub use bag_panel::{BagPanel, BagPanelSnap, BAG_SLOT_CAP, CRAFT_ROW_CAP};
pub use brand_toast::BrandToast;
pub use chrome::{chrome_btn, text_btn, toast_label};
pub use hotbar_slot::HotbarSlot;
pub use inv_slot::InvSlotChrome;
pub use map_panel::{MapPanel, MapPanelSnap};
pub use minimap_chip::MinimapChip;
pub use shop_panel::{ShopPanel, ShopPanelSnap};

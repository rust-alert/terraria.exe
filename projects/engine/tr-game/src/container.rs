//! 背包 / 箱子光标：左键拿放互换合并，右键拆半或放一，Shift 快速移动。


use tr_content::queries::{BlockQueries, ItemQueries, NpcQueries, WallQueries};

use tr_types::ItemId;

use crate::player::{HOTBAR_LEN, Inventory, ItemStack};
use tr_world::{CHEST_SLOTS, ChestContents, ChestItem, World};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotRef {
    Hotbar(usize),
    Bag(usize),
    /// 原版钱币槽 `inventory[50..54]`。
    Coins(usize),
    /// 原版弹药槽 `inventory[54..58]`。
    Ammo(usize),
    /// 木箱列表槽位（原版 40 槽，空槽同样保留位置）。
    Chest(usize),
    /// 原版 `Player.trashItem` 运行期丢弃槽。
    Trash,
}

/// 左键：空指针拾取整堆；有指针则放入 / 合并 / 互换。
pub fn click_left(
    inv: &mut Inventory,
    world: &mut World,
    chest: Option<(i32, i32)>,
    slot: SlotRef,
    cursor: &mut Option<ItemStack>,
) {
    match slot {
        SlotRef::Hotbar(i) | SlotRef::Bag(i) | SlotRef::Coins(i) | SlotRef::Ammo(i) => {
            let cell = slot_mut(inv, slot, i);
            left_on_cell(cursor, cell);
        }
        SlotRef::Trash => {
            // 原版 `Main.DrawTrashItemSlot`：空手取回垃圾；手持物品放入时先清空旧垃圾
            // （旧物永久删除），再把手中物品放进垃圾槽，光标变为空。
            if cursor.is_none() {
                *cursor = inv.trash.take();
            } else {
                inv.trash = cursor.take();
            }
        }
        SlotRef::Chest(slot) => {
            let Some((cx, cy)) = chest else {
                return;
            };
            let Some(contents) = world.chest_at(cx, cy) else {
                return;
            };
            let cell = &mut contents.slots[slot.min(CHEST_SLOTS - 1)];
            let Some(cell_item) = cell.as_ref() else {
                if let Some(held) = cursor.take() {
                    *cell = Some(ChestItem::new(held.id, held.count, held.prefix));
                }
                return;
            };
            let Some(cell_id) = cell_item.id else {
                return;
            };
            let cell_count = cell_item.count;
            let cell_prefix = cell_item.prefix;
            match cursor.take() {
                None => {
                    *cell = None;
                    *cursor = Some(ItemStack::with_metadata(
                        cell_id,
                        cell_count,
                        cell_prefix,
                        false,
                    ));
                }
                Some(held)
                    if held.id == cell_id
                        && held.prefix == cell_prefix
                        && stackable_item(held.id) =>
                {
                    if let Some(it) = cell.as_mut() {
                        it.count = it.count.saturating_add(held.count);
                    }
                }
                Some(held) => {
                    *cell = Some(ChestItem::new(held.id, held.count, held.prefix));
                    *cursor = Some(ItemStack::with_metadata(
                        cell_id,
                        cell_count,
                        cell_prefix,
                        false,
                    ));
                }
            }
        }
    }
}

/// 右键：空指针取半；有指针放入 1 个。
pub fn click_right(
    inv: &mut Inventory,
    world: &mut World,
    chest: Option<(i32, i32)>,
    slot: SlotRef,
    cursor: &mut Option<ItemStack>,
) {
    match slot {
        SlotRef::Hotbar(i) | SlotRef::Bag(i) | SlotRef::Coins(i) | SlotRef::Ammo(i) => {
            let cell = slot_mut(inv, slot, i);
            right_on_cell(cursor, cell);
        }
        // 原版垃圾槽没有右键拆分/放入语义（右键不触发丢弃）。
        SlotRef::Trash => {}
        SlotRef::Chest(slot) => {
            let Some((cx, cy)) = chest else {
                return;
            };
            let Some(contents) = world.chest_at(cx, cy) else {
                return;
            };
            let cell = &mut contents.slots[slot.min(CHEST_SLOTS - 1)];
            if let Some(held) = cursor.as_mut() {
                match cell.as_mut() {
                    None => {
                        *cell = Some(ChestItem::new(held.id, 1, held.prefix));
                    }
                    Some(it)
                        if it.id == Some(held.id)
                            && it.prefix == held.prefix
                            && stackable_item(held.id) =>
                    {
                        it.count = it.count.saturating_add(1);
                    }
                    Some(_) => return,
                }
                held.count -= 1;
                if held.count == 0 {
                    *cursor = None;
                }
                return;
            }
            let Some(it) = cell.as_ref() else {
                return;
            };
            let Some(id) = it.id else {
                return;
            };
            let half = (it.count + 1) / 2;
            let prefix = it.prefix;
            if let Some(it) = cell.as_mut() {
                it.count = it.count.saturating_sub(half);
                if it.count == 0 {
                    *cell = None;
                }
            }
            *cursor = Some(ItemStack::with_metadata(id, half, prefix, false));
        }
    }
}

/// Shift+左键：有箱则与木箱互搬；无箱则快捷栏↔背包。
pub fn click_shift(
    inv: &mut Inventory,
    world: &mut World,
    chest: Option<(i32, i32)>,
    slot: SlotRef,
) {
    match slot {
        SlotRef::Hotbar(i) => {
            let hi = i % HOTBAR_LEN;
            let Some(stack) = inv.hotbar[hi].take() else {
                return;
            };
            if let Some((cx, cy)) = chest {
                if let Some(contents) = world.chest_at(cx, cy) {
                    if let Some(left) = chest_add_stack(contents, stack) {
                        inv.hotbar[hi] = Some(left);
                    }
                } else {
                    inv.hotbar[hi] = Some(stack);
                }
            } else {
                let left = inv.add_stack(stack);
                inv.hotbar[hi] = left;
            }
        }
        SlotRef::Bag(i) => {
            if i >= inv.bag.len() {
                return;
            }
            let Some(stack) = inv.bag[i].take() else {
                return;
            };
            if let Some((cx, cy)) = chest {
                if let Some(contents) = world.chest_at(cx, cy) {
                    if let Some(left) = chest_add_stack(contents, stack) {
                        inv.bag[i] = Some(left);
                    }
                } else {
                    inv.bag[i] = Some(stack);
                }
            } else if let Some(hi) = inv.hotbar.iter().position(|s| s.is_none()) {
                inv.hotbar[hi] = Some(stack);
            } else {
                inv.bag[i] = Some(stack);
            }
        }
        SlotRef::Coins(i) | SlotRef::Ammo(i) => {
            let stack = match slot {
                SlotRef::Coins(j) if j < inv.coins.len() => inv.coins[j].take(),
                SlotRef::Ammo(j) if j < inv.ammo.len() => inv.ammo[j].take(),
                _ => return,
            };
            let Some(stack) = stack else {
                return;
            };
            if let Some((cx, cy)) = chest {
                if let Some(contents) = world.chest_at(cx, cy) {
                    let left = chest_add_stack(contents, stack.clone());
                    if left.is_some() {
                        match slot {
                            SlotRef::Coins(j) => inv.coins[j] = Some(stack),
                            SlotRef::Ammo(j) => inv.ammo[j] = Some(stack),
                            _ => {}
                        }
                    }
                } else {
                    match slot {
                        SlotRef::Coins(j) => inv.coins[j] = Some(stack),
                        SlotRef::Ammo(j) => inv.ammo[j] = Some(stack),
                        _ => {}
                    }
                }
            } else {
                let left = inv.add_stack(stack.clone());
                if let Some(left) = left {
                    match slot {
                        SlotRef::Coins(j) => inv.coins[j] = Some(left),
                        SlotRef::Ammo(j) => inv.ammo[j] = Some(left),
                        _ => {}
                    }
                }
            }
            let _ = i;
        }
        SlotRef::Trash => {}
        SlotRef::Chest(chest_slot) => {
            let Some((cx, cy)) = chest else {
                return;
            };
            let Some(contents) = world.chest_at(cx, cy) else {
                return;
            };
            let idx = chest_slot.min(CHEST_SLOTS - 1);
            let Some(item) = contents.slots.get(idx).and_then(|s| s.clone()) else {
                return;
            };
            let Some(id) = item.id else {
                return;
            };
            let stack = ItemStack::with_metadata(id, item.count, item.prefix, false);
            let left = inv.add_stack(stack);
            let remaining = left.map(|s| s.count).unwrap_or(0);
            if remaining == 0 {
                contents.slots[idx] = None;
            } else if let Some(it) = contents.slots[idx].as_mut() {
                it.count = remaining;
            }
        }
    }
}

/// 关闭面板时把光标物品塞回背包；仍装不下则返回残留供世界掉落。
pub fn absorb_cursor(inv: &mut Inventory, cursor: &mut Option<ItemStack>) -> Option<ItemStack> {
    let stack = cursor.take()?;
    inv.add_stack(stack)
}

fn stackable_item(id: ItemId) -> bool {
    !id.is_tool() && id.weapon().is_none() && !id.is_accessory()
}

fn chest_add_stack(contents: &mut ChestContents, stack: ItemStack) -> Option<ItemStack> {
    let mut rest = stack;
    for slot in contents.slots.iter_mut().flatten() {
        if slot.id == Some(rest.id) && slot.prefix == rest.prefix && stackable_item(rest.id) {
            slot.count = slot.count.saturating_add(rest.count);
            return None;
        }
    }
    for slot in contents.slots.iter_mut() {
        if slot.is_none() {
            *slot = Some(ChestItem::new(rest.id, rest.count, rest.prefix));
            return None;
        }
    }
    (rest.count > 0).then_some(rest)
}

fn slot_mut(inv: &mut Inventory, slot: SlotRef, i: usize) -> &mut Option<ItemStack> {
    match slot {
        SlotRef::Hotbar(_) => {
            let hi = i % HOTBAR_LEN;
            &mut inv.hotbar[hi]
        }
        SlotRef::Bag(_) => {
            if i >= inv.bag.len() {
                return &mut inv.trash;
            }
            &mut inv.bag[i]
        }
        SlotRef::Coins(_) => {
            let ci = i.min(inv.coins.len() - 1);
            &mut inv.coins[ci]
        }
        SlotRef::Ammo(_) => {
            let ai = i.min(inv.ammo.len() - 1);
            &mut inv.ammo[ai]
        }
        SlotRef::Chest(_) | SlotRef::Trash => unreachable!("chest/trash handled separately"),
    }
}

fn left_on_cell(cursor: &mut Option<ItemStack>, cell: &mut Option<ItemStack>) {
    match (cursor.take(), cell.take()) {
        (None, None) => {}
        (None, Some(s)) => *cursor = Some(s),
        (Some(c), None) => *cell = Some(c),
        (Some(c), Some(s)) if can_merge(&c, &s) => {
            let mut merged = s;
            merged.count = merged.count.saturating_add(c.count);
 *cell = Some(merged);
        }
        (Some(c), Some(s)) => {
 *cell = Some(c);
 *cursor = Some(s);
        }
    }
}

fn right_on_cell(cursor: &mut Option<ItemStack>, cell: &mut Option<ItemStack>) {
    match (cursor.as_mut(), cell.as_mut()) {
        (None, Some(s)) => {
            if s.count <= 1 {
 *cursor = cell.take();
                return;
            }
            let half = (s.count + 1) / 2;
            s.count -= half;
            *cursor = Some(s.split(half));
        }
        (Some(c), None) => {
 *cell = Some(c.split(1));
            c.count -= 1;
            if c.count == 0 {
 *cursor = None;
            }
        }
        (Some(c), Some(s)) if can_merge(c, s) => {
            s.count = s.count.saturating_add(1);
            c.count -= 1;
            if c.count == 0 {
 *cursor = None;
            }
        }
        _ => {}
    }
}

fn can_merge(a: &ItemStack, b: &ItemStack) -> bool {
    a.id == b.id
        && a.prefix == b.prefix
        && a.favorite == b.favorite
        && stackable_item(a.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chest_slots_keep_position_and_prefix() {
        let mut inv = Inventory::default();
        let mut world = World::generate(7);
        world.set(10, 10, tr_types::BlockId::CHEST);
        let chest = world.chest_at(10, 10).unwrap();
        chest.slots[7] = Some(ChestItem::new(ItemId::COPPER_PICK, 1, 5));
        chest.slots[20] = Some(ChestItem::new(ItemId::GEL, 3, 0));
        let mut cursor = None;

        click_left(&mut inv, &mut world, Some((10, 10)), SlotRef::Chest(20), &mut cursor);
        let held = cursor.as_ref().unwrap();
        assert_eq!(held.count, 3);
        assert_eq!(held.prefix, 0);
        assert!(world.chest_at(10, 10).unwrap().slots[20].is_none());

        click_right(&mut inv, &mut world, Some((10, 10)), SlotRef::Chest(20), &mut cursor);
        assert_eq!(cursor.as_ref().unwrap().count, 2);
        assert_eq!(world.chest_at(10, 10).unwrap().slots[20].as_ref().unwrap().count, 1);
        assert_eq!(world.chest_at(10, 10).unwrap().slots[7].as_ref().unwrap().prefix, 5);
    }

    #[test]
    fn trash_slot_keeps_last_item_and_pickup_restores_it() {
        let mut inv = Inventory::default();
        let mut world = World::generate(7);
        let mut cursor = None;
        inv.bag[0] = Some(ItemStack::new(ItemId::COPPER_PICK, 1));

        // 背包取出后放进丢弃槽：光标清空，槽内保存最后一件垃圾。
        click_left(&mut inv, &mut world, None, SlotRef::Bag(0), &mut cursor);
        assert!(cursor.is_some());
        click_left(&mut inv, &mut world, None, SlotRef::Trash, &mut cursor);
        assert!(cursor.is_none());
        assert_eq!(inv.trash.as_ref().map(|s| s.id), Some(ItemId::COPPER_PICK));

        // 空手点丢弃槽可完整取回。
        click_left(&mut inv, &mut world, None, SlotRef::Trash, &mut cursor);
        assert!(inv.trash.is_none());
        assert_eq!(cursor.as_ref().map(|s| s.id), Some(ItemId::COPPER_PICK));

        // 再放一件后拿另一件放入：旧垃圾永久销毁，光标为空，槽里只留新物品。
        click_left(&mut inv, &mut world, None, SlotRef::Trash, &mut cursor);
        cursor = Some(ItemStack::new(ItemId::COPPER_AXE, 1));
        click_left(&mut inv, &mut world, None, SlotRef::Trash, &mut cursor);
        assert!(cursor.is_none());
        assert_eq!(inv.trash.as_ref().map(|s| s.id), Some(ItemId::COPPER_AXE));
        assert_eq!(inv.get(ItemId::COPPER_PICK), 0);

        // 右键丢弃槽不触发销毁/拆分。
        click_right(&mut inv, &mut world, None, SlotRef::Trash, &mut cursor);
        assert_eq!(inv.trash.as_ref().map(|s| s.id), Some(ItemId::COPPER_AXE));
    }
}

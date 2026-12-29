//! 背包 / 箱子光标：左键拿放互换合并，右键拆半或放一，Shift 快速移动。


use tr_content::queries::{BlockQueries, ItemQueries, NpcQueries, WallQueries};

use tr_types::ItemId;

use crate::player::{HOTBAR_LEN, Inventory, ItemStack};
use tr_world::World;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotRef {
    Hotbar(usize),
    Bag(usize),
    /// 原版钱币槽 `inventory[50..54]`。
    Coins(usize),
    /// 原版弹药槽 `inventory[54..58]`。
    Ammo(usize),
    /// 木箱列表行（按当前排序后的条目下标）。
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
        SlotRef::Chest(row) => {
            let Some((cx, cy)) = chest else {
                return;
            };
            let Some(map) = world.chest_at(cx, cy) else {
                return;
            };
            let entries = chest_entries(map);
            if row >= entries.len() {
                if let Some(stack) = cursor.take() {
 *map.entry(stack.id).or_insert(0) += stack.count;
                }
                return;
            }
            let (id, n) = entries[row];
            match cursor.take() {
                None => {
                    if let Some(have) = map.get_mut(&id) {
                        let take = *have;
 *have = 0;
                        if *have == 0 {
                            map.remove(&id);
                        }
 *cursor = Some(ItemStack::new(id, take));
                    }
                }
                Some(held) if held.id == id => {
 *map.entry(id).or_insert(0) += held.count;
                }
                Some(held) => {
                    map.remove(&id);
 *map.entry(held.id).or_insert(0) += held.count;
 *cursor = Some(ItemStack::new(id, n));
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
        SlotRef::Chest(row) => {
            let Some((cx, cy)) = chest else {
                return;
            };
            let Some(map) = world.chest_at(cx, cy) else {
                return;
            };
            if let Some(held) = cursor.as_mut() {
 *map.entry(held.id).or_insert(0) += 1;
                held.count -= 1;
                if held.count == 0 {
 *cursor = None;
                }
                return;
            }
            let entries = chest_entries(map);
            if row >= entries.len() {
                return;
            }
            let (id, n) = entries[row];
            let half = (n + 1) / 2;
            if let Some(have) = map.get_mut(&id) {
 *have = have.saturating_sub(half);
                if *have == 0 {
                    map.remove(&id);
                }
            }
 *cursor = Some(ItemStack::new(id, half));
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
                if let Some(map) = world.chest_at(cx, cy) {
                    *map.entry(stack.id).or_insert(0) += stack.count;
                } else {
                    inv.hotbar[hi] = Some(stack);
                }
            } else {
                let id = stack.id;
                let left = inv.add(id, stack.count);
                if left > 0 {
                    inv.hotbar[hi] = Some(ItemStack::new(id, left));
                }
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
                if let Some(map) = world.chest_at(cx, cy) {
                    *map.entry(stack.id).or_insert(0) += stack.count;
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
                if let Some(map) = world.chest_at(cx, cy) {
                    *map.entry(stack.id).or_insert(0) += stack.count;
                } else {
                    match slot {
                        SlotRef::Coins(j) => inv.coins[j] = Some(stack),
                        SlotRef::Ammo(j) => inv.ammo[j] = Some(stack),
                        _ => {}
                    }
                }
            } else {
                let left = inv.add(stack.id, stack.count);
                if left > 0 {
                    match slot {
                        SlotRef::Coins(j) => inv.coins[j] = Some(ItemStack::new(stack.id, left)),
                        SlotRef::Ammo(j) => inv.ammo[j] = Some(ItemStack::new(stack.id, left)),
                        _ => {}
                    }
                }
            }
            let _ = i;
        }
        SlotRef::Trash => {}
        SlotRef::Chest(row) => {
            let Some((cx, cy)) = chest else {
                return;
            };
            let Some(map) = world.chest_at(cx, cy) else {
                return;
            };
            let entries = chest_entries(map);
            if row >= entries.len() {
                return;
            }
            let (id, n) = entries[row];
            map.remove(&id);
            let left = inv.add(id, n);
            if left > 0 {
                if let Some(map) = world.chest_at(cx, cy) {
                    *map.entry(id).or_insert(0) += left;
                }
            }
        }
    }
}

/// 关闭面板时把光标物品塞回背包；仍装不下则返回残留供世界掉落。
pub fn absorb_cursor(inv: &mut Inventory, cursor: &mut Option<ItemStack>) -> Option<ItemStack> {
    let Some(stack) = cursor.take() else {
        return None;
    };
    let left = inv.add(stack.id, stack.count);
    if left > 0 {
        Some(ItemStack::new(stack.id, left))
    } else {
        None
    }
}

pub fn chest_entries(map: &std::collections::HashMap<ItemId, u32>) -> Vec<(ItemId, u32)> {
    let mut v: Vec<_> = map
        .iter()
        .filter(|(_, n)| **n > 0)
        .map(|(a, b)| (*a, *b))
        .collect();
    v.sort_by_key(|(id, _)| id.0);
    v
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
 *cursor = Some(ItemStack::new(s.id, half));
        }
        (Some(c), None) => {
 *cell = Some(ItemStack::new(c.id, 1));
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
    a.id == b.id && !a.id.is_tool() && a.id.weapon().is_none() && !a.id.is_accessory()
}

#[cfg(test)]
mod tests {
    use super::*;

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

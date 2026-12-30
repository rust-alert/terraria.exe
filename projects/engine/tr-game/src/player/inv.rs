//! 装备（快捷栏 / 护甲）与背包（容量随背包道具变化）。


use tr_content::queries::{BlockQueries, ItemQueries, NpcQueries, WallQueries};

use tr_types::{ArmorSlot, ItemId};

use crate::text::{self, GameLang};

/// 穿戴护甲/饰品的结果：供 UI 事件分支使用，不依赖提示文案反推状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EquipResult {
    NotArmor,
    NotAccessory,
    MissingItem(ItemId),
    /// 旧装备无法放回背包；`armor` 区分护甲与饰品。
    BagFull { armor: bool },
    Equipped(ItemId),
    EquippedAccessory(ItemId),
}

impl EquipResult {
    pub fn message(self, lang: GameLang) -> String {
        match self {
            Self::NotArmor => text::text(lang, "not_armor").into(),
            Self::NotAccessory => text::text(lang, "not_accessory").into(),
            Self::MissingItem(id) => {
                text::fmt(lang, "missing_item", &[&text::item_name(lang, id)])
            }
            Self::BagFull { armor: true } => text::text(lang, "equip_armor_full").into(),
            Self::BagFull { armor: false } => text::text(lang, "equip_accessory_full").into(),
            Self::Equipped(id) | Self::EquippedAccessory(id) => {
                text::fmt(lang, "equipped", &[&text::item_name(lang, id)])
            }
        }
    }
}

/// 卸下装备的结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnequipResult {
    ArmorUnequipped(ItemId),
    AccessoryUnequipped(ItemId),
    BagFull { armor: bool },
}

impl UnequipResult {
    pub fn message(self, lang: GameLang) -> String {
        match self {
            Self::ArmorUnequipped(_) => text::text(lang, "unequip_armor").into(),
            Self::AccessoryUnequipped(_) => text::text(lang, "unequip_accessory").into(),
            Self::BagFull { armor: true } => text::text(lang, "unequip_armor_full").into(),
            Self::BagFull { armor: false } => text::text(lang, "unequip_accessory_full").into(),
        }
    }
}

/// 快捷栏固定格数。
pub const HOTBAR_LEN: usize = 10;
/// 原版 `Main.realInventory = 50`：热栏 10 格 + 口袋 40 格；另有钱币 4 格、弹药 4 格，共 58 槽。
pub const BAG_POCKET_SLOTS: usize = 40;
pub const COIN_SLOTS: usize = 4;
pub const AMMO_SLOTS: usize = 4;
pub const MAIN_INV_SLOTS: usize = HOTBAR_LEN + BAG_POCKET_SLOTS;
pub const TOTAL_INV_SLOTS: usize = MAIN_INV_SLOTS + COIN_SLOTS + AMMO_SLOTS;

/// 单格物品堆。原版没有耐久度；词缀与收藏标记属于物品身份，换位和保存不得丢失。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemStack {
    pub id: ItemId,
    pub count: u32,
    /// 原版物品词缀编号；本阶段玩法不必消费，但必须随物品保存。
    pub prefix: u8,
    /// 原版收藏标记，跟随物品而不是跟随槽位。
    pub favorite: bool,
}

impl ItemStack {
    pub fn new(id: ItemId, count: u32) -> Self {
        Self {
            id,
            count,
            prefix: 0,
            favorite: false,
        }
    }

    pub fn with_metadata(id: ItemId, count: u32, prefix: u8, favorite: bool) -> Self {
        Self {
            id,
            count,
            prefix,
            favorite,
        }
    }

    /// 拆分物品堆时复制词缀与收藏标记，只改变数量。
    pub fn split(&self, count: u32) -> Self {
        Self {
            count,
            ..self.clone()
        }
    }
}

/// 玩家物品：装备栏与背包分离。
#[derive(Debug, Clone)]
pub struct Inventory {
    pub hotbar: [Option<ItemStack>; HOTBAR_LEN],
    pub hotbar_sel: usize,
    /// 原版 `Player.armor[0..2]`：头 / 胸 / 腿三槽。
    pub armor: [Option<ItemStack>; 3],
    /// 饰品槽（当前单格）。
    pub accessory: Option<ItemStack>,
    /// 原版主背包口袋格 `inventory[10..50]`，固定 40 格，不随背包道具扩容。
    pub bag: [Option<ItemStack>; BAG_POCKET_SLOTS],
    /// 原版钱币槽 `inventory[50..54]`，固定 4 格。
    pub coins: [Option<ItemStack>; COIN_SLOTS],
    /// 原版弹药槽 `inventory[54..58]`，固定 4 格。
    pub ammo: [Option<ItemStack>; AMMO_SLOTS],
    /// 原版 `Player.trashItem`：仅运行期存在的丢弃槽（不写入 `.plr`，死亡/离开世界清空）。
    pub trash: Option<ItemStack>,
    /// 当前界面语言，用于装备提示等用户可见文案。
    pub lang: GameLang,
}

impl Default for Inventory {
    fn default() -> Self {
        Self {
            hotbar: std::array::from_fn(|_| None),
            hotbar_sel: 0,
            armor: std::array::from_fn(|_| None),
            accessory: None,
            bag: std::array::from_fn(|_| None),
            coins: std::array::from_fn(|_| None),
            ammo: std::array::from_fn(|_| None),
            trash: None,
            lang: GameLang::default(),
        }
    }
}

impl Inventory {
    /// 按原版 `.plr` 槽序读取全部 58 槽：热栏 0..10、口袋 10..50、钱币 50..54、弹药 54..58。
    pub fn slot_ref(&self, slot: usize) -> Option<&Option<ItemStack>> {
        match slot {
            0..=9 => self.hotbar.get(slot),
            10..=49 => self.bag.get(slot - HOTBAR_LEN),
            50..=53 => self.coins.get(slot - MAIN_INV_SLOTS),
            54..=57 => self.ammo.get(slot - MAIN_INV_SLOTS - COIN_SLOTS),
            _ => None,
        }
    }

    pub fn slot_mut_at(&mut self, slot: usize) -> Option<&mut Option<ItemStack>> {
        match slot {
            0..=9 => self.hotbar.get_mut(slot),
            10..=49 => self.bag.get_mut(slot - HOTBAR_LEN),
            50..=53 => self.coins.get_mut(slot - MAIN_INV_SLOTS),
            54..=57 => self.ammo.get_mut(slot - MAIN_INV_SLOTS - COIN_SLOTS),
            _ => None,
        }
    }

    /// 主栏（热栏 + 口袋）迭代器，不含钱币/弹药专用槽。
    pub fn main_slots(&self) -> impl Iterator<Item = &Option<ItemStack>> {
        self.hotbar.iter().chain(self.bag.iter())
    }

    /// 全部 58 槽（热栏 + 口袋 + 钱币 + 弹药）。
    pub fn all_slots(&self) -> impl Iterator<Item = &Option<ItemStack>> {
        self.hotbar
            .iter()
            .chain(self.bag.iter())
            .chain(self.coins.iter())
            .chain(self.ammo.iter())
    }

    pub(crate) fn all_slots_mut(&mut self) -> impl Iterator<Item = &mut Option<ItemStack>> {
        self.hotbar
            .iter_mut()
            .chain(self.bag.iter_mut())
            .chain(self.coins.iter_mut())
            .chain(self.ammo.iter_mut())
    }

    /// 原版新建角色初始快捷栏：铜短剑、铜镐、铜斧。已有物品时不覆盖。
    pub fn give_starter_kit(&mut self) {
        if self.hotbar.iter().any(Option::is_some) {
            return;
        }
        self.hotbar[0] = Some(ItemStack::new(ItemId::COPPER_SWORD, 1));
        self.hotbar[1] = Some(ItemStack::new(ItemId::COPPER_PICK, 1));
        self.hotbar[2] = Some(ItemStack::new(ItemId::COPPER_AXE, 1));
        self.hotbar_sel = 0;
    }

    pub fn used_bag_slots(&self) -> usize {
        self.bag.iter().filter(|s| s.is_some()).count()
    }

    pub fn get(&self, id: ItemId) -> u32 {
        let mut n = 0u32;
        for slot in self.all_slots() {
            if let Some(s) = slot {
                if s.id == id {
                    n = n.saturating_add(s.count);
                }
            }
        }
        for a in self.armor.iter().flatten() {
            if a.id == id {
                n = n.saturating_add(a.count);
            }
        }
        if let Some(a) = &self.accessory {
            if a.id == id {
                n = n.saturating_add(a.count);
            }
        }
        n
    }

    /// 热键栏优先，再背包：第一个带 `heal_amount` 的物品。
    pub fn first_heal_item(&self) -> Option<ItemId> {
        for slot in self.all_slots() {
            if let Some(s) = slot {
                if s.count > 0 && s.id.heal_amount().is_some() {
                    return Some(s.id);
                }
            }
        }
        None
    }

    /// 热键栏优先，再背包：第一个带 `mana_amount` 的物品。
    pub fn first_mana_item(&self) -> Option<ItemId> {
        for slot in self.all_slots() {
            if let Some(s) = slot {
                if s.count > 0 && s.id.mana_amount().is_some() {
                    return Some(s.id);
                }
            }
        }
        None
    }

    pub fn selected_stack(&self) -> Option<&ItemStack> {
        let i = self.hotbar_sel % HOTBAR_LEN;
        self.hotbar[i].as_ref()
    }

    pub fn selected_item(&self) -> Option<ItemId> {
        self.selected_stack().map(|s| s.id)
    }

    pub fn select_hotbar(&mut self, i: usize) {
        self.hotbar_sel = i % HOTBAR_LEN;
    }

    /// 选中含该物品的快捷栏格；若仅在背包则换入空快捷栏格。
    pub fn select_first(&mut self, id: ItemId) -> bool {
        if let Some(i) = self
            .hotbar
            .iter()
            .position(|s| s.as_ref().is_some_and(|x| x.id == id))
        {
            self.hotbar_sel = i;
            return true;
        }
        if let Some(bi) = self
            .bag
            .iter()
            .position(|s| s.as_ref().is_some_and(|x| x.id == id))
        {
            let hi = self
                .hotbar
                .iter()
                .position(|s| s.is_none())
                .unwrap_or(self.hotbar_sel % HOTBAR_LEN);
            self.swap_hotbar_bag(hi, bi);
            self.hotbar_sel = hi;
            return true;
        }
        false
    }

    /// 按完整物品身份放入，保留词缀与收藏标记；返回未放下的剩余堆。
    pub fn add_stack(&mut self, stack: ItemStack) -> Option<ItemStack> {
        if stack.count == 0 {
            return None;
        }
        if crate::coin::coin_value(stack.id).is_some() {
            let left = self.add_coins(stack.id, stack.count);
            return (left > 0).then(|| {
                let mut rest = stack;
                rest.count = left;
                rest
            });
        }
        let mut rest = stack;
        for slot in self.all_slots_mut() {
            if let Some(have) = slot.as_mut() {
                if can_stack_with(have, &rest) {
                    have.count = have.count.saturating_add(rest.count);
                    return None;
                }
            }
        }
        let preferred_hotbar = rest.id.is_tool() || rest.id.weapon().is_some();
        let place = |slots: &mut [Option<ItemStack>], rest: &mut ItemStack| {
            if rest.count == 0 {
                return;
            }
            for slot in slots.iter_mut() {
                if slot.is_none() {
                    *slot = Some(rest.clone());
                    rest.count = 0;
                    return;
                }
            }
        };
        if preferred_hotbar {
            place(&mut self.hotbar, &mut rest);
            place(&mut self.bag, &mut rest);
        } else {
            place(&mut self.bag, &mut rest);
            place(&mut self.hotbar, &mut rest);
        }
        (rest.count > 0).then_some(rest)
    }

    /// 尝试加入物品；返回未能装下的数量。
    pub fn add(&mut self, id: ItemId, mut n: u32) -> u32 {
        if n == 0 {
            return 0;
        }
        if crate::coin::coin_value(id).is_some() {
            return self.add_coins(id, n);
        }
        n = self.merge_into_existing(id, n);
        if n == 0 {
            return 0;
        }
        // 工具优先空快捷栏，材料优先空背包（原版固定 10+40 主栏）。
        if id.is_tool() || id.weapon().is_some() {
            n = fill_empty_slots(&mut self.hotbar, id, n);
            n = fill_empty_slots(&mut self.bag, id, n);
        } else {
            n = fill_empty_slots(&mut self.bag, id, n);
            n = fill_empty_slots(&mut self.hotbar, id, n);
        }
        n
    }

    /// 拾取/加入硬币：按原版 `Player.DoCoins` 100 进制自动进位，单格最多 100 枚。
    /// 返回未能放入的原始硬币枚数。
    pub fn add_coins(&mut self, id: ItemId, n: u32) -> u32 {
        use crate::coin::{COIN_STACK_MAX, coin_value};

        let Some(unit) = coin_value(id) else {
            return n;
        };
        if n == 0 {
            return 0;
        }

        #[derive(Clone, Copy)]
        enum CoinSlotLoc {
            Hotbar(usize),
            Bag(usize),
            Coins(usize),
        }
        let mut coin_slots = Vec::new();
        let mut empty_slots = Vec::new();
        let mut current = 0u64;
        for (i, slot) in self.hotbar.iter().enumerate() {
            match slot {
                Some(s) if coin_value(s.id).is_some() => {
                    current = current.saturating_add(
                        coin_value(s.id).unwrap_or(0).saturating_mul(s.count as u64),
                    );
                    coin_slots.push(CoinSlotLoc::Hotbar(i));
                }
                None => empty_slots.push(CoinSlotLoc::Hotbar(i)),
                _ => {}
            }
        }
        for (i, slot) in self.bag.iter().enumerate() {
            match slot {
                Some(s) if coin_value(s.id).is_some() => {
                    current = current.saturating_add(
                        coin_value(s.id).unwrap_or(0).saturating_mul(s.count as u64),
                    );
                    coin_slots.push(CoinSlotLoc::Bag(i));
                }
                None => empty_slots.push(CoinSlotLoc::Bag(i)),
                _ => {}
            }
        }
        // 原版钱币槽 `inventory[50..54]` 优先接收自动拾取的钱币并参与进位。
        for i in 0..COIN_SLOTS {
            match &self.coins[i] {
                Some(s) if coin_value(s.id).is_some() => {
                    current = current.saturating_add(
                        coin_value(s.id).unwrap_or(0).saturating_mul(s.count as u64),
                    );
                    coin_slots.push(CoinSlotLoc::Coins(i));
                }
                None => empty_slots.push(CoinSlotLoc::Coins(i)),
                _ => {}
            }
        }
        // 钱币槽先写，其余空格只在钱币槽不够时作为溢出目标。
        empty_slots.sort_by_key(|loc| match loc {
            CoinSlotLoc::Coins(_) => 0,
            _ => 1,
        });
        let available = coin_slots.len() + empty_slots.len();
        let incoming = unit.saturating_mul(n as u64);
        let accepted_units = if coin_stacks_needed(current + incoming, COIN_STACK_MAX) <= available {
            n
        } else {
            // 空格不够时尽量多收，余量按原币种退回世界。
            let mut lo = 0u32;
            let mut hi = n;
            while lo < hi {
                let mid = lo + (hi - lo + 1) / 2;
                let total = current.saturating_add(unit.saturating_mul(mid as u64));
                if coin_stacks_needed(total, COIN_STACK_MAX) <= available {
                    lo = mid;
                } else {
                    hi = mid - 1;
                }
            }
            lo
        };
        if accepted_units == 0 {
            return n;
        }
        let total = current + unit * accepted_units as u64;

        for &loc in &coin_slots {
            match loc {
                CoinSlotLoc::Hotbar(i) => self.hotbar[i] = None,
                CoinSlotLoc::Bag(i) => self.bag[i] = None,
                CoinSlotLoc::Coins(i) => self.coins[i] = None,
            }
        }
        // 规范面额：铂金/金/银/铜，每格最多 100。
        let mut stacks = Vec::new();
        let mut rem = total;
        for (value, coin) in [
            (1_000_000u64, ItemId::PLATINUM_COIN),
            (10_000, ItemId::GOLD_COIN),
            (100, ItemId::SILVER_COIN),
            (1, ItemId::COPPER_COIN),
        ] {
            let mut count = rem / value;
            rem %= value;
            while count > 0 {
                let take = count.min(COIN_STACK_MAX as u64) as u32;
                stacks.push(ItemStack::new(coin, take));
                count -= take as u64;
            }
        }
        let mut targets = coin_slots.into_iter().chain(empty_slots.into_iter());
        for stack in stacks {
            let Some(loc) = targets.next() else {
                break;
            };
            match loc {
                CoinSlotLoc::Hotbar(i) => self.hotbar[i] = Some(stack),
                CoinSlotLoc::Bag(i) => self.bag[i] = Some(stack),
                CoinSlotLoc::Coins(i) => self.coins[i] = Some(stack),
            }
        }
        n - accepted_units
    }

    fn merge_into_existing(&mut self, id: ItemId, mut n: u32) -> u32 {
        for slot in self.all_slots_mut() {
            if n == 0 {
                break;
            }
            if let Some(s) = slot {
                if s.id == id && s.prefix == 0 && !s.favorite {
                    s.count = s.count.saturating_add(n);
                    n = 0;
                }
            }
        }
        n
    }

    pub fn try_take(&mut self, id: ItemId, mut n: u32) -> bool {
        if self.get(id) < n {
            return false;
        }
        // 先背包后快捷栏，护甲最后（一般不从护甲扣材料）。
        n = Self::take_from_slots(&mut self.bag, id, n);
        n = Self::take_from_slots(&mut self.hotbar, id, n);
        n = Self::take_from_slots(&mut self.coins, id, n);
        n = Self::take_from_slots(&mut self.ammo, id, n);
        for slot in self.armor.iter_mut() {
            if n == 0 {
                break;
            }
            if let Some(a) = slot {
                if a.id == id {
                    let use_n = n.min(a.count);
                    a.count -= use_n;
                    n -= use_n;
                    if a.count == 0 {
                        *slot = None;
                    }
                }
            }
        }
        if n > 0 {
            if let Some(a) = &mut self.accessory {
                if a.id == id {
                    let use_n = n.min(a.count);
                    a.count -= use_n;
                    n -= use_n;
                    if a.count == 0 {
                        self.accessory = None;
                    }
                }
            }
        }
        debug_assert!(n == 0);
        true
    }

    fn take_from_slots(slots: &mut [Option<ItemStack>], id: ItemId, mut n: u32) -> u32 {
        for slot in slots.iter_mut() {
            if n == 0 {
                break;
            }
            let clear = if let Some(s) = slot.as_mut() {
                if s.id == id {
                    let use_n = n.min(s.count);
                    s.count -= use_n;
                    n -= use_n;
                    s.count == 0
                } else {
                    false
                }
            } else {
                false
            };
            if clear {
 *slot = None;
            }
        }
        n
    }

    pub fn can_pay(&self, inputs: &[(ItemId, u32)]) -> bool {
        inputs.iter().all(|(id, n)| self.get(*id) >= *n)
    }

    pub fn pay(&mut self, inputs: &[(ItemId, u32)]) -> bool {
        if !self.can_pay(inputs) {
            return false;
        }
        for (id, n) in inputs {
            let _ = self.try_take(*id, *n);
        }
        true
    }

    pub fn clear(&mut self) {
        self.hotbar = std::array::from_fn(|_| None);
        self.armor = std::array::from_fn(|_| None);
        self.accessory = None;
        self.bag = std::array::from_fn(|_| None);
        self.coins = std::array::from_fn(|_| None);
        self.ammo = std::array::from_fn(|_| None);
        self.trash = None;
    }

    pub fn set_language(&mut self, lang: GameLang) {
        self.lang = lang;
    }

    /// 按原版 `headSlot` / `bodySlot` / `legSlot` 把护甲穿到对应槽；同部位旧件回背包。
    pub fn equip_armor_result(&mut self, id: ItemId) -> EquipResult {
        let Some(slot) = id.armor_slot() else {
            return EquipResult::NotArmor;
        };
        let idx = slot.index();
        let carried = self
            .all_slots()
            .flatten()
            .filter(|s| s.id == id)
            .map(|s| s.count)
            .sum::<u32>();
        if carried == 0 {
            return EquipResult::MissingItem(id);
        }
        // 仅从快捷栏/背包扣除新护甲，不从装备槽里“左手倒右手”。
        let mut need = 1u32;
        need = Self::take_from_slots(&mut self.bag, id, need);
        need = Self::take_from_slots(&mut self.hotbar, id, need);
        need = Self::take_from_slots(&mut self.coins, id, need);
        need = Self::take_from_slots(&mut self.ammo, id, need);
        if need > 0 {
            return EquipResult::MissingItem(id);
        }
        if let Some(old) = self.armor[idx].take() {
            let left = self.add(old.id, old.count);
            if left > 0 {
                // 装不下旧甲则复原。
                let _ = self.add(id, 1);
                self.armor[idx] = Some(old);
                return EquipResult::BagFull { armor: true };
            }
        }
        self.armor[idx] = Some(ItemStack::new(id, 1));
        EquipResult::Equipped(id)
    }

    /// 旧文本接口：保留给既有调用方与测试，内部走结构化结果。
    pub fn equip_armor(&mut self, id: ItemId) -> Option<String> {
        let lang = self.lang;
        Some(self.equip_armor_result(id).message(lang))
    }

    /// 当前身上是否有任意护甲件。
    pub fn has_armor(&self) -> bool {
        self.armor.iter().any(Option::is_some)
    }

    /// 已穿戴护甲的总防御（原版 `Player.statDefense` 的装备部分）。
    pub fn armor_defense(&self) -> f32 {
        self.armor
            .iter()
            .flatten()
            .map(|s| s.id.defense_value() as f32)
            .sum()
    }

    /// 三槽护套对应的原版槽位；供 UI 定位槽位。
    pub fn armor_slot_index(slot: ArmorSlot) -> usize {
        slot.index()
    }

    /// 装备饰品到饰品槽。
    pub fn equip_accessory_result(&mut self, id: ItemId) -> EquipResult {
        if !id.is_accessory() {
            return EquipResult::NotAccessory;
        }
        if self.get(id) == 0 {
            return EquipResult::MissingItem(id);
        }
        if let Some(old) = self.accessory.take() {
            let left = self.add(old.id, old.count);
            if left > 0 {
                self.accessory = Some(old);
                return EquipResult::BagFull { armor: false };
            }
        }
        if !self.try_take(id, 1) {
            return EquipResult::MissingItem(id);
        }
        self.accessory = Some(ItemStack::new(id, 1));
        EquipResult::EquippedAccessory(id)
    }

    pub fn equip_accessory(&mut self, id: ItemId) -> Option<String> {
        let lang = self.lang;
        Some(self.equip_accessory_result(id).message(lang))
    }

    /// 卸下指定护甲槽；空槽返回 `None`。
    pub fn unequip_armor_result(&mut self, slot: usize) -> Option<UnequipResult> {
        let stack = self.armor.get_mut(slot)?.take()?;
        let left = self.add(stack.id, stack.count);
        if left > 0 {
            self.armor[slot] = Some(ItemStack::new(stack.id, left));
            return Some(UnequipResult::BagFull { armor: true });
        }
        Some(UnequipResult::ArmorUnequipped(stack.id))
    }

    /// 卸下饰品；空槽返回 `None`。
    pub fn unequip_accessory_result(&mut self) -> Option<UnequipResult> {
        let stack = self.accessory.take()?;
        let left = self.add(stack.id, stack.count);
        if left > 0 {
            self.accessory = Some(ItemStack::new(stack.id, left));
            return Some(UnequipResult::BagFull { armor: false });
        }
        Some(UnequipResult::AccessoryUnequipped(stack.id))
    }

    pub fn has_cloud_jump(&self) -> bool {
        self.accessory
            .as_ref()
            .is_some_and(|a| a.id == ItemId::CLOUD_BOTTLE)
    }

    /// 快捷栏与背包格互换。
    pub fn swap_hotbar_bag(&mut self, hot_i: usize, bag_i: usize) {
        let hi = hot_i % HOTBAR_LEN;
        if bag_i >= BAG_POCKET_SLOTS {
            return;
        }
        let tmp = self.hotbar[hi].take();
        self.hotbar[hi] = self.bag[bag_i].take();
        self.bag[bag_i] = tmp;
    }

    pub fn entries(&self) -> Vec<(ItemId, u32)> {
        let mut map = std::collections::BTreeMap::new();
        for slot in self.all_slots() {
            if let Some(s) = slot {
 *map.entry(s.id.0).or_insert(0u32) += s.count;
            }
        }
        for a in self.armor.iter().flatten() {
            *map.entry(a.id.0).or_insert(0u32) += a.count;
        }
        if let Some(a) = &self.accessory {
 *map.entry(a.id.0).or_insert(0u32) += a.count;
        }
        map.into_iter().map(|(id, n)| (ItemId(id), n)).collect()
    }

    pub fn summary_line(&self) -> String {
        self.entries()
            .into_iter()
            .map(|(id, n)| format!("{} {}", id.label(), n))
            .collect::<Vec<_>>()
            .join("  ")
    }

    /// 存档：快捷栏。
    pub fn encode_hotbar(&self) -> String {
        self.hotbar
            .iter()
            .map(encode_stack)
            .collect::<Vec<_>>()
            .join(",")
    }

    /// 会话快照 `bag=`：保持原 48 项格式（口袋 40 + 钱币 4 + 弹药 4），与旧快照兼容。
    pub fn encode_bag(&self) -> String {
        self.bag
            .iter()
            .chain(self.coins.iter())
            .chain(self.ammo.iter())
            .map(encode_stack)
            .collect::<Vec<_>>()
            .join(",")
    }

    /// 存档：头/胸/腿三槽，`-` 表空槽。
    pub fn encode_armor(&self) -> String {
        self.armor
            .iter()
            .map(encode_stack)
            .collect::<Vec<_>>()
            .join(",")
    }

    pub fn encode_accessory(&self) -> String {
        encode_stack(&self.accessory)
    }

    /// 旧会话快照里的物品号仍是夹具编号。
    pub fn migrate_fixture_items(&mut self) {
        let map = |s: &mut ItemStack| {
            s.id = ItemId::from_fixture_id(s.id.0);
        };
        for slot in self.all_slots_mut().flatten() {
            map(slot);
        }
        for s in self.armor.iter_mut().flatten() {
            map(s);
        }
        if let Some(s) = self.accessory.as_mut() {
            map(s);
        }
        if let Some(s) = self.trash.as_mut() {
            map(s);
        }
    }

    pub fn load_hotbar(&mut self, raw: &str) {
        self.hotbar = std::array::from_fn(|_| None);
        for (i, part) in raw.split(',').enumerate() {
            if i >= HOTBAR_LEN {
                break;
            }
            self.hotbar[i] = parse_stack(part);
        }
    }

    pub fn load_bag(&mut self, raw: &str) {
        self.bag = std::array::from_fn(|_| None);
        self.coins = std::array::from_fn(|_| None);
        self.ammo = std::array::from_fn(|_| None);
        for (i, part) in raw.split(',').filter(|s| !s.is_empty()).enumerate() {
            match i {
                0..=39 => self.bag[i] = parse_stack(part),
                40..=43 => self.coins[i - 40] = parse_stack(part),
                44..=47 => self.ammo[i - 44] = parse_stack(part),
                _ => break,
            }
        }
    }

    /// 读取护甲槽：新格式为头/胸/腿三格；旧单件格式按物品部位自动落槽。
    pub fn load_armor(&mut self, raw: &str) {
        self.armor = std::array::from_fn(|_| None);
        if raw.is_empty() {
            return;
        }
        let parts: Vec<&str> = raw.split(',').collect();
        if parts.len() >= 3 {
            for (i, part) in parts.iter().take(3).enumerate() {
                self.armor[i] = parse_stack(part);
            }
            return;
        }
        if let Some(old) = parse_stack(parts[0]) {
            let idx = old
                .id
                .armor_slot()
                .map(ArmorSlot::index)
                .unwrap_or(old.id.0 as usize % 3);
            self.armor[idx] = Some(old);
        }
    }

    pub fn load_accessory(&mut self, raw: &str) {
        self.accessory = if raw.is_empty() {
            None
        } else {
            parse_stack(raw)
        };
    }
}

fn can_stack_with(a: &ItemStack, b: &ItemStack) -> bool {
    a.id == b.id
        && a.prefix == b.prefix
        && a.favorite == b.favorite
        && !a.id.is_tool()
        && a.id.weapon().is_none()
        && !a.id.is_accessory()
}

fn coin_stacks_needed(total: u64, max_stack: u32) -> usize {
    let mut rem = total;
    let mut slots = 0usize;
    for value in [1_000_000u64, 10_000, 100, 1] {
        let count = rem / value;
        rem %= value;
        if count > 0 {
            slots += count.div_ceil(max_stack as u64) as usize;
        }
    }
    slots
}

fn fill_empty_slots(slots: &mut [Option<ItemStack>], id: ItemId, mut n: u32) -> u32 {
    for slot in slots.iter_mut() {
        if n == 0 {
            break;
        }
        if slot.is_none() {
 *slot = Some(ItemStack::new(id, n));
            n = 0;
        }
    }
    n
}

fn encode_stack(slot: &Option<ItemStack>) -> String {
    match slot {
        None => "-".to_string(),
        Some(s) => format!("{}:{}:{}:{}", s.id.0, s.count, s.prefix, u8::from(s.favorite)),
    }
}

fn parse_stack(part: &str) -> Option<ItemStack> {
    if part == "-" || part.is_empty() {
        return None;
    }
    let mut it = part.split(':');
    let id = ItemId(it.next()?.parse().ok()?);
    let count: u32 = it.next()?.parse().ok()?;
    if count == 0 {
        return None;
    }
    let prefix = it
        .next()
        .and_then(|v| v.parse::<u8>().ok())
        .unwrap_or(0);
    let favorite = it
        .next()
        .and_then(|v| v.parse::<u32>().ok())
        .map(|v| v != 0)
        .unwrap_or(false);
    Some(ItemStack::with_metadata(id, count, prefix, favorite))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coins_carry_at_hundred_through_all_denominations() {
        let mut inv = Inventory::default();
        assert_eq!(inv.add_coins(ItemId::COPPER_COIN, 100), 0);
        assert_eq!(inv.get(ItemId::COPPER_COIN), 0);
        assert_eq!(inv.get(ItemId::SILVER_COIN), 1);

        assert_eq!(inv.add_coins(ItemId::SILVER_COIN, 99), 0);
        assert_eq!(inv.get(ItemId::GOLD_COIN), 1);
        assert_eq!(inv.get(ItemId::SILVER_COIN), 0);

        assert_eq!(inv.add_coins(ItemId::GOLD_COIN, 99), 0);
        assert_eq!(inv.get(ItemId::GOLD_COIN), 0);
        assert_eq!(inv.get(ItemId::PLATINUM_COIN), 1);
    }

    #[test]
    fn coins_consolidate_mixed_stacks_with_vanilla_stacking() {
        let mut inv = Inventory::default();
        inv.coins[0] = Some(ItemStack::new(ItemId::COPPER_COIN, 60));
        // 60 + 90 = 150 铜币 → 1 银币 + 50 铜币。
        assert_eq!(inv.add(ItemId::COPPER_COIN, 90), 0);
        assert_eq!(inv.get(ItemId::SILVER_COIN), 1);
        assert_eq!(inv.get(ItemId::COPPER_COIN), 50);
        assert_eq!(crate::shop::coins_total(&inv), 150);
        for slot in inv.all_slots().flatten() {
            if crate::coin::coin_value(slot.id).is_some() {
                assert!(slot.count <= crate::coin::COIN_STACK_MAX);
            }
        }
    }

    #[test]
    fn coin_add_returns_unstored_remainder_when_slots_are_full() {
        let mut inv = Inventory::default();
        for slot in inv.all_slots_mut() {
            *slot = Some(ItemStack::new(ItemId::DIRT, 1));
        }
        assert_eq!(inv.add_coins(ItemId::COPPER_COIN, 150), 150);
        assert_eq!(crate::shop::coins_total(&inv), 0);

        inv.coins[0] = None;
        // 只剩 1 个钱币槽：原版按面额规范进位后需要 2 个槽（4 银 + 50 铜），
        // 单槽最多容纳 100 铜币等值（此处即 1 银），450 枚收 100 退 350。
        assert_eq!(inv.add_coins(ItemId::COPPER_COIN, 450), 350);
        assert_eq!(inv.get(ItemId::SILVER_COIN), 1);
        assert_eq!(inv.get(ItemId::COPPER_COIN), 0);
        assert_eq!(crate::shop::coins_total(&inv), 100);
    }

    #[test]
    fn item_metadata_survives_split_and_add_stack() {
        let stack = ItemStack::with_metadata(ItemId::COPPER_SWORD, 1, 7, true);
        assert_eq!(stack.prefix, 7);
        assert!(stack.favorite);

        let mut inv = Inventory::default();
        let left = inv.add_stack(stack.clone());
        assert!(left.is_none());
        let stored = inv.hotbar[0].as_ref().unwrap();
        assert_eq!(stored.prefix, 7);
        assert!(stored.favorite);

        let split = stack.split(1);
        assert_eq!(split.count, 1);
        assert_eq!(split.prefix, 7);
        assert!(split.favorite);
    }

    #[test]
    fn inventory_layout_matches_vanilla_58_slots() {
        let mut inv = Inventory::default();
        assert_eq!(inv.bag.len(), BAG_POCKET_SLOTS);
        assert_eq!(inv.coins.len(), 4);
        assert_eq!(inv.ammo.len(), 4);
        assert_eq!(TOTAL_INV_SLOTS, 58);
        inv.hotbar[9] = Some(ItemStack::new(ItemId::COPPER_SWORD, 1));
        inv.bag[0] = Some(ItemStack::new(ItemId::DIRT, 2));
        inv.bag[39] = Some(ItemStack::new(ItemId::STONE, 3));
        inv.coins[3] = Some(ItemStack::new(ItemId::GOLD_COIN, 4));
        inv.ammo[2] = Some(ItemStack::new(ItemId::WOOD_ARROW, 5));
        assert_eq!(inv.slot_ref(9).unwrap().as_ref().unwrap().id, ItemId::COPPER_SWORD);
        assert_eq!(inv.slot_ref(10).unwrap().as_ref().unwrap().id, ItemId::DIRT);
        assert_eq!(inv.slot_ref(49).unwrap().as_ref().unwrap().id, ItemId::STONE);
        assert_eq!(inv.slot_ref(53).unwrap().as_ref().unwrap().id, ItemId::GOLD_COIN);
        assert_eq!(inv.slot_ref(52), Some(&None));
        assert_eq!(inv.slot_ref(56).unwrap().as_ref().unwrap().id, ItemId::WOOD_ARROW);
        assert_eq!(inv.slot_ref(58), None);
        // 快照编码仍保留 40+4+4=48 项旧格式，能无损还原。
        let raw = inv.encode_bag();
        assert_eq!(raw.split(',').count(), 48);
        let mut loaded = Inventory::default();
        loaded.load_bag(&raw);
        assert_eq!(loaded.bag, inv.bag);
        assert_eq!(loaded.coins, inv.coins);
        assert_eq!(loaded.ammo, inv.ammo);
    }
}

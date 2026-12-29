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
/// 无背包道具时的口袋底数。
pub const BAG_POCKET_SLOTS: usize = 8;

/// 单格物品堆。原版没有耐久度，这里只保留物品身份和数量。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemStack {
    pub id: ItemId,
    pub count: u32,
}

impl ItemStack {
    pub fn new(id: ItemId, count: u32) -> Self {
        Self { id, count }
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
    pub bag: Vec<Option<ItemStack>>,
    /// 原版 `Player.trashItem`：仅运行期存在的丢弃槽（不写入 `.plr`，死亡/离开世界清空）。
    pub trash: Option<ItemStack>,
    /// 当前界面语言，用于装备提示等用户可见文案。
    pub lang: GameLang,
}

impl Default for Inventory {
    fn default() -> Self {
        let mut inv = Self {
            hotbar: std::array::from_fn(|_| None),
            hotbar_sel: 0,
            armor: std::array::from_fn(|_| None),
            accessory: None,
            bag: Vec::new(),
            trash: None,
            lang: GameLang::default(),
        };
        inv.sync_bag_len();
        inv
    }
}

impl Inventory {
    /// 当前背包容量（口袋 + 持有背包道具加成）。
    pub fn bag_capacity(&self) -> usize {
        let mut bonus = 0u32;
        for slot in self.hotbar.iter().chain(self.bag.iter()) {
            if let Some(stack) = slot {
                bonus =
                    bonus.saturating_add(stack.id.bag_bonus_slots().saturating_mul(stack.count));
            }
        }
        BAG_POCKET_SLOTS.saturating_add(bonus as usize)
    }

    pub fn sync_bag_len(&mut self) {
        let cap = self.bag_capacity();
        if self.bag.len() < cap {
            self.bag.resize(cap, None);
        } else if self.bag.len() > cap {
            // 只在尾部空格时收缩；有物则保持，等腾空后再缩。
            while self.bag.len() > cap && self.bag.last().is_some_and(|s| s.is_none()) {
                self.bag.pop();
            }
        }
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
        for slot in self.hotbar.iter().chain(self.bag.iter()) {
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
        for slot in self.hotbar.iter().chain(self.bag.iter()) {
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
        for slot in self.hotbar.iter().chain(self.bag.iter()) {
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

    /// 尝试加入物品；返回未能装下的数量。
    pub fn add(&mut self, id: ItemId, mut n: u32) -> u32 {
        if n == 0 {
            return 0;
        }
        if crate::coin::coin_value(id).is_some() {
            return self.add_coins(id, n);
        }
        self.sync_bag_len();
        n = self.merge_into_existing(id, n);
        if n == 0 {
            self.sync_bag_len();
            return 0;
        }
        // 工具优先空快捷栏，材料优先空背包。
        if id.is_tool() || id.weapon().is_some() {
            n = fill_empty_slots(&mut self.hotbar, id, n);
            self.sync_bag_len();
            n = fill_empty_slots(&mut self.bag, id, n);
        } else {
            self.sync_bag_len();
            n = fill_empty_slots(&mut self.bag, id, n);
            n = fill_empty_slots(&mut self.hotbar, id, n);
        }
        self.sync_bag_len();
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
        self.sync_bag_len();

        #[derive(Clone, Copy)]
        enum CoinSlotLoc {
            Hotbar(usize),
            Bag(usize),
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
            }
        }
        self.sync_bag_len();
        n - accepted_units
    }

    fn merge_into_existing(&mut self, id: ItemId, mut n: u32) -> u32 {
        for slot in self.hotbar.iter_mut().chain(self.bag.iter_mut()) {
            if n == 0 {
                break;
            }
            if let Some(s) = slot {
                if s.id == id {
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
        self.sync_bag_len();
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
        self.bag.clear();
        self.trash = None;
        self.sync_bag_len();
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
            .hotbar
            .iter()
            .chain(self.bag.iter())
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
        if bag_i >= self.bag.len() {
            return;
        }
        let tmp = self.hotbar[hi].take();
        self.hotbar[hi] = self.bag[bag_i].take();
        self.bag[bag_i] = tmp;
        self.sync_bag_len();
    }

    pub fn entries(&self) -> Vec<(ItemId, u32)> {
        let mut map = std::collections::BTreeMap::new();
        for slot in self.hotbar.iter().chain(self.bag.iter()) {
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
            .map(|s| match s {
                None => "-".into(),
                Some(s) => format!("{}:{}", s.id.0, s.count),
            })
            .collect::<Vec<_>>()
            .join(",")
    }

    pub fn encode_bag(&self) -> String {
        self.bag
            .iter()
            .map(|s| match s {
                None => "-".into(),
                Some(s) => format!("{}:{}", s.id.0, s.count),
            })
            .collect::<Vec<_>>()
            .join(",")
    }

    /// 存档：头/胸/腿三槽，`-` 表空槽。
    pub fn encode_armor(&self) -> String {
        self.armor
            .iter()
            .map(|s| match s {
                None => "-".into(),
                Some(s) => format!("{}:{}", s.id.0, s.count),
            })
            .collect::<Vec<_>>()
            .join(",")
    }

    pub fn encode_accessory(&self) -> String {
        match &self.accessory {
            None => String::new(),
            Some(s) => format!("{}:{}", s.id.0, s.count),
        }
    }

    /// 旧会话快照里的物品号仍是夹具编号。
    pub fn migrate_fixture_items(&mut self) {
        let map = |s: &mut ItemStack| {
            s.id = ItemId::from_fixture_id(s.id.0);
        };
        for slot in self.hotbar.iter_mut().flatten() {
            map(slot);
        }
        for slot in self.bag.iter_mut().flatten() {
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
        self.bag.clear();
        for part in raw.split(',').filter(|s| !s.is_empty()) {
            self.bag.push(parse_stack(part));
        }
        self.sync_bag_len();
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

fn parse_stack(part: &str) -> Option<ItemStack> {
    if part == "-" || part.is_empty() {
        return None;
    }
    let mut it = part.split(':');
    let id = ItemId(it.next()?.parse().ok()?);
    let count: u32 = it.next()?.parse().ok()?;
    // 兼容旧快照：第三段耐久已废弃，直接忽略。
    if count == 0 {
        return None;
    }
    Some(ItemStack { id, count })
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
        inv.hotbar[2] = Some(ItemStack::new(ItemId::COPPER_COIN, 60));
        // 60 + 90 = 150 铜币 → 1 银币 + 50 铜币。
        assert_eq!(inv.add(ItemId::COPPER_COIN, 90), 0);
        assert_eq!(inv.get(ItemId::SILVER_COIN), 1);
        assert_eq!(inv.get(ItemId::COPPER_COIN), 50);
        assert_eq!(crate::shop::coins_total(&inv), 150);
        for slot in inv.hotbar.iter().chain(inv.bag.iter()).flatten() {
            if crate::coin::coin_value(slot.id).is_some() {
                assert!(slot.count <= crate::coin::COIN_STACK_MAX);
            }
        }
    }

    #[test]
    fn coin_add_returns_unstored_remainder_when_slots_are_full() {
        let mut inv = Inventory::default();
        for slot in inv.hotbar.iter_mut().chain(inv.bag.iter_mut()) {
            *slot = Some(ItemStack::new(ItemId::DIRT, 1));
        }
        assert_eq!(inv.add_coins(ItemId::COPPER_COIN, 150), 150);
        assert_eq!(crate::shop::coins_total(&inv), 0);

        inv.hotbar[0] = None;
        assert_eq!(inv.add_coins(ItemId::COPPER_COIN, 150), 50);
        assert_eq!(inv.get(ItemId::SILVER_COIN), 1);
        assert_eq!(inv.get(ItemId::COPPER_COIN), 0);
        assert_eq!(crate::shop::coins_total(&inv), 100);
    }
}

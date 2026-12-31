//! TR-9E：实体稳定标识分配（进程内单调；同一启动顺序回放一致）。

use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ENTITY_UID: AtomicU64 = AtomicU64::new(1);

/// 分配下一个实体稳定标识。只在生成实体时调用，快照与绘制只读。
pub(crate) fn next_entity_uid() -> u64 {
    NEXT_ENTITY_UID.fetch_add(1, Ordering::Relaxed)
}

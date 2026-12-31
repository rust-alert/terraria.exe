//! TR-9G 场外夹具：两个自有内容模块走统一注册入口。
//!
//! 用法：`tr9g_two_modules boot` 打印冻结后的模块顺序与内容身份；
//! `tr9g_two_modules duplicate` 验证同 ID 注册失败不污染全局内容。

use tr_content::registry::ContentRegistry;
use tr_content::{
    ContentModule, TileSets, boot_content_modules, register_content_modules, try_content,
};
use tr_types::BlockId;

struct BaseMod;
struct ChildMod;
struct DuplicateIdMod;

impl ContentModule for BaseMod {
    fn name(&self) -> &str {
        "tr9g-base"
    }

    fn register(&self, registry: &mut ContentRegistry) -> Result<(), String> {
        registry
            .tile(400)
            .key("tr9g:base")
            .name("夹具基块")
            .solid(true)
            .max_hp(10)
            .register()?;
        Ok(())
    }
}

impl ContentModule for ChildMod {
    fn name(&self) -> &str {
        "tr9g-child"
    }

    fn depends_on(&self) -> &[&str] {
        &["tr9g-base"]
    }

    fn register(&self, registry: &mut ContentRegistry) -> Result<(), String> {
        registry
            .tile(401)
            .key("tr9g:child")
            .name("夹具子块")
            .solid(false)
            .max_hp(5)
            .register()?;
        Ok(())
    }
}

impl ContentModule for DuplicateIdMod {
    fn name(&self) -> &str {
        "tr9g-duplicate"
    }

    fn depends_on(&self) -> &[&str] {
        &["tr9g-base"]
    }

    fn register(&self, registry: &mut ContentRegistry) -> Result<(), String> {
        registry
            .tile(400)
            .key("tr9g:duplicate")
            .name("重复编号")
            .solid(true)
            .max_hp(1)
            .register()?;
        Ok(())
    }
}

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_default();
    match mode.as_str() {
        "boot" => {
            let base = BaseMod;
            let child = ChildMod;
            let modules: [&dyn ContentModule; 2] = [&child, &base];
            boot_content_modules(&modules).expect("统一注册应成功");
            let content = try_content().expect("内容已冻结");
            assert!(content.block(BlockId(400)).is_some());
            assert!(content.block(BlockId(401)).is_some());
            let sets = tr_content::try_tile_sets().expect("派生属性表");
            assert_eq!(sets.solid(400), Some(true));
            assert_eq!(sets.solid(401), Some(false));
            // 再次调用为幂等空操作，身份不变。
            let hash = content.content_hash();
            boot_content_modules(&modules).expect("重复启动幂等");
            let content = try_content().expect("内容已冻结");
            assert_eq!(content.content_hash(), hash);
            println!(
                "{{\"modules\":{:?},\"content_hash\":\"{:016x}\",\"tile_400\":{},\"tile_401\":{}}}",
                content.modules(),
                hash,
                content.block(BlockId(400)).is_some(),
                content.block(BlockId(401)).is_some()
            );
        }
        "duplicate" => {
            let base = BaseMod;
            let dup = DuplicateIdMod;
            let mut local = ContentRegistry::new();
            let modules: [&dyn ContentModule; 2] = [&base, &dup];
            let err = register_content_modules(&mut local, &modules)
                .expect_err("同 ID 第二次登记必须失败");
            assert!(err.contains("已被占用"), "err={err}");
            assert_eq!(local.content_hash(), 0, "失败注册表未冻结");
            assert!(try_content().is_none(), "失败不得安装全局内容");
            assert!(try_content().is_none() && tr_content::try_tile_sets().is_none());
            println!(
                "{{\"duplicate_error\":{:?},\"local_hash\":0,\"global_installed\":false}}",
                err
            );
        }
        other => {
            let _ = TileSets::new();
            eprintln!("unknown mode: {other}");
            std::process::exit(2);
        }
    }
}

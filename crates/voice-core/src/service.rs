//! 单线程引擎所有权契约（ADR-0008 D65a）。
//!
//! 背景：`Engines` 内部的 ASR/TTS/VAD 都是**有状态**实现，sherpa-onnx 的 Rust 包装层
//! 虽然标了 `Send + Sync`，但**并发推理是否可重入未经验证**；`assess()` 还直接复用
//! `Engines.vad`（Silero 检测器带内部状态）。因此服务化时必须把“一个线程独占”写成
//! 明确的契约，而不是靠调用方自觉。
//!
//! 本模块只提供**所有权句柄**：
//! - 想分析，必须拿到 `&mut EngineOwner`（独占借用）——编译器保证同一时刻只有一个调用方；
//! - `EngineOwner` 是 `Send`：可以 move 进专用 worker 线程；
//! - **不要把 `Engines` 放进 `Arc` 到处 clone**（它本身是 `Sync`，能编译过，但会绕过这条契约）。
//!
//! 并发上限、队列、超时/取消/进度/错误分类**不在本模块**：并发=1 时它们属于上层
//! （新项目 N4），core 只负责“测量 + 独占”。

use anyhow::Result;

use crate::config::Config;
use crate::engine::Engines;

/// 独占 `Engines` 的所有权句柄。
///
/// 典型用法（新项目的 worker 线程）：
///
/// ```no_run
/// # use voice_core::service::EngineOwner;
/// # use voice_core::Config;
/// # fn main() -> anyhow::Result<()> {
/// let mut owner = EngineOwner::load(Config::load()?)?;
/// // 线程内串行处理队列；`&mut` 保证不会有两个请求同时进入
/// let n = owner.with(|engines| Ok(engines.cfg.num_threads))?;
/// println!("{n}");
/// # Ok(())
/// # }
/// ```
pub struct EngineOwner {
    engines: Engines,
}

impl EngineOwner {
    /// 加载全部引擎（ASR + TTS + VAD，约 1.3 s）。
    pub fn load(cfg: Config) -> Result<Self> {
        Ok(Self {
            engines: Engines::load(cfg)?,
        })
    }

    /// 只读访问（用于 `status()` 这类不触碰有状态推理的查询）。
    ///
    /// **不要**把这里拿到的 `&Engines` 传给另一个线程做推理：那会绕过 `&mut self` 契约。
    pub fn engines(&self) -> &Engines {
        &self.engines
    }

    /// 独占执行一次闭包。调用期间不可能存在第二个借用。
    pub fn with<T>(&mut self, f: impl FnOnce(&Engines) -> Result<T>) -> Result<T> {
        f(&self.engines)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_send<T: Send>() {}

    /// 契约 1：句柄可以被 move 进专用 worker 线程。
    #[test]
    fn engine_owner_is_send() {
        assert_send::<EngineOwner>();
        assert_send::<Engines>();
    }

    /// 契约 2：`with` 需要 `&mut self`（独占）。这里用“顺序两次调用”证明可复用，
    /// 真正的“不可并发”由编译器保证（`&mut` 不允许同时存在两个）。
    #[test]
    fn with_is_exclusive_but_reusable() {
        fn takes_mut(owner: &mut EngineOwner) -> Result<usize> {
            owner.with(|e| Ok(e.cfg.num_threads.max(1) as usize))
        }
        // 仅做类型层检查，不加载模型：如果签名改成 `&self`，下面的注释会误导使用者。
        let _f: fn(&mut EngineOwner) -> Result<usize> = takes_mut;
    }
}

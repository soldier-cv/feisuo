"""守卫：移动端空闲态资源优化的关键不变量。

## 为什么需要它

飞梭 Android 端的目标状态是「挂着待命、随时能收发文件」。这个状态最容易被
后续改动悄悄破坏，而且**不会报错、不会崩、UI 照样显示正常**：

- 审批监听从条件变量退回 `sleep(200ms)` 自旋 → 待命期每秒 5 次 CPU 唤醒；
- 传输唤醒锁被从服务里删掉 → 锁屏 Doze 挂起大文件，用户只看到"传着传着停了"；
- 待命间隔被放宽到 20 秒以上 → 对端默认 30 秒 TTL 只剩一次丢包容错，名册闪烁；
- 前台快扫误作用到待命态 → 刚释放的 MulticastLock 又被拿回来，省电白做；
- 名册轮询重新改成每次 new Thread + 无条件重绘 → 前台每 5 秒一轮控件抖动；
- 发布产物把 x86_64 .so 也打进去、原生库不 strip → 用户白背 4~5 MB。

这些都不是"功能坏了"，只是资源行为退化，所以必须有机器可读的守卫。
和仓库里其他审计一样：只做静态取证，不编译、不联网，秒级完成。

## 用法

    python scripts/audit-android-power-budget.py

退出码 0 = 全部达标；1 = 有回退。
"""

from __future__ import annotations

from pathlib import Path
import sys

from _ci_utf8 import force_utf8_stdout

force_utf8_stdout()

ROOT = Path(__file__).resolve().parent.parent


def read(rel: str) -> str:
    p = ROOT / rel
    if not p.is_file():
        raise SystemExit(f"守卫失效：找不到 {rel}，无法取证")
    return p.read_text(encoding="utf-8")


def require(ok: bool, problems: list[str], message: str) -> None:
    if not ok:
        problems.append(message)


def check_approval_wait(src: str, problems: list[str]) -> None:
    # 单元测试里有合法的 sleep，不能因为测试代码误报 —— 只看生产代码段。
    # 只认出现在行首的 cfg —— 注释里也会提到它（engine_host.rs 有一段
    # 专门解释为什么不用 cfg(test)），按子串切会把生产代码整段切掉。
    production = src.split("\n#[cfg(test)]", 1)[0]
    # 必须真的用 wait_timeout 阻塞，而不是 try_recv + sleep 自旋。
    require(
        "APPROVAL_CV" in production and ".wait_timeout(" in production,
        problems,
        "审批监听退回了轮询等待（找不到条件变量阻塞等待）—— 待命期会恢复 ~5 次/秒唤醒",
    )
    require(
        "std::thread::sleep" not in production,
        problems,
        "engine_host.rs 生产代码出现 thread::sleep，审批/传输等待可能被改回自旋",
    )


def check_transfer_wakelock(core: str, service: str, problems: list[str]) -> None:
    require(
        "install_progress_forwarder" in core and "wait_transfer_activity" in core,
        problems,
        "core 缺少传输进度转发器 / 阻塞等待接口，宿主无法在传输期拿唤醒锁",
    )
    require(
        "PARTIAL_WAKE_LOCK" in service and "waitTransferActivity" in service,
        problems,
        "守护服务没有传输唤醒锁监听，锁屏 Doze 会挂起大文件",
    )
    # 传输期是性能窗口：必须把发现也拉回活跃态，不能继续待命省电。
    desired = service.split("private fun applyDesiredMode()", 1)
    require(
        len(desired) == 2 and "!transferActive &&" in desired[1],
        problems,
        "传输期没有强制切回活跃发现 —— 接收文件时仍在省电模式，违反'接收时再拉满'",
    )
    # .so 未加载时 waitTransferActivity 立刻返回，循环必须有退避，否则热自旋。
    require(
        "waitTransferActivity(30_000, active)" in service
        and "Thread.sleep(1000)" in service,
        problems,
        "传输监听缺少未就绪退避或上次状态参数 —— 可能 100% 空转或晚 30 秒才拿锁",
    )
    # onDestroy 必须同步释放，不能等 watcher 睡满一个周期。
    destroy = service.split("override fun onDestroy()", 1)
    require(len(destroy) == 2, problems, "守护服务缺少 onDestroy，无法确认唤醒锁释放")
    if len(destroy) == 2:
        tail = destroy[1].split("\n    }", 1)[0]
        require(
            "releaseTransferLocks()" in tail,
            problems,
            "onDestroy 没有同步释放传输唤醒锁 —— 停止服务后手机可能一直被强制唤醒",
        )


def check_standby_budget(src: str, problems: list[str]) -> None:
    require(
        "pub const STANDBY_INTERVAL_SECS: u64 = 10;" in src,
        problems,
        "待命保活间隔被改到 10 秒以外：对端 30 秒 TTL 无法容忍一包丢失，已配对设备会反复离线",
    )
    # 优先级必须是 standby > fast > configured。只看函数里三个分支的先后顺序。
    fn = src.split("fn broadcast_interval_secs(", 1)
    require(len(fn) == 2, problems, "找不到 broadcast_interval_secs，快扫可能绕过待命判定")
    if len(fn) == 2:
        body = fn[1].split("\n}", 1)[0]
        i_standby = body.find("if standby")
        i_fast = body.find("} else if fast_active")
        require(
            0 <= i_standby < i_fast,
            problems,
            "快扫判定跑到了待命判定之前 —— 待命期会被误唤醒拿回组播锁",
        )
    cleanup = src.split("let mut interval = tokio::time::interval(", 1)
    require(
        len(cleanup) == 2 and "Duration::from_secs(15)" in cleanup[1][:80],
        problems,
        "发现过期清理节奏不是 15 秒：过密会无意义写锁，过疏会让离线设备在名册里多挂 30 秒",
    )


def check_foreground_performance(activity: str, problems: list[str]) -> None:
    require(
        "requestFastScanOnWorker" in activity and "NativeBridge.requestFastScan" in activity,
        problems,
        "前台快扫入口被删掉，打开 App 后新设备发现退化到配置档（默认 10 秒）",
    )
    require(
        "setStandby(" not in activity,
        problems,
        "MainActivity 仍只按前后台切换模式，屏幕熄灭时组播锁不会释放",
    )
    require(
        "rows != rosterRows" in activity and "backgroundExecutor.execute" in activity,
        problems,
        "名册轮询退回每次 new Thread + 无条件重绘，前台每 5 秒制造一次控件抖动",
    )
    refresh = activity.split("private fun refreshRoster()", 1)
    require(
        len(refresh) == 2,
        problems,
        "找不到 refreshRoster —— 名册轮询检查已失效，不能当作通过",
    )
    if len(refresh) == 2:
        body = refresh[1].split("\n    }", 1)[0]
        require(
            "Thread(" not in body,
            problems,
            "refreshRoster 里又出现了直接创建线程，复用执行器被绕过",
        )


def check_build_size(cargo: str, gradle: str, problems: list[str]) -> None:
    profile = cargo.split("[profile.release]", 1)
    require(len(profile) == 2, problems, "Cargo.toml 缺少 [profile.release]，原生库带符号发布")
    if len(profile) == 2:
        require(
            'strip = "symbols"' in profile[1],
            problems,
            "release profile 没有 strip，libfeisuo_core.so 会多带约 1.3 MB 符号表",
        )
    require(
        "feisuoReleaseArm64Only" in gradle,
        problems,
        "release 构建不再裁剪 x86_64，正式包会为用户用不上的模拟器多背 4 MB",
    )


def main() -> int:
    problems: list[str] = []

    engine_host = read("core/src/engine_host.rs")
    discovery = read("core/src/discovery/mod.rs")
    daemon = read("mobile/android/app/src/main/java/net/findfine/feisuo/FeisuoDaemonService.kt")
    activity = read("mobile/android/app/src/main/java/net/findfine/feisuo/MainActivity.kt")
    cargo = read("Cargo.toml")
    gradle = read("mobile/android/app/build.gradle.kts")

    check_approval_wait(engine_host, problems)
    check_transfer_wakelock(engine_host, daemon, problems)
    check_standby_budget(discovery, problems)
    check_foreground_performance(activity, problems)
    check_build_size(cargo, gradle, problems)

    print("=" * 72)
    print("Android 空闲态资源预算审计")
    print("=" * 72)
    if problems:
        print()
        for p in problems:
            print("  [回退] " + p)
        print()
        print(f"共 {len(problems)} 处回退。")
        return 1
    print()
    print("全部达标：前台性能优先、后台零轮询、传输期不被 Doze 挂起、发布包已裁剪。")
    return 0


if __name__ == "__main__":
    sys.exit(main())

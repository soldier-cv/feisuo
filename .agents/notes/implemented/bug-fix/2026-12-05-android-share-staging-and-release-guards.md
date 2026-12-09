# Agent Note: Android 分享暂存与发布守卫同步

Status: implemented

## Problem

Gitee Release 附件同步已经从 GitHub Actions 迁移到 Woodpecker，但桌面端 `update_guard` 仍检查已删除的 `release.yml` 上传步骤，导致 `cargo test --workspace` 失败。Android 系统分享流程还在主线程同步复制 URI 内容；同名文件可能覆盖，复制中断也可能留下半截文件。

## Decision

发布守卫以仓库当前真实结构为准：GitHub Actions 负责构建与 GitHub Release，`.woodpecker/gitee-sync.yaml` 负责等待 GitHub 附件并调用宿主同步脚本。守卫检查 tag 触发、附件等待、仓库参数和凭据文件注入，而不假装覆盖仓库外宿主脚本的实现细节。

Android 分享流程把 URI 解析、暂存和推送都放到后台线程，Activity 在暂存完成前保持存活以维持 URI 授权。每个文件先写入带随机后缀的 `.part` 文件，完成并同步后再改名到唯一最终路径；同名文件使用 `(2)` 等后缀，当前批次文件不会被暂存区裁剪逻辑删除。

## Alternatives considered

- 恢复 GitHub Actions 中的 Gitee 上传：放弃。当前跨境上传速度和稳定性差，且项目已经选定 Woodpecker 作为附件同步入口。
- 继续在主线程复制 URI：放弃。小图片看不出问题，但大视频或压缩包会造成 ANR。
- 直接写最终文件名：放弃。无法区分半截文件，也会让同名分享覆盖已有暂存内容。

## Consequences

- `cargo test --workspace` 的发布守卫不再依赖已删除的 GitHub Actions 步骤。
- Android 分享大文件时 Activity 会保持短暂可见，直到复制与推送流程完成；这是维持 URI 授权所需的生命周期代价。
- 暂存文件名可能带 `(2)` 或随机后缀，但不会改变发送给对端的用户文件名语义。
- 宿主机上的 `gitee_release_sync.sh` 仍需在运维环境中单独验证，仓库守卫只覆盖其调用契约。

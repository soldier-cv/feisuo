<template>
  <div class="fluent-modal-overlay" @click.self="$emit('close')">
    <div
      v-modal-focus
      class="fluent-modal-dialog about-dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="about-dialog-title"
      tabindex="-1"
    >
      <div class="modal-dialog-titlebar">
        <div class="about-title-group">
          <span class="about-app-icon"><img src="/favicon.svg" alt="" /></span>
          <div>
            <h3 id="about-dialog-title">关于 飞梭</h3>
            <span class="about-version">版本 v{{ version }}</span>
          </div>
        </div>
        <button type="button" class="modal-close-icon" title="关闭" @click="$emit('close')">
          <i class="ph ph-x"></i>
        </button>
      </div>

      <p class="about-intro">
        飞梭是一款局域网内的文件传输工具，设备之间无需上传云端即可互发文件。
      </p>

      <div class="about-links">
        <button type="button" class="btn-fluent-secondary" @click="$emit('open-page', 'gitee')">
          <i class="ph ph-code"></i> Gitee 发行版
        </button>
        <button type="button" class="btn-fluent-secondary" @click="$emit('open-page', 'github')">
          <i class="ph ph-github-logo"></i> GitHub Releases
        </button>
      </div>

      <div class="about-update-section">
        <h4>应用更新</h4>
        <p class="about-update-meta">上次检查 {{ lastCheckedText }}</p>
        <p class="about-update-status">{{ statusText }}</p>
        <div class="about-update-actions">
          <button
            type="button"
            class="btn-fluent-secondary"
            :disabled="updateStatus.busy"
            @click="$emit('check-update')"
          >
            <i class="ph" :class="updateStatus.busy ? 'ph-spinner ph-spin' : 'ph-arrows-clockwise'"></i>
            {{ updateStatus.busy ? '进行中…' : '检查更新' }}
          </button>
          <button
            v-if="updateStatus.phase === 'available'"
            type="button"
            class="btn-fluent-primary"
            @click="$emit('download-update')"
          >
            <i class="ph ph-download"></i> 下载更新
          </button>
          <button
            v-else-if="updateStatus.phase === 'ready' || (updateStatus.phase === 'failed' && updateStatus.pendingPath)"
            type="button"
            class="btn-fluent-primary"
            @click="$emit('apply-update')"
          >
            <i class="ph ph-download"></i>
            {{ updateStatus.phase === 'ready' ? '立即更新' : '安装已下载的版本' }}
          </button>
        </div>
        <div
          v-if="updateStatus.phase === 'downloading' && updateStatus.bytesTotal > 0"
          class="about-progress-track"
        >
          <div
            class="about-progress-fill"
            :style="{ transform: `scaleX(${percent / 100})` }"
          ></div>
        </div>
      </div>

      <div class="about-footer">
        <span>{{ isInstalled ? '安装版' : '绿色便携版' }}</span>
        <button type="button" class="btn-fluent-secondary" @click="$emit('close')">关闭</button>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from "vue";
import type { UpdateStatus } from "../api/feisuoBridge";

const props = defineProps<{
  updateStatus: UpdateStatus;
  version: string;
  isInstalled: boolean;
  lastCheckedText: string;
}>();

defineEmits<{
  (e: "close"): void;
  (e: "check-update"): void;
  (e: "download-update"): void;
  (e: "apply-update"): void;
  (e: "open-page", target: "gitee" | "github"): void;
}>();

const percent = computed(() => {
  const { bytesReceived, bytesTotal } = props.updateStatus;
  return bytesTotal > 0 ? Math.round((bytesReceived / bytesTotal) * 100) : 0;
});

const statusText = computed(() => {
  const s = props.updateStatus;
  if (s.message) return s.message;
  if (s.updateAvailable && s.latestVersion) return `发现新版本 v${s.latestVersion}`;
  switch (s.phase) {
    case "available":
      return `发现新版本 v${s.latestVersion}，可下载更新`;
    case "uptodate":
      return `当前已是最新版本 v${s.currentVersion || props.version}`;
    case "failed":
      return "检查更新失败，可前往发行版页面手动下载";
    case "idle":
    default:
      return "尚未检查更新";
  }
});
</script>

<style scoped>
.fluent-modal-overlay {
  position: fixed;
  inset: 0;
  background: var(--overlay-scrim);
  backdrop-filter: blur(8px);
  z-index: var(--z-overlay);
  display: grid;
  place-items: center;
  padding: 24px;
}
.about-dialog {
  width: 520px;
  max-width: 94vw;
  max-height: 88vh;
  overflow: auto;
  background: var(--bg-elevated);
  color: var(--text-primary);
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-lg);
  box-shadow: var(--shadow-modal);
  padding: 20px 22px;
  display: flex;
  flex-direction: column;
  gap: 16px;
}
.modal-dialog-titlebar {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
}
.about-title-group {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
}
.about-app-icon {
  width: 44px;
  height: 44px;
  border-radius: var(--radius-md);
  background: var(--bg-inset);
  border: 1px solid var(--border-subtle);
  display: grid;
  place-items: center;
  flex-shrink: 0;
  overflow: hidden;
}
.about-app-icon img { width: 30px; height: 30px; object-fit: contain; }
.about-title-group h3 {
  margin: 0;
  font-size: var(--fs-title);
  font-weight: 700;
}
.about-version {
  font-size: var(--fs-caption);
  color: var(--text-secondary);
}
.modal-close-icon {
  width: 28px;
  height: 28px;
  border: 0;
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--text-secondary);
  display: grid;
  place-items: center;
  cursor: pointer;
  flex-shrink: 0;
}
.modal-close-icon:hover { background: var(--bg-hover-soft); color: var(--text-primary); }
.about-intro {
  margin: 0;
  font-size: var(--fs-body);
  line-height: 1.6;
  color: var(--text-secondary);
}
.about-links {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}
.about-update-section {
  border-top: 1px solid var(--border-subtle);
  padding-top: 16px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.about-update-section h4 {
  margin: 0;
  font-size: var(--fs-body);
  font-weight: 600;
}
.about-update-meta,
.about-update-status {
  margin: 0;
  font-size: var(--fs-caption);
  color: var(--text-secondary);
}
.about-update-status { color: var(--text-primary); }
.about-update-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 4px;
}
.about-progress-track {
  height: 6px;
  border-radius: var(--radius-pill);
  background: var(--bg-inset);
  overflow: hidden;
}
.about-progress-fill {
  height: 100%;
  transform-origin: left center;
  background: var(--accent);
  transition: transform 0.2s ease;
}
.about-footer {
  border-top: 1px solid var(--border-subtle);
  padding-top: 14px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  font-size: var(--fs-caption);
  color: var(--text-tertiary);
}
</style>

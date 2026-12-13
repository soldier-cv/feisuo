<template>
  <div v-if="preview" class="fluent-modal-overlay" @click.self="$emit('close')">
    <div
      v-modal-focus
      class="fluent-modal-dialog file-preview-dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="file-preview-title"
      tabindex="-1"
    >
      <div class="modal-dialog-titlebar">
        <div class="preview-title-group">
          <h3 id="file-preview-title" :title="preview.fileName">
            <i :class="preview.kind === 'image' ? 'ph-bold ph-image' : 'ph-bold ph-file-text'"></i>
            <span class="preview-filename">{{ preview.fileName }}</span>
          </h3>
          <span class="preview-meta">
            {{ preview.sizeFormatted }}
            <template v-if="preview.truncated"> · 仅预览前 128 KB</template>
          </span>
        </div>
        <button type="button" class="modal-close-icon" title="关闭" @click="$emit('close')">
          <i class="ph ph-x"></i>
        </button>
      </div>

      <div class="file-preview-body">
        <div v-if="loading" class="preview-state-box">
          <i class="ph ph-circle-notch spinning"></i>
          <span>正在读取预览内容…</span>
        </div>
        <img
          v-else-if="preview.kind === 'image' && preview.imageDataUrl"
          class="preview-image"
          :src="preview.imageDataUrl"
          :alt="preview.fileName"
        />
        <pre v-else-if="preview.kind === 'text'" class="preview-text">{{ preview.textContent }}</pre>
        <div v-else class="preview-state-box">
          <i class="ph-bold ph-info"></i>
          <span>{{ preview.reason || '该文件暂不支持直接预览' }}</span>
        </div>
      </div>

      <div class="file-preview-footer">
        <span class="preview-path" :title="preview.path">{{ preview.path }}</span>
        <div class="preview-actions">
          <button
            v-if="preview.path"
            type="button"
            class="btn-fluent-secondary"
            @click="$emit('locate', preview.path)"
          >
            <i class="ph ph-arrow-square-out"></i> 定位文件
          </button>
          <button type="button" class="btn-fluent-primary" @click="$emit('close')">关闭</button>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import type { LocalFilePreview } from "../../api/feisuoBridge";

defineProps<{
  preview: (LocalFilePreview & { path: string; sizeFormatted: string }) | null;
  loading: boolean;
}>();

defineEmits<{
  (e: "close"): void;
  (e: "locate", path: string): void;
}>();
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
.file-preview-dialog {
  width: 680px;
  max-width: 94vw;
  max-height: 86vh;
  background: var(--bg-elevated);
  color: var(--text-primary);
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-lg);
  box-shadow: var(--shadow-modal);
  padding: 18px 20px;
  display: flex;
  flex-direction: column;
  gap: 12px;
}
.modal-dialog-titlebar {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
}
.preview-title-group {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}
.preview-title-group h3 {
  margin: 0;
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: var(--fs-title);
  min-width: 0;
}
.preview-filename {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.preview-meta {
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
.file-preview-body {
  flex: 1;
  min-height: 220px;
  max-height: 58vh;
  overflow: auto;
  border-radius: var(--radius-md);
  background: var(--bg-inset);
  border: 1px solid var(--border-subtle);
  padding: 12px;
  display: flex;
  align-items: center;
  justify-content: center;
}
.preview-image {
  max-width: 100%;
  max-height: 52vh;
  object-fit: contain;
  border-radius: var(--radius-sm);
}
.preview-text {
  width: 100%;
  margin: 0;
  align-self: flex-start;
  font-family: var(--font-mono);
  font-size: var(--fs-label);
  line-height: 1.55;
  color: var(--text-primary);
  white-space: pre-wrap;
  word-break: break-word;
}
.preview-state-box {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 8px;
  padding: 36px 20px;
  color: var(--text-secondary);
  font-size: var(--fs-body);
  text-align: center;
}
.preview-state-box i { font-size: var(--fs-headline); color: var(--accent-text); }
.file-preview-footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}
.preview-path {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--fs-caption);
  color: var(--text-tertiary);
  font-family: var(--font-mono);
}
.preview-actions {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  flex-shrink: 0;
}
</style>

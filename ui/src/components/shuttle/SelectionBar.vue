<template>
  <div v-if="visibleCount > 0 || selectedCount > 0" class="shuttle-selection-bar">
    <span class="selection-summary-text" :title="selectedCount > 0 ? summaryText : '单击选中 · Ctrl+单击多选 · 双击打开文件夹'">
      <template v-if="selectedCount > 0">{{ summaryText }}</template>
      <template v-else>
        共 {{ visibleCount }} 项
        <span class="selection-hint-inline">· 单击选中 · 双击打开</span>
      </template>
    </span>
    <div class="selection-batch-actions">
      <button
        type="button"
        class="batch-action-link"
        :disabled="visibleCount === 0"
        :title="truncated ? '全选当前已加载的可见项 (Ctrl+A)' : '全选当前列表 (Ctrl+A)'"
        @click="$emit('select-all')"
      >
        {{ truncated ? '全选已加载' : '全选' }}
      </button>
      <button
        type="button"
        class="batch-action-link"
        :disabled="visibleCount === 0"
        @click="$emit('invert')"
      >
        反选
      </button>
      <button
        v-if="selectedCount > 0"
        type="button"
        class="batch-action-link"
        title="清空选择 (Esc)"
        @click="$emit('clear')"
      >
        清空
      </button>
    </div>
  </div>
</template>

<script setup lang="ts">
defineProps<{
  visibleCount: number;
  selectedCount: number;
  summaryText: string;
  truncated: boolean;
}>();

defineEmits<{
  (e: "select-all"): void;
  (e: "invert"): void;
  (e: "clear"): void;
}>();
</script>

<style scoped>
.shuttle-selection-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 5px 10px;
  border-top: 1px solid var(--border-subtle);
  background: var(--bg-card);
  font-size: var(--fs-caption);
  color: var(--text-secondary);
  min-width: 0;
}
.selection-summary-text {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}
.selection-hint-inline {
  color: var(--text-tertiary);
}
@container (max-width: 320px) {
  .selection-hint-inline {
    display: none;
  }
}
.selection-batch-actions {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  flex-shrink: 0;
}
.batch-action-link {
  border: 0;
  background: transparent;
  color: var(--accent-text);
  font-size: var(--fs-caption);
  font-weight: 600;
  font-family: inherit;
  cursor: pointer;
  padding: 1px 3px;
  border-radius: var(--radius-sm);
  white-space: nowrap;
}
.batch-action-link:hover:not(:disabled) { background: var(--bg-hover-soft); }
.batch-action-link:disabled {
  color: var(--text-tertiary);
  cursor: not-allowed;
}
</style>

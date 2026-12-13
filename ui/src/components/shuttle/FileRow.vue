<template>
  <div
    v-key-activate
    class="shuttle-file-line"
    :class="{
      'is-dir-row': item.is_dir,
      'is-selected': selected,
      'is-drop-armed': dropArmed,
    }"
    :draggable="!disableCheckbox"
    role="option"
    tabindex="0"
    :aria-selected="selected"
    @dragstart="$emit('drag-start', $event)"
    @dragend="$emit('drag-end')"
    @click="$emit('select', $event)"
    @dblclick="item.is_dir ? $emit('open-dir') : (canPreview && $emit('preview'))"
    @keydown.self.enter.prevent="item.is_dir ? $emit('open-dir') : $emit('select')"
    @keydown.self.space.prevent="$emit('select')"
  >
    <button
      type="button"
      class="check-box-square"
      role="checkbox"
      :disabled="disableCheckbox"
      :aria-checked="selected"
      :aria-label="(selected ? '取消选择 ' : '选择 ') + item.name"
      :title="checkboxTitle"
      @click.stop="$emit('select', $event)"
    >
      <i v-if="selected" class="ph-bold ph-check"></i>
    </button>
    <i :class="iconClass"></i>
    <span class="file-label-col" :title="tooltip">
      <span class="file-label-head">{{ nameParts.head }}</span>
      <span v-if="nameParts.tail" class="file-label-tail">{{ nameParts.tail }}</span>
    </span>
    <span class="file-tail-col" :class="{ 'is-dir-tail': item.is_dir }">
      <span class="file-size-col" :class="{ 'dir-kind-tag': item.is_dir }">{{ item.size_formatted }}</span>
      <button
        v-if="!item.is_dir && canPreview"
        type="button"
        class="file-preview-btn"
        title="预览文件内容"
        :aria-label="'预览 ' + item.name"
        @click.stop="$emit('preview')"
      >
        <i class="ph ph-eye"></i>
      </button>
      <button
        v-if="item.is_dir"
        type="button"
        class="dir-open-btn"
        title="打开此文件夹（双击或按 Enter 也可进入）"
        :aria-label="'打开文件夹 ' + item.name"
        @click.stop="$emit('open-dir')"
      >
        <i class="ph-bold ph-caret-right"></i>
      </button>
    </span>
  </div>
</template>

<script setup lang="ts">
import { computed } from "vue";
import { formatFileTooltip, splitMiddleEllipsis } from "../../utils/fileName";
import type { ShuttleFileLike } from "../../utils/shuttleList";

const props = defineProps<{
  item: ShuttleFileLike;
  selected: boolean;
  iconClass: string;
  disableCheckbox?: boolean;
  checkboxTitle?: string;
  dropArmed?: boolean;
  canPreview?: boolean;
}>();

defineEmits<{
  (e: "select", ev?: MouseEvent): void;
  (e: "open-dir"): void;
  (e: "preview"): void;
  (e: "drag-start", ev: DragEvent): void;
  (e: "drag-end"): void;
}>();

const nameParts = computed(() => splitMiddleEllipsis(props.item.name, props.item.is_dir));
const tooltip = computed(() => formatFileTooltip(props.item));
</script>

<style scoped>
.shuttle-file-line {
  display: grid;
  grid-template-columns: 18px 18px minmax(0, 1fr) auto;
  gap: 6px;
  align-items: center;
  height: 36px;
  min-height: 36px;
  padding: 0 8px;
  border-radius: var(--radius-md);
  font-size: var(--fs-body);
  cursor: pointer;
  user-select: none;
  transition: background 0.15s;
}
.shuttle-file-line:hover { background: var(--bg-hover-soft); }
.shuttle-file-line.is-selected { background: var(--bg-active); }
.shuttle-file-line.is-drop-armed { opacity: 0.55; }
.shuttle-file-line[draggable="true"] { cursor: grab; }
.shuttle-file-line[draggable="true"]:active { cursor: grabbing; }

.check-box-square {
  width: 16px;
  height: 16px;
  padding: 0;
  background: transparent;
  border: 1.5px solid var(--border-strong);
  border-radius: var(--radius-sm);
  display: grid;
  place-items: center;
  font-size: var(--fs-caption);
  color: var(--accent-text);
  cursor: pointer;
  flex-shrink: 0;
}
.check-box-square:hover:not(:disabled) { border-color: var(--accent); }
.check-box-square:disabled {
  background: var(--bg-inset);
  border-color: var(--border-subtle);
  color: var(--text-tertiary);
  cursor: not-allowed;
}

.file-glyph { font-size: var(--fs-title); color: var(--text-secondary); }
.file-glyph.dir { color: var(--warn-text); }
.file-glyph.pdf { color: var(--danger-text); }
.file-glyph.word { color: var(--info-text); }
.file-glyph.img { color: var(--green-text); }
.file-glyph.video { color: var(--warn-text); }
.file-glyph.zip { color: var(--purple-text); }
.file-glyph.audio { color: var(--purple-text); }

.file-label-col {
  display: flex;
  align-items: center;
  min-width: 0;
  overflow: hidden;
  color: var(--text-primary);
}
.file-label-head {
  flex: 0 1 auto;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.file-label-tail {
  flex: 0 0 auto;
  white-space: nowrap;
}
.file-tail-col {
  display: inline-flex;
  align-items: center;
  justify-content: flex-end;
  gap: 4px;
  min-width: 0;
  flex-shrink: 0;
}
.file-size-col {
  color: var(--text-secondary);
  font-size: var(--fs-caption);
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}
.file-tail-col.is-dir-tail .dir-kind-tag {
  color: var(--text-tertiary);
}
.dir-open-btn,
.file-preview-btn {
  flex: 0 0 auto;
  width: 24px;
  height: 24px;
  border: 0;
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--text-secondary);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  transition: background 0.12s, color 0.12s;
}
.dir-open-btn:hover,
.file-preview-btn:hover {
  background: var(--bg-hover-soft);
  color: var(--accent-text);
}

@container (max-width: 245px) {
  .file-size-col {
    display: none;
  }
}
</style>

<template>
  <div
    v-key-activate
    class="shuttle-file-line"
    :class="{
      'is-dir-row': item.is_dir,
      'is-selected': selected,
      'is-multi-mode': anySelected,
      'is-drop-armed': dropArmed,
      'is-context-active': contextActive,
    }"
    :draggable="!disableCheckbox"
    role="option"
    tabindex="0"
    :aria-selected="selected"
    @dragstart="$emit('drag-start', $event)"
    @dragend="$emit('drag-end')"
    @click="$emit('select', $event, false)"
    @dblclick="item.is_dir ? $emit('open-dir') : (canPreview && $emit('preview'))"
    @contextmenu.prevent="$emit('context-menu', $event)"
    @keydown.self.enter.prevent="item.is_dir ? $emit('open-dir') : $emit('select', undefined, false)"
    @keydown.self.space.prevent="$emit('select', undefined, true)"
  >
    <button
      type="button"
      class="check-box-square"
      role="checkbox"
      :disabled="disableCheckbox"
      :aria-checked="selected"
      :aria-label="(selected ? '取消选择 ' : '选择 ') + item.name"
      :title="checkboxTitle"
      @click.stop="$emit('select', $event, true)"
    >
      <i v-if="selected" class="ph-bold ph-check"></i>
    </button>
    <i :class="iconClass" aria-hidden="true"></i>
    <span class="file-label-col" :title="tooltip">
      <span class="file-label-head">
        <template v-for="(seg, idx) in highlightedName.head" :key="'h' + idx">
          <mark v-if="seg.match" class="name-match-mark">{{ seg.text }}</mark>
          <template v-else>{{ seg.text }}</template>
        </template>
      </span>
      <span v-if="nameParts.tail" class="file-label-tail">
        <template v-for="(seg, idx) in highlightedName.tail" :key="'t' + idx">
          <mark v-if="seg.match" class="name-match-mark">{{ seg.text }}</mark>
          <template v-else>{{ seg.text }}</template>
        </template>
      </span>
    </span>
    <span class="file-modified-col" :title="item.modified || ''">{{ compactModified }}</span>
    <span class="file-size-col" :class="{ 'dir-kind-tag': item.is_dir }">
      {{ item.is_dir ? "文件夹" : item.size_formatted }}
    </span>
    <span class="file-actions-col">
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
    <button
      v-if="canQuickTransfer"
      type="button"
      class="row-quick-transfer-btn"
      :class="{ 'has-trailing-btn': item.is_dir || (!item.is_dir && canPreview) }"
      :title="quickTransferTitle"
      :aria-label="quickTransferTitle"
      @click.stop="$emit('quick-transfer')"
    >
      <i :class="quickTransferIcon"></i>
    </button>
  </div>
</template>

<script setup lang="ts">
import { computed } from "vue";
import { formatFileTooltip, splitMiddleEllipsis } from "../../utils/fileName";
import {
  formatCompactModified,
  splitHighlightedName,
  type ShuttleFileLike,
} from "../../utils/shuttleList";

const props = defineProps<{
  item: ShuttleFileLike;
  selected: boolean;
  anySelected?: boolean;
  iconClass: string;
  searchQuery?: string;
  disableCheckbox?: boolean;
  checkboxTitle?: string;
  dropArmed?: boolean;
  canPreview?: boolean;
  canQuickTransfer?: boolean;
  quickTransferIcon?: string;
  quickTransferTitle?: string;
  contextActive?: boolean;
}>();

defineEmits<{
  (e: "select", ev?: MouseEvent, forceToggle?: boolean): void;
  (e: "open-dir"): void;
  (e: "preview"): void;
  (e: "quick-transfer"): void;
  (e: "context-menu", ev: MouseEvent): void;
  (e: "drag-start", ev: DragEvent): void;
  (e: "drag-end"): void;
}>();

const nameParts = computed(() => splitMiddleEllipsis(props.item.name, props.item.is_dir));
const highlightedName = computed(() =>
  splitHighlightedName(nameParts.value.head, nameParts.value.tail, props.searchQuery || "")
);
const compactModified = computed(() => formatCompactModified(props.item.modified));
const tooltip = computed(() => formatFileTooltip(props.item));
</script>

<style scoped>
.shuttle-file-line {
  display: grid;
  grid-template-columns: 18px 18px minmax(0, 1fr) 82px 58px 24px;
  gap: 6px;
  align-items: center;
  height: 36px;
  min-height: 36px;
  padding: 0 8px;
  border-radius: var(--radius-sm);
  font-size: var(--fs-body);
  cursor: default;
  user-select: none;
  position: relative;
  transition: background-color 0.12s ease, box-shadow 0.12s ease;
}
.shuttle-file-line:hover,
.shuttle-file-line.is-context-active {
  background: var(--bg-hover-soft);
}
.shuttle-file-line.is-selected {
  background: var(--bg-active);
}
.shuttle-file-line.is-selected:hover,
.shuttle-file-line.is-selected.is-context-active {
  background: color-mix(in srgb, var(--accent) 22%, transparent);
}
.shuttle-file-line.is-drop-armed { opacity: 0.55; }

.check-box-square {
  width: 16px;
  height: 16px;
  padding: 0;
  justify-self: center;
  background: transparent;
  border: 1.5px solid var(--border-strong);
  border-radius: var(--radius-sm);
  display: grid;
  place-items: center;
  font-size: var(--fs-caption);
  color: var(--accent-contrast);
  cursor: pointer;
  flex-shrink: 0;
  opacity: 0.28;
  transition: opacity 0.12s ease, border-color 0.12s ease, background-color 0.12s ease;
}
.shuttle-file-line:hover .check-box-square,
.shuttle-file-line:focus-within .check-box-square,
.shuttle-file-line.is-selected .check-box-square,
.shuttle-file-line.is-multi-mode .check-box-square,
.shuttle-file-line.is-context-active .check-box-square {
  opacity: 1;
}
.shuttle-file-line.is-selected .check-box-square {
  background: var(--accent);
  border-color: var(--accent);
}
.check-box-square:hover:not(:disabled) { border-color: var(--accent); }
.check-box-square:disabled {
  background: var(--bg-inset);
  border-color: var(--border-subtle);
  color: var(--text-tertiary);
  cursor: not-allowed;
  opacity: 0.5;
}

.file-glyph { font-size: var(--fs-title); color: var(--text-secondary); justify-self: center; }
.file-glyph.dir { color: var(--warn-text); }
.file-glyph.pdf { color: var(--danger-text); }
.file-glyph.word { color: var(--info-text); }
.file-glyph.sheet { color: var(--green-text); }
.file-glyph.ppt { color: var(--warn-text); }
.file-glyph.img { color: var(--green-text); }
.file-glyph.design { color: var(--purple-text); }
.file-glyph.video { color: var(--warn-text); }
.file-glyph.zip { color: var(--purple-text); }
.file-glyph.audio { color: var(--purple-text); }
.file-glyph.app { color: var(--info-text); }
.file-glyph.android { color: var(--green-text); }
.file-glyph.code { color: var(--accent-text); }
.file-glyph.data { color: var(--info-text); }
.file-glyph.sec { color: var(--warn-text); }

.file-label-col {
  display: flex;
  align-items: center;
  min-width: 0;
  overflow: hidden;
  color: var(--text-primary);
}
.shuttle-file-line.is-dir-row .file-label-col {
  font-weight: 500;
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
.name-match-mark {
  background: var(--accent-soft);
  color: var(--accent-on-soft);
  border-radius: var(--radius-sm);
  padding: 0 1px;
}

.file-modified-col {
  color: var(--text-tertiary);
  font-size: var(--fs-caption);
  font-variant-numeric: tabular-nums;
  text-align: right;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.file-size-col {
  color: var(--text-secondary);
  font-size: var(--fs-caption);
  font-variant-numeric: tabular-nums;
  text-align: right;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.file-size-col.dir-kind-tag {
  color: var(--text-tertiary);
}
.file-actions-col {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 24px;
  min-width: 24px;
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
  transition: background-color 0.12s ease, color 0.12s ease, opacity 0.12s ease;
}
.row-quick-transfer-btn {
  position: absolute;
  right: 8px;
  top: 50%;
  transform: translateY(-50%);
  width: 24px;
  height: 24px;
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-sm);
  background: var(--bg-elevated);
  color: var(--accent-text);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  box-shadow: var(--shadow-card);
  opacity: 0;
  pointer-events: none;
  transition: background-color 0.12s ease, border-color 0.12s ease, color 0.12s ease, opacity 0.12s ease;
}
.row-quick-transfer-btn.has-trailing-btn {
  right: 36px;
}
.shuttle-file-line:hover:has(.row-quick-transfer-btn.has-trailing-btn) .file-size-col,
.shuttle-file-line:focus-within:has(.row-quick-transfer-btn.has-trailing-btn) .file-size-col,
.shuttle-file-line.is-context-active:has(.row-quick-transfer-btn.has-trailing-btn) .file-size-col {
  opacity: 0;
}
.file-preview-btn {
  opacity: 0.72;
}
.shuttle-file-line:hover .row-quick-transfer-btn,
.shuttle-file-line:focus-within .row-quick-transfer-btn,
.shuttle-file-line.is-context-active .row-quick-transfer-btn {
  opacity: 1;
  pointer-events: auto;
}
.shuttle-file-line:hover .file-preview-btn,
.shuttle-file-line:focus-within .file-preview-btn,
.shuttle-file-line.is-context-active .file-preview-btn {
  opacity: 1;
}
@media (hover: none) {
  .file-preview-btn {
    opacity: 1;
  }
}
.dir-open-btn:hover,
.file-preview-btn:hover {
  background: var(--bg-card-hover);
  color: var(--accent-text);
}
.row-quick-transfer-btn:hover {
  background: var(--accent);
  border-color: var(--accent);
  color: var(--accent-contrast);
}

@container (max-width: 400px) {
  .shuttle-file-line {
    grid-template-columns: 18px 18px minmax(0, 1fr) 58px 24px;
    gap: 5px;
  }
  .file-modified-col {
    display: none;
  }
}
@container (max-width: 295px) {
  .shuttle-file-line {
    grid-template-columns: 18px 18px minmax(0, 1fr) 24px;
    gap: 4px;
    padding: 0 6px;
  }
  .file-size-col,
  .row-quick-transfer-btn {
    display: none;
  }
}
</style>

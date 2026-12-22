<template>
  <div
    class="shuttle-side-pane"
    :class="{ 'is-pane-focused': focused }"
    @mousedown="$emit('focus-pane')"
    @focusin="$emit('focus-pane')"
    @mouseup="onPaneMouseUp"
  >
    <div class="shuttle-pane-header">
      <div class="pane-name">
        <i :class="headerIcon"></i>
        <span class="pane-name-text" :title="headerTitle">{{ headerTitle }}</span>
        <span class="pane-count" :title="hasActiveFilter ? '当前筛选命中 / 已加载总数' : '当前目录项数'">
          {{ hasActiveFilter ? `${filteredItems.length}/${loadedCount}` : filteredItems.length }}
        </span>
      </div>
      <div class="pane-header-actions">
        <button
          type="button"
          class="pane-refresh-btn"
          :disabled="!canGoParent"
          title="返回上一级 (Backspace / 鼠标侧键)"
          @click="$emit('go-parent')"
        >
          <i class="ph ph-arrow-u-up-left"></i>
        </button>
        <button
          type="button"
          class="pane-refresh-btn"
          :title="refreshTitle"
          @click="$emit('refresh')"
        >
          <i class="ph ph-arrows-clockwise" :class="{ spinning: loading }"></i>
        </button>
      </div>
    </div>

    <PathBar
      :address-display="addressDisplay"
      :current-label="currentLabel"
      :root-token="rootToken"
      :inbox-tag="inboxTag"
      :volume-group-title="volumeGroupTitle"
      :volumes="volumes"
      :places="places"
      :crumbs="crumbs"
      :dropdown-open="dropdownOpen"
      :favorites="favorites"
      :recent-dirs="recentDirs"
      :is-current-favorite="isCurrentFavorite"
      :show-favorite-toggle="showFavoriteToggle"
      :format-volume-size="formatVolumeSize"
      @toggle-dropdown="$emit('toggle-dropdown')"
      @pick-token="$emit('pick-token', $event)"
      @pick-crumb="$emit('pick-crumb', $event)"
      @copy-path="$emit('copy-path')"
      @toggle-favorite="$emit('toggle-favorite')"
      @pick-bookmark="$emit('pick-bookmark', $event)"
      @remove-favorite="$emit('remove-favorite', $event)"
      @clear-recent="$emit('clear-recent')"
    />

    <div class="pane-toolbar">
      <div class="pane-search-box">
        <i class="ph ph-magnifying-glass"></i>
        <input
          ref="searchInputRef"
          :value="searchQuery"
          type="text"
          class="pane-search-input"
          placeholder="搜索当前目录… (Ctrl+F)"
          :aria-label="searchAriaLabel"
          @input="$emit('update:searchQuery', ($event.target as HTMLInputElement).value)"
          @keydown.esc="onSearchEsc"
        />
        <button
          v-if="searchQuery"
          type="button"
          class="pane-search-clear"
          title="清空搜索 (Esc)"
          @click="clearSearchAndFocus"
        >
          <i class="ph ph-x"></i>
        </button>
      </div>
      <div class="pane-kind-chips" role="group" aria-label="按类型筛选">
        <button
          v-for="opt in FILE_KIND_OPTIONS"
          :key="side + '-kind-' + opt.value"
          type="button"
          class="pane-kind-chip"
          :class="{ active: activeKindFilter === opt.value }"
          :aria-pressed="activeKindFilter === opt.value"
          @click="$emit('update:kindFilter', opt.value)"
        >
          {{ opt.label }}
        </button>
      </div>
    </div>

    <div v-if="truncated" class="pane-truncated-hint">
      <i class="ph ph-warning"></i>
      <span>
        共 {{ totalCount }} 项，已加载 {{ loadedCount }} 项
        <template v-if="hasActiveFilter">（筛选仅覆盖已加载项，点下方加载更多扩大范围）</template>
        <template v-else>（排序与全选仅覆盖已加载项）</template>
      </span>
    </div>

    <div
      class="pane-list-header"
      role="row"
      :aria-label="sortAriaLabel"
    >
      <button
        type="button"
        class="header-select-all-btn"
        :class="{ 'is-checked': allVisibleSelected, 'is-mixed': someVisibleSelected }"
        :disabled="selectableVisibleCount === 0"
        :aria-checked="allVisibleSelected ? 'true' : (someVisibleSelected ? 'mixed' : 'false')"
        role="checkbox"
        :title="allVisibleSelected ? '取消全选当前可见项' : '全选当前可见项 (Ctrl+A)'"
        @click="$emit('toggle-select-all')"
      >
        <i v-if="allVisibleSelected" class="ph-bold ph-check"></i>
        <i v-else-if="someVisibleSelected" class="ph-bold ph-minus"></i>
      </button>
      <button
        type="button"
        class="pane-col-sort col-name"
        :class="{ active: sortField === 'name' }"
        :aria-sort="sortField === 'name' ? (sortDir === 'asc' ? 'ascending' : 'descending') : undefined"
        title="按名称排序"
        @click="$emit('toggle-sort', 'name')"
      >
        <span>名称</span>
        <i
          v-if="sortField === 'name'"
          :class="sortDir === 'asc' ? 'ph-bold ph-caret-up' : 'ph-bold ph-caret-down'"
          aria-hidden="true"
        ></i>
      </button>
      <button
        type="button"
        class="pane-col-sort col-modified"
        :class="{ active: sortField === 'modified' }"
        :aria-sort="sortField === 'modified' ? (sortDir === 'asc' ? 'ascending' : 'descending') : undefined"
        title="按修改时间排序"
        @click="$emit('toggle-sort', 'modified')"
      >
        <span>修改时间</span>
        <i
          v-if="sortField === 'modified'"
          :class="sortDir === 'asc' ? 'ph-bold ph-caret-up' : 'ph-bold ph-caret-down'"
          aria-hidden="true"
        ></i>
      </button>
      <button
        type="button"
        class="pane-col-sort col-size"
        :class="{ active: sortField === 'size' }"
        :aria-sort="sortField === 'size' ? (sortDir === 'asc' ? 'ascending' : 'descending') : undefined"
        title="按大小排序"
        @click="$emit('toggle-sort', 'size')"
      >
        <span>大小</span>
        <i
          v-if="sortField === 'size'"
          :class="sortDir === 'asc' ? 'ph-bold ph-caret-up' : 'ph-bold ph-caret-down'"
          aria-hidden="true"
        ></i>
      </button>
      <span class="col-actions-spacer" aria-hidden="true"></span>
    </div>

    <div
      class="shuttle-items-scroll"
      :class="{ 'is-drop-armed': dropArmedSelf }"
      :aria-busy="loading"
      role="listbox"
      aria-multiselectable="true"
      @dragover="$emit('pane-dragover', $event)"
      @drop="$emit('pane-drop', $event)"
      @scroll="closeContextMenu"
      @click.self="$emit('clear-selection')"
    >
      <div v-if="dropArmedSelf && dropBannerText" class="shuttle-drop-banner" role="status">
        <i :class="dropBannerIcon"></i>
        <span>{{ dropBannerText }}</span>
      </div>

      <div
        v-if="loading && loadedCount === 0"
        class="shuttle-skeleton-stack"
        aria-hidden="true"
      >
        <div v-for="n in 6" :key="side + '-skel-' + n" class="shuttle-file-line is-skeleton">
          <div class="check-box-square skeleton-block"></div>
          <i class="ph ph-file skeleton-glyph"></i>
          <span class="file-label-col">
            <span class="skeleton-block" :style="{ width: 40 + ((n * (side === 'local' ? 17 : 23)) % 45) + '%' }"></span>
          </span>
          <span class="file-modified-col"><span class="skeleton-block" style="width: 58px; margin-left: auto"></span></span>
          <span class="file-size-col"><span class="skeleton-block" style="width: 38px; margin-left: auto"></span></span>
          <span class="col-actions-spacer"></span>
        </div>
      </div>

      <FileRow
        v-for="item in filteredItems"
        :key="keyOf(item)"
        :item="item"
        :selected="selectedKeys.has(keyOf(item))"
        :any-selected="selectedKeys.size > 0"
        :icon-class="item.is_dir ? 'ph-fill ph-folder file-glyph dir' : fileIconOf(item.name)"
        :search-query="searchQuery"
        :disable-checkbox="item.is_dir && disableDirCheckbox"
        :checkbox-title="item.is_dir ? dirCheckboxTitle : '选择文件（Ctrl+点击多选）'"
        :drop-armed="dropArmedOpposite"
        :can-preview="!item.is_dir && canPreviewFile(item)"
        :can-quick-transfer="canQuickTransferItem(item)"
        :quick-transfer-icon="side === 'local' ? 'ph-bold ph-arrow-right' : 'ph-bold ph-arrow-left'"
        :quick-transfer-title="quickTransferLabel(item)"
        :context-active="contextMenu.open && contextMenu.itemKey === keyOf(item)"
        @select="(ev, forceToggle) => $emit('row-select', item, ev, forceToggle)"
        @open-dir="$emit('open-dir', item.name)"
        @preview="$emit('preview-file', item)"
        @quick-transfer="$emit('quick-transfer', item)"
        @context-menu="openContextMenu($event, item)"
        @drag-start="$emit('row-dragstart', $event, item)"
        @drag-end="$emit('row-dragend')"
      />

      <div v-if="!loading && loadedCount > 0 && filteredItems.length === 0" class="shuttle-empty-tip">
        <template v-if="searchQuery.trim() && activeKindFilter !== 'all'">
          没有匹配「{{ searchQuery }}」的{{ activeKindLabel }}
        </template>
        <template v-else-if="searchQuery.trim()">
          没有匹配「{{ searchQuery }}」的条目
        </template>
        <template v-else>
          当前目录暂无{{ activeKindLabel }}
        </template>
        <template v-if="truncated">（仅筛选已加载的 {{ loadedCount }} / {{ totalCount }} 项）</template>
        <div class="empty-filter-reset-wrap">
          <button type="button" class="empty-filter-reset-btn" @click="$emit('reset-filters')">
            重置筛选
          </button>
        </div>
      </div>

      <button
        v-if="truncated"
        type="button"
        class="load-more-btn"
        :disabled="loading"
        @click="$emit('load-more')"
      >
        <i v-if="loading" class="ph ph-circle-notch spinning"></i>
        <template v-else>加载更多</template>
      </button>

      <div v-if="emptyMessage" class="shuttle-empty-tip">{{ emptyMessage }}</div>
    </div>

    <SelectionBar
      :visible-count="filteredItems.length"
      :selected-count="selectedKeys.size"
      :summary-text="selectionSummaryText"
      :truncated="truncated"
      @select-all="$emit('select-all')"
      @invert="$emit('invert-selection')"
      @clear="$emit('clear-selection')"
    />

    <div class="shuttle-pane-footer" :class="{ 'is-fallback': destFallback }">
      <span class="pane-dest-text" :title="destFullHint">
        <i :class="destIcon"></i>
        <span>保存到 {{ destShortLabel }}</span>
      </span>
      <button
        v-if="destFallback"
        type="button"
        class="pane-switch-inbox-btn"
        @click="$emit('switch-inbox')"
      >
        切换到收件箱
      </button>
    </div>

    <Teleport to="body">
      <div
        v-if="contextMenu.open && contextMenu.item"
        ref="contextMenuRef"
        class="shuttle-context-menu"
        role="menu"
        :style="{ left: contextMenu.x + 'px', top: contextMenu.y + 'px' }"
        @mousedown.stop
        @contextmenu.prevent
      >
        <div class="context-menu-header" :title="contextMenu.item.name">
          {{ contextMenu.item.name }}
        </div>
        <button
          v-if="contextMenu.item.is_dir"
          type="button"
          class="context-menu-item"
          role="menuitem"
          @click="handleContextAction('open-dir')"
        >
          <i class="ph ph-folder-open"></i>
          <span>打开文件夹</span>
        </button>
        <button
          v-if="!contextMenu.item.is_dir && canPreviewFile(contextMenu.item)"
          type="button"
          class="context-menu-item"
          role="menuitem"
          @click="handleContextAction('preview')"
        >
          <i class="ph ph-eye"></i>
          <span>预览内容</span>
        </button>
        <button
          v-if="canQuickTransferItem(contextMenu.item)"
          type="button"
          class="context-menu-item is-primary"
          role="menuitem"
          @click="handleContextAction('transfer')"
        >
          <i :class="side === 'local' ? 'ph-bold ph-arrow-right' : 'ph-bold ph-arrow-left'"></i>
          <span>{{ side === 'local' ? '发送到对方' : '取回本机' }}</span>
        </button>
        <button
          type="button"
          class="context-menu-item"
          role="menuitem"
          :disabled="contextMenu.item.is_dir && disableDirCheckbox"
          @click="handleContextAction('toggle-select')"
        >
          <i :class="selectedKeys.has(contextMenu.itemKey) ? 'ph ph-square' : 'ph ph-check-square'"></i>
          <span>{{ selectedKeys.has(contextMenu.itemKey) ? '取消选择' : '选择' }}</span>
        </button>
        <div class="context-menu-sep" role="separator"></div>
        <button
          type="button"
          class="context-menu-item"
          role="menuitem"
          @click="handleContextAction('copy-name')"
        >
          <i class="ph ph-copy"></i>
          <span>复制名称</span>
        </button>
      </div>
    </Teleport>
  </div>
</template>

<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref } from "vue";
import PathBar from "./PathBar.vue";
import FileRow from "./FileRow.vue";
import SelectionBar from "./SelectionBar.vue";
import type { KnownPlace, VolumeInfo } from "../../api/feisuoBridge";
import type { PaneBookmarkEntry } from "../../composables/useShuttleSelection";
import {
  FILE_KIND_OPTIONS,
  type FileKindFilter,
  type ShuttleFileLike,
  type SortDir,
  type SortField,
} from "../../utils/shuttleList";

const props = defineProps<{
  side: "local" | "remote";
  focused: boolean;
  headerIcon: string;
  headerTitle: string;
  canGoParent: boolean;
  refreshTitle: string;
  loading: boolean;
  addressDisplay: string;
  currentLabel: string;
  rootToken: string;
  inboxTag: string;
  volumeGroupTitle: string;
  volumes: VolumeInfo[];
  places: KnownPlace[];
  crumbs: Array<{ label: string; path: string }>;
  dropdownOpen: boolean;
  favorites?: PaneBookmarkEntry[];
  recentDirs?: PaneBookmarkEntry[];
  isCurrentFavorite?: boolean;
  showFavoriteToggle?: boolean;
  formatVolumeSize: (bytes: number) => string;
  searchQuery: string;
  kindFilter?: FileKindFilter;
  searchAriaLabel: string;
  sortAriaLabel: string;
  sortField: SortField;
  sortDir: SortDir;
  sortOptions?: Array<{ field: SortField; label: string }>;
  truncated: boolean;
  totalCount: number;
  loadedCount: number;
  filteredItems: ShuttleFileLike[];
  selectedKeys: Set<string>;
  keyOf: (item: ShuttleFileLike) => string;
  fileIconOf: (name: string) => string;
  disableDirCheckbox?: boolean;
  dirCheckboxTitle: string;
  canPreviewFile: (item: ShuttleFileLike) => boolean;
  canTransfer?: boolean;
  dropArmedSelf: boolean;
  dropArmedOpposite: boolean;
  dropBannerIcon: string;
  dropBannerText: string;
  emptyMessage: string;
  selectionSummaryText: string;
  destFallback: boolean;
  destIcon: string;
  destShortLabel: string;
  destFullHint: string;
}>();

const emit = defineEmits<{
  (e: "focus-pane"): void;
  (e: "go-parent"): void;
  (e: "refresh"): void;
  (e: "toggle-dropdown"): void;
  (e: "pick-token", token: string): void;
  (e: "pick-crumb", path: string): void;
  (e: "copy-path"): void;
  (e: "copy-name", name: string): void;
  (e: "toggle-favorite"): void;
  (e: "pick-bookmark", bm: PaneBookmarkEntry): void;
  (e: "remove-favorite", key: string): void;
  (e: "clear-recent"): void;
  (e: "update:searchQuery", value: string): void;
  (e: "update:kindFilter", value: FileKindFilter): void;
  (e: "reset-filters"): void;
  (e: "toggle-sort", field: SortField): void;
  (e: "pane-dragover", ev: DragEvent): void;
  (e: "pane-drop", ev: DragEvent): void;
  (e: "row-select", item: ShuttleFileLike, ev?: MouseEvent, forceToggle?: boolean): void;
  (e: "open-dir", name: string): void;
  (e: "preview-file", item: ShuttleFileLike): void;
  (e: "quick-transfer", item: ShuttleFileLike): void;
  (e: "row-dragstart", ev: DragEvent, item: ShuttleFileLike): void;
  (e: "row-dragend"): void;
  (e: "load-more"): void;
  (e: "select-all"): void;
  (e: "toggle-select-all"): void;
  (e: "invert-selection"): void;
  (e: "clear-selection"): void;
  (e: "switch-inbox"): void;
}>();

const searchInputRef = ref<HTMLInputElement | null>(null);
const contextMenuRef = ref<HTMLElement | null>(null);

const contextMenu = reactive<{
  open: boolean;
  x: number;
  y: number;
  itemKey: string;
  item: ShuttleFileLike | null;
}>({
  open: false,
  x: 0,
  y: 0,
  itemKey: "",
  item: null,
});

const activeKindFilter = computed<FileKindFilter>(() => props.kindFilter ?? "all");
const activeKindLabel = computed(
  () => FILE_KIND_OPTIONS.find((o) => o.value === activeKindFilter.value)?.label ?? "条目"
);
const hasActiveFilter = computed(
  () => props.searchQuery.trim().length > 0 || activeKindFilter.value !== "all"
);

const selectableItems = computed(() =>
  props.filteredItems.filter((it) => !(it.is_dir && props.disableDirCheckbox))
);
const selectableVisibleCount = computed(() => selectableItems.value.length);
const selectedVisibleCount = computed(() =>
  selectableItems.value.reduce((acc, it) => acc + (props.selectedKeys.has(props.keyOf(it)) ? 1 : 0), 0)
);
const allVisibleSelected = computed(
  () => selectableVisibleCount.value > 0 && selectedVisibleCount.value === selectableVisibleCount.value
);
const someVisibleSelected = computed(
  () => selectedVisibleCount.value > 0 && selectedVisibleCount.value < selectableVisibleCount.value
);

function canQuickTransferItem(item: ShuttleFileLike): boolean {
  if (props.canTransfer === false) return false;
  if (item.is_dir && props.disableDirCheckbox) return false;
  return true;
}

function quickTransferLabel(item: ShuttleFileLike): string {
  return props.side === "local"
    ? `发送「${item.name}」到对方`
    : `取回「${item.name}」到本机`;
}

function focusSearch() {
  searchInputRef.value?.focus();
  searchInputRef.value?.select();
}

function clearSearchAndFocus() {
  emit("update:searchQuery", "");
  searchInputRef.value?.focus();
}

function onSearchEsc(e: KeyboardEvent) {
  if (props.searchQuery) {
    e.stopPropagation();
    emit("update:searchQuery", "");
  } else {
    searchInputRef.value?.blur();
  }
}

function onPaneMouseUp(e: MouseEvent) {
  if (e.button === 3 && props.canGoParent) {
    e.preventDefault();
    emit("go-parent");
  }
}

async function openContextMenu(e: MouseEvent, item: ShuttleFileLike) {
  emit("focus-pane");
  contextMenu.open = true;
  contextMenu.item = item;
  contextMenu.itemKey = props.keyOf(item);
  contextMenu.x = e.clientX;
  contextMenu.y = e.clientY;
  await nextTick();
  const el = contextMenuRef.value;
  if (!el) return;
  const rect = el.getBoundingClientRect();
  const maxX = window.innerWidth - rect.width - 8;
  const maxY = window.innerHeight - rect.height - 8;
  contextMenu.x = Math.max(8, Math.min(e.clientX, maxX));
  contextMenu.y = Math.max(8, Math.min(e.clientY, maxY));
}

function closeContextMenu() {
  if (!contextMenu.open) return;
  contextMenu.open = false;
  contextMenu.item = null;
  contextMenu.itemKey = "";
}

function handleContextAction(action: "open-dir" | "preview" | "transfer" | "toggle-select" | "copy-name") {
  const item = contextMenu.item;
  closeContextMenu();
  if (!item) return;
  if (action === "open-dir") emit("open-dir", item.name);
  else if (action === "preview") emit("preview-file", item);
  else if (action === "transfer") emit("quick-transfer", item);
  else if (action === "toggle-select") emit("row-select", item, undefined, true);
  else if (action === "copy-name") emit("copy-name", item.name);
}

function onGlobalPointerDown(e: MouseEvent) {
  if (!contextMenu.open) return;
  const el = contextMenuRef.value;
  if (el && el.contains(e.target as Node)) return;
  closeContextMenu();
}

function onGlobalKeyDown(e: KeyboardEvent) {
  if (contextMenu.open && e.key === "Escape") {
    e.stopPropagation();
    e.preventDefault();
    closeContextMenu();
  }
}

onMounted(() => {
  window.addEventListener("mousedown", onGlobalPointerDown, true);
  window.addEventListener("keydown", onGlobalKeyDown, true);
  window.addEventListener("resize", closeContextMenu);
  window.addEventListener("blur", closeContextMenu);
});

onBeforeUnmount(() => {
  window.removeEventListener("mousedown", onGlobalPointerDown, true);
  window.removeEventListener("keydown", onGlobalKeyDown, true);
  window.removeEventListener("resize", closeContextMenu);
  window.removeEventListener("blur", closeContextMenu);
});

defineExpose({ focusSearch });
</script>

<style scoped>
.shuttle-side-pane {
  background: var(--bg-card);
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-lg);
  display: flex;
  flex-direction: column;
  overflow: hidden;
  min-width: 0;
  container-type: inline-size;
  transition: border-color 0.15s;
}
.shuttle-side-pane.is-pane-focused {
  border-color: var(--accent-border);
}
.shuttle-pane-header {
  padding: 10px 12px;
  background: var(--bg-card);
  border-bottom: 1px solid var(--border-subtle);
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 8px;
}
.pane-header-actions {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  flex-shrink: 0;
}
.pane-name {
  font-size: var(--fs-body);
  font-weight: 700;
  display: flex;
  align-items: center;
  gap: 6px;
  color: var(--text-primary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
}
.pane-name-text {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.pane-name > i { flex: 0 0 auto; color: var(--accent-text); }
.pane-count {
  font-size: var(--fs-caption);
  font-variant-numeric: tabular-nums;
  background: var(--bg-active);
  color: var(--accent-on-soft);
  padding: 1px 7px;
  border-radius: var(--radius-pill);
  font-weight: 700;
  flex: 0 0 auto;
}
.pane-refresh-btn {
  width: 26px;
  height: 26px;
  background: none;
  border: 0;
  color: var(--text-secondary);
  cursor: pointer;
  font-size: var(--fs-subtitle);
  border-radius: var(--radius-sm);
  display: grid;
  place-items: center;
  flex-shrink: 0;
  transition: background 0.15s, color 0.15s;
}
.pane-refresh-btn:hover:not(:disabled) { color: var(--accent-text); background: var(--bg-hover-soft); }
.pane-refresh-btn:disabled { opacity: 0.5; cursor: default; }

.pane-toolbar {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 6px 10px;
  border-bottom: 1px solid var(--border-subtle);
  background: var(--bg-card);
  min-width: 0;
}
.pane-search-box {
  width: 100%;
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 3px 8px;
  border-radius: var(--radius-sm);
  background: var(--bg-inset);
  border: 1px solid var(--border-subtle);
  color: var(--text-tertiary);
  transition: border-color 0.15s ease;
}
.pane-search-box:focus-within { border-color: var(--focus-ring); }
.pane-search-input {
  flex: 1;
  min-width: 0;
  border: 0;
  outline: none;
  background: transparent;
  color: var(--text-primary);
  font-size: var(--fs-label);
  font-family: inherit;
  height: 22px;
}
.pane-search-input::placeholder { color: var(--text-tertiary); }
.pane-search-clear {
  border: 0;
  background: transparent;
  color: var(--text-tertiary);
  display: grid;
  place-items: center;
  cursor: pointer;
  padding: 0;
  width: 18px;
  height: 18px;
  border-radius: var(--radius-sm);
  flex-shrink: 0;
}
.pane-search-clear:hover { color: var(--text-primary); background: var(--bg-hover-soft); }

.pane-kind-chips {
  display: flex;
  align-items: center;
  gap: 2px;
  overflow-x: auto;
  scrollbar-width: none;
  min-width: 0;
}
.pane-kind-chips::-webkit-scrollbar {
  display: none;
}
.pane-kind-chip {
  flex: 0 0 auto;
  border: 1px solid transparent;
  background: transparent;
  color: var(--text-secondary);
  font-size: var(--fs-caption);
  font-family: inherit;
  padding: 2px 6px;
  border-radius: var(--radius-pill);
  cursor: pointer;
  white-space: nowrap;
  transition: background-color 0.12s ease, color 0.12s ease, border-color 0.12s ease;
}
.pane-kind-chip:hover {
  background: var(--bg-hover-soft);
  color: var(--text-primary);
}
.pane-kind-chip.active {
  background: var(--accent-soft);
  color: var(--accent-on-soft);
  border-color: var(--accent-border);
  font-weight: 600;
}

.pane-truncated-hint {
  display: flex;
  align-items: center;
  gap: 5px;
  padding: 5px 12px;
  font-size: var(--fs-caption);
  color: var(--warn-on-soft);
  background: var(--warn-soft);
  border-bottom: 1px solid var(--border-subtle);
}

/* 对齐 FileRow 6 列结构的可排序表头 */
.pane-list-header {
  display: grid;
  grid-template-columns: 18px 18px minmax(0, 1fr) 82px 58px 24px;
  gap: 6px;
  align-items: center;
  height: 30px;
  padding: 0 14px;
  background: var(--bg-row-soft);
  border-bottom: 1px solid var(--border-subtle);
  flex-shrink: 0;
}
.header-select-all-btn {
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
  transition: border-color 0.12s ease, background-color 0.12s ease;
}
.header-select-all-btn:hover:not(:disabled) {
  border-color: var(--accent);
}
.header-select-all-btn.is-checked,
.header-select-all-btn.is-mixed {
  background: var(--accent);
  border-color: var(--accent);
}
.header-select-all-btn:disabled {
  border-color: var(--border-subtle);
  cursor: not-allowed;
  opacity: 0.45;
}
.pane-col-sort {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  border: 0;
  background: transparent;
  color: var(--text-tertiary);
  font-size: var(--fs-caption);
  font-weight: 600;
  font-family: inherit;
  height: 24px;
  padding: 0 2px;
  border-radius: var(--radius-sm);
  cursor: pointer;
  white-space: nowrap;
  min-width: 0;
  transition: color 0.12s ease, background-color 0.12s ease;
}
.pane-col-sort:hover {
  color: var(--text-primary);
  background: var(--bg-hover-soft);
}
.pane-col-sort.active {
  color: var(--accent-text);
}
.pane-col-sort.col-name {
  grid-column: 2 / 4;
  justify-self: start;
}
.pane-col-sort.col-modified,
.pane-col-sort.col-size {
  justify-self: end;
}
.col-actions-spacer {
  min-width: 0;
}

.shuttle-items-scroll {
  flex: 1;
  overflow-y: auto;
  padding: 4px 6px;
  display: flex;
  flex-direction: column;
  gap: 1px;
  border-radius: var(--radius-md);
  transition: box-shadow 0.12s, background 0.12s;
}
.shuttle-items-scroll.is-drop-armed {
  box-shadow: inset 0 0 0 2px var(--accent);
  background: color-mix(in srgb, var(--accent) 7%, transparent);
}
.shuttle-drop-banner {
  position: sticky;
  top: 0;
  z-index: var(--z-drop-focus);
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 6px 10px;
  margin-bottom: 4px;
  border-radius: var(--radius-md);
  background: var(--accent-soft);
  border: 1px solid var(--accent-border);
  color: var(--accent-on-soft);
  font-size: var(--fs-caption);
  font-weight: 600;
}
.shuttle-skeleton-stack {
  display: flex;
  flex-direction: column;
  gap: 1px;
  pointer-events: none;
  user-select: none;
}
.shuttle-file-line.is-skeleton {
  display: grid;
  grid-template-columns: 18px 18px minmax(0, 1fr) 82px 58px 24px;
  gap: 6px;
  align-items: center;
  height: 36px;
  min-height: 36px;
  padding: 0 8px;
  cursor: default;
}
.skeleton-glyph { opacity: 0.28; justify-self: center; }
.skeleton-block {
  display: block;
  height: 9px;
  border-radius: var(--radius-sm);
  background: var(--bg-hover-soft);
  animation: pane-skeleton-breathe 1.6s ease-in-out infinite;
}
.check-box-square.skeleton-block { width: 15px; height: 15px; justify-self: center; }
.file-modified-col,
.file-size-col {
  min-width: 0;
}
@keyframes pane-skeleton-breathe {
  0%, 100% { opacity: 0.45; }
  50% { opacity: 0.85; }
}
.load-more-btn {
  margin: 6px auto 2px;
  padding: 5px 14px;
  border-radius: var(--radius-pill);
  border: 1px solid var(--border-subtle);
  background: var(--bg-inset);
  color: var(--text-secondary);
  font-size: var(--fs-caption);
  font-family: inherit;
  cursor: pointer;
}
.load-more-btn:hover:not(:disabled) {
  background: var(--bg-hover-soft);
  color: var(--text-primary);
}
.shuttle-empty-tip {
  padding: 28px 14px;
  text-align: center;
  color: var(--text-tertiary);
  font-size: var(--fs-label);
  line-height: 1.6;
}
.empty-filter-reset-wrap {
  margin-top: 10px;
}
.empty-filter-reset-btn {
  border: 1px solid var(--border-subtle);
  background: var(--bg-inset);
  color: var(--text-primary);
  font-size: var(--fs-caption);
  font-family: inherit;
  padding: 4px 12px;
  border-radius: var(--radius-pill);
  cursor: pointer;
}
.empty-filter-reset-btn:hover {
  background: var(--bg-hover-soft);
  border-color: var(--border-strong);
}

.shuttle-pane-footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 6px 10px;
  border-top: 1px solid var(--border-subtle);
  background: var(--bg-row-soft);
  font-size: var(--fs-caption);
  color: var(--text-secondary);
  min-width: 0;
}
.shuttle-pane-footer.is-fallback {
  background: var(--warn-soft);
  color: var(--warn-on-soft);
}
.pane-dest-text {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.pane-switch-inbox-btn {
  flex: 0 0 auto;
  border: 1px solid var(--warn-border);
  background: var(--bg-card);
  color: var(--text-primary);
  border-radius: var(--radius-sm);
  padding: 2px 7px;
  font-size: var(--fs-caption);
  font-weight: 600;
  font-family: inherit;
  cursor: pointer;
  white-space: nowrap;
}
.pane-switch-inbox-btn:hover { background: var(--bg-card-hover); }

/* 右键快捷菜单 */
.shuttle-context-menu {
  position: fixed;
  z-index: var(--z-overlay);
  min-width: 176px;
  max-width: 240px;
  padding: 5px;
  border-radius: var(--radius-md);
  background: var(--bg-elevated);
  border: 1px solid var(--border-strong);
  box-shadow: var(--shadow-modal);
  display: flex;
  flex-direction: column;
  gap: 1px;
}
.context-menu-header {
  padding: 5px 8px 4px;
  font-size: var(--fs-caption);
  font-weight: 600;
  color: var(--text-tertiary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  border-bottom: 1px solid var(--border-subtle);
  margin-bottom: 3px;
}
.context-menu-item {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  padding: 6px 8px;
  border: 0;
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--text-primary);
  font-size: var(--fs-label);
  font-family: inherit;
  text-align: left;
  cursor: pointer;
  transition: background-color 0.1s ease;
}
.context-menu-item > i {
  font-size: var(--fs-subtitle);
  color: var(--text-secondary);
  flex-shrink: 0;
}
.context-menu-item:hover:not(:disabled) {
  background: var(--bg-hover-soft);
}
.context-menu-item.is-primary {
  color: var(--accent-text);
  font-weight: 600;
}
.context-menu-item.is-primary > i {
  color: var(--accent-text);
}
.context-menu-item:disabled {
  color: var(--text-tertiary);
  cursor: not-allowed;
}
.context-menu-sep {
  height: 1px;
  background: var(--border-subtle);
  margin: 3px 4px;
}

@container (max-width: 400px) {
  .pane-list-header,
  .shuttle-file-line.is-skeleton {
    grid-template-columns: 18px 18px minmax(0, 1fr) 58px 24px;
    gap: 5px;
  }
  .pane-col-sort.col-modified,
  .shuttle-file-line.is-skeleton .file-modified-col {
    display: none;
  }
}
@container (max-width: 295px) {
  .pane-list-header {
    grid-template-columns: 18px 18px minmax(0, 1fr) 24px;
    gap: 4px;
    padding: 0 12px;
  }
  .shuttle-file-line.is-skeleton {
    grid-template-columns: 18px 18px minmax(0, 1fr) 24px;
    gap: 4px;
    padding: 0 6px;
  }
  .pane-col-sort.col-size,
  .shuttle-file-line.is-skeleton .file-size-col {
    display: none;
  }
}
@media (max-width: 740px) {
  .shuttle-pane-header {
    padding: 8px 10px;
  }
  .pane-toolbar {
    padding: 5px 8px;
  }
}
</style>

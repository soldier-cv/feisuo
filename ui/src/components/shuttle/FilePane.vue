<template>
  <div
    class="shuttle-side-pane"
    :class="{ 'is-pane-focused': focused }"
    @mousedown="$emit('focus-pane')"
    @focusin="$emit('focus-pane')"
  >
    <div class="shuttle-pane-header">
      <div class="pane-name">
        <i :class="headerIcon"></i>
        <span class="pane-name-text" :title="headerTitle">{{ headerTitle }}</span>
        <span class="pane-count">{{ filteredItems.length }}</span>
      </div>
      <div class="pane-header-actions">
        <button
          type="button"
          class="pane-refresh-btn"
          :disabled="!canGoParent"
          title="返回上一级 (Backspace)"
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
          :value="searchQuery"
          type="text"
          class="pane-search-input"
          placeholder="筛选当前目录…"
          :aria-label="searchAriaLabel"
          @input="$emit('update:searchQuery', ($event.target as HTMLInputElement).value)"
        />
        <button
          v-if="searchQuery"
          type="button"
          class="pane-search-clear"
          title="清空搜索"
          @click="$emit('update:searchQuery', '')"
        >
          <i class="ph ph-x"></i>
        </button>
      </div>
      <div class="pane-sort-group" role="group" :aria-label="sortAriaLabel">
        <button
          v-for="opt in sortOptions"
          :key="side + '-sort-' + opt.field"
          type="button"
          class="pane-sort-btn"
          :class="{ active: sortField === opt.field }"
          :title="'按' + opt.label + '排序'"
          @click="$emit('toggle-sort', opt.field)"
        >
          <span>{{ opt.label }}</span>
          <i
            v-if="sortField === opt.field"
            :class="sortDir === 'asc' ? 'ph ph-arrow-up' : 'ph ph-arrow-down'"
          ></i>
        </button>
      </div>
    </div>

    <div v-if="truncated" class="pane-truncated-hint">
      <i class="ph ph-warning"></i>
      <span>
        共 {{ totalCount }} 项，已加载 {{ loadedCount }} 项
        <template v-if="searchQuery.trim()">（筛选仅覆盖已加载项，点下方加载更多扩大范围）</template>
        <template v-else>（排序与全选仅覆盖已加载项）</template>
      </span>
    </div>

    <div
      class="shuttle-items-scroll"
      :class="{ 'is-drop-armed': dropArmedSelf }"
      :aria-busy="loading"
      @dragover="$emit('pane-dragover', $event)"
      @drop="$emit('pane-drop', $event)"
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
          <span class="file-tail-col"><span class="skeleton-block" style="width: 34px"></span></span>
        </div>
      </div>

      <FileRow
        v-for="item in filteredItems"
        :key="keyOf(item)"
        :item="item"
        :selected="selectedKeys.has(keyOf(item))"
        :icon-class="item.is_dir ? 'ph-fill ph-folder file-glyph dir' : fileIconOf(item.name)"
        :disable-checkbox="item.is_dir && disableDirCheckbox"
        :checkbox-title="item.is_dir ? dirCheckboxTitle : '选择文件'"
        :drop-armed="dropArmedOpposite"
        :can-preview="!item.is_dir && canPreviewFile(item)"
        @select="$emit('row-select', item, $event)"
        @open-dir="$emit('open-dir', item.name)"
        @preview="$emit('preview-file', item)"
        @drag-start="$emit('row-dragstart', $event, item)"
        @drag-end="$emit('row-dragend')"
      />

      <div v-if="!loading && loadedCount > 0 && filteredItems.length === 0" class="shuttle-empty-tip">
        没有匹配「{{ searchQuery }}」的条目
        <template v-if="truncated">（仅搜索已加载的 {{ loadedCount }} / {{ totalCount }} 项）</template>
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
  </div>
</template>

<script setup lang="ts">
import PathBar from "./PathBar.vue";
import FileRow from "./FileRow.vue";
import SelectionBar from "./SelectionBar.vue";
import type { KnownPlace, VolumeInfo } from "../../api/feisuoBridge";
import type { PaneBookmarkEntry } from "../../composables/useShuttleSelection";
import type { ShuttleFileLike, SortDir, SortField } from "../../utils/shuttleList";

defineProps<{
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
  searchAriaLabel: string;
  sortAriaLabel: string;
  sortField: SortField;
  sortDir: SortDir;
  sortOptions: Array<{ field: SortField; label: string }>;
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

defineEmits<{
  (e: "focus-pane"): void;
  (e: "go-parent"): void;
  (e: "refresh"): void;
  (e: "toggle-dropdown"): void;
  (e: "pick-token", token: string): void;
  (e: "pick-crumb", path: string): void;
  (e: "copy-path"): void;
  (e: "toggle-favorite"): void;
  (e: "pick-bookmark", bm: PaneBookmarkEntry): void;
  (e: "remove-favorite", key: string): void;
  (e: "clear-recent"): void;
  (e: "update:searchQuery", value: string): void;
  (e: "toggle-sort", field: SortField): void;
  (e: "pane-dragover", ev: DragEvent): void;
  (e: "pane-drop", ev: DragEvent): void;
  (e: "row-select", item: ShuttleFileLike, ev?: MouseEvent): void;
  (e: "open-dir", name: string): void;
  (e: "preview-file", item: ShuttleFileLike): void;
  (e: "row-dragstart", ev: DragEvent, item: ShuttleFileLike): void;
  (e: "row-dragend"): void;
  (e: "load-more"): void;
  (e: "select-all"): void;
  (e: "invert-selection"): void;
  (e: "clear-selection"): void;
  (e: "switch-inbox"): void;
}>();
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
  align-items: center;
  gap: 6px;
  padding: 5px 8px;
  border-bottom: 1px solid var(--border-subtle);
  background: var(--bg-card);
  min-width: 0;
}
.pane-search-box {
  flex: 1 1 88px;
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 5px;
  padding: 2px 7px;
  border-radius: var(--radius-sm);
  background: var(--bg-inset);
  border: 1px solid var(--border-subtle);
  color: var(--text-tertiary);
}
.pane-search-box:focus-within { border-color: var(--focus-ring); }
.pane-search-input {
  flex: 1;
  min-width: 0;
  border: 0;
  outline: none;
  background: transparent;
  color: var(--text-primary);
  font-size: var(--fs-caption);
  font-family: inherit;
  height: 20px;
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
  width: 16px;
  height: 16px;
  flex-shrink: 0;
}
.pane-search-clear:hover { color: var(--text-primary); }
.pane-sort-group {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  flex-shrink: 0;
}
.pane-sort-btn {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  padding: 2px 6px;
  border: 1px solid transparent;
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--text-secondary);
  font-size: var(--fs-caption);
  font-family: inherit;
  cursor: pointer;
  white-space: nowrap;
}
.pane-sort-btn:hover { background: var(--bg-hover-soft); color: var(--text-primary); }
.pane-sort-btn.active {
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
.shuttle-items-scroll {
  flex: 1;
  overflow-y: auto;
  padding: 6px;
  display: flex;
  flex-direction: column;
  gap: 2px;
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
  pointer-events: none;
  user-select: none;
}
.shuttle-file-line.is-skeleton {
  display: grid;
  grid-template-columns: 18px 18px minmax(0, 1fr) auto;
  gap: 6px;
  align-items: center;
  height: 36px;
  min-height: 36px;
  padding: 0 8px;
  cursor: default;
}
.skeleton-glyph { opacity: 0.28; }
.skeleton-block {
  display: block;
  height: 9px;
  border-radius: var(--radius-sm);
  background: var(--bg-hover-soft);
  animation: pane-skeleton-breathe 1.6s ease-in-out infinite;
}
.check-box-square.skeleton-block { width: 15px; height: 15px; }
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

@container (max-width: 245px) {
  .pane-toolbar {
    flex-wrap: wrap;
    gap: 4px;
  }
}
@media (max-width: 740px) {
  .shuttle-pane-header {
    padding: 8px 10px;
  }
}
</style>

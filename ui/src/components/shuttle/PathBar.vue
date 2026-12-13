<template>
  <div class="pane-address-bar" :title="addressDisplay">
    <div
      v-if="hasDropdown"
      class="custom-dropdown-wrap"
    >
      <button
        type="button"
        class="custom-dropdown-trigger"
        :class="{ 'is-active': dropdownOpen }"
        @click="$emit('toggle-dropdown')"
        title="选择要浏览的位置"
      >
        <i class="ph ph-hard-drives"></i>
        <span class="dropdown-trigger-text">{{ currentLabel }}</span>
        <i class="ph ph-caret-down dropdown-trigger-caret" :class="{ 'is-open': dropdownOpen }"></i>
      </button>
      <div v-if="dropdownOpen" class="custom-dropdown-panel">
        <button
          type="button"
          class="dropdown-menu-item"
          :class="{ 'is-selected': rootToken === '' }"
          @click="$emit('pick-token', '')"
        >
          <i class="ph ph-tray"></i>
          <span class="item-main-text">收件箱</span>
          <span class="item-tag-text">{{ inboxTag }}</span>
        </button>

        <template v-if="favorites && favorites.length > 0">
          <div class="dropdown-group-header">
            <span>收藏目录</span>
          </div>
          <div
            v-for="fav in favorites"
            :key="'fav-' + fav.key"
            class="dropdown-bookmark-row"
          >
            <button
              type="button"
              class="dropdown-menu-item bookmark-item-btn"
              :title="fav.label"
              @click="$emit('pick-bookmark', fav)"
            >
              <i class="ph-fill ph-star bookmark-star-icon"></i>
              <span class="item-main-text">{{ fav.label }}</span>
            </button>
            <button
              type="button"
              class="bookmark-remove-btn"
              title="取消收藏"
              @click.stop="$emit('remove-favorite', fav.key)"
            >
              <i class="ph ph-x"></i>
            </button>
          </div>
        </template>

        <template v-if="recentDirs && recentDirs.length > 0">
          <div class="dropdown-group-header with-action">
            <span>最近访问</span>
            <button
              type="button"
              class="dropdown-clear-link"
              @click.stop="$emit('clear-recent')"
            >
              清除
            </button>
          </div>
          <button
            v-for="rec in recentDirs"
            :key="'rec-' + rec.key"
            type="button"
            class="dropdown-menu-item"
            :title="rec.label"
            @click="$emit('pick-bookmark', rec)"
          >
            <i class="ph ph-clock-counter-clockwise"></i>
            <span class="item-main-text">{{ rec.label }}</span>
          </button>
        </template>

        <div v-if="places.length > 0" class="dropdown-group-header">常用位置</div>
        <button
          v-for="p in places"
          :key="p.key"
          type="button"
          class="dropdown-menu-item"
          :class="{ 'is-selected': rootToken === 'p:' + p.key }"
          :title="p.path"
          @click="$emit('pick-token', 'p:' + p.key)"
        >
          <i class="ph ph-folder"></i>
          <span class="item-main-text">{{ p.label }}</span>
        </button>

        <div v-if="volumes.length > 0" class="dropdown-group-header">{{ volumeGroupTitle }}</div>
        <button
          v-for="v in volumes"
          :key="v.id"
          type="button"
          class="dropdown-menu-item"
          :class="{ 'is-selected': rootToken === 'v:' + v.id }"
          @click="$emit('pick-token', 'v:' + v.id)"
        >
          <i class="ph ph-hard-drive"></i>
          <span class="item-main-text">{{ v.label }}</span>
          <span v-if="v.free_bytes > 0" class="item-sub-text">剩 {{ formatVolumeSize(v.free_bytes) }}</span>
        </button>
      </div>
    </div>

    <div class="pane-breadcrumb" :title="addressDisplay">
      <template v-for="(c, ci) in crumbs" :key="c.path + ci">
        <i v-if="ci > 0" class="ph ph-caret-right crumb-sep"></i>
        <button
          type="button"
          class="crumb-item"
          :class="{ 'is-current': ci === crumbs.length - 1 }"
          :title="c.label"
          @click="$emit('pick-crumb', c.path)"
        >
          {{ c.label }}
        </button>
      </template>
    </div>

    <button
      v-if="showFavoriteToggle"
      type="button"
      class="crumb-action-btn"
      :class="{ 'is-starred': isCurrentFavorite }"
      :title="isCurrentFavorite ? '取消收藏当前目录' : '收藏当前目录'"
      @click="$emit('toggle-favorite')"
    >
      <i :class="isCurrentFavorite ? 'ph-fill ph-star' : 'ph ph-star'"></i>
    </button>

    <button
      type="button"
      class="crumb-copy-btn"
      :title="'复制路径：' + addressDisplay"
      @click="$emit('copy-path')"
    >
      <i class="ph ph-copy"></i>
    </button>
  </div>
</template>

<script setup lang="ts">
import { computed } from "vue";
import type { KnownPlace, VolumeInfo } from "../../api/feisuoBridge";
import type { PaneBookmarkEntry } from "../../composables/useShuttleSelection";

const props = defineProps<{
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
}>();

defineEmits<{
  (e: "toggle-dropdown"): void;
  (e: "pick-token", token: string): void;
  (e: "pick-crumb", path: string): void;
  (e: "copy-path"): void;
  (e: "toggle-favorite"): void;
  (e: "pick-bookmark", bm: PaneBookmarkEntry): void;
  (e: "remove-favorite", key: string): void;
  (e: "clear-recent"): void;
}>();

const hasDropdown = computed(
  () =>
    props.volumes.length > 0 ||
    props.places.length > 0 ||
    (props.favorites?.length ?? 0) > 0 ||
    (props.recentDirs?.length ?? 0) > 0
);
</script>

<style scoped>
.pane-address-bar {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 6px 10px;
  background: var(--bg-row-soft);
  border-bottom: 1px solid var(--border-subtle);
  font-size: var(--fs-label);
  color: var(--text-secondary);
  min-width: 0;
}
.custom-dropdown-wrap {
  position: relative;
  display: inline-flex;
  align-items: center;
  flex: 0 0 auto;
}
.custom-dropdown-trigger {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  background: var(--bg-inset);
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-md);
  padding: 2px 7px;
  color: var(--text-primary);
  font-size: var(--fs-label);
  font-family: inherit;
  cursor: pointer;
  outline: none;
  transition: background 0.15s ease, border-color 0.15s ease, box-shadow 0.15s ease;
  min-width: 72px;
  max-width: 132px;
}
.custom-dropdown-trigger:hover,
.custom-dropdown-trigger.is-active {
  background: var(--bg-hover-soft);
  border-color: var(--border-strong);
}
.custom-dropdown-trigger:focus-visible,
.custom-dropdown-trigger.is-active {
  border-color: var(--focus-ring);
  box-shadow: 0 0 0 1px var(--focus-ring);
}
.dropdown-trigger-text {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  text-align: left;
}
.dropdown-trigger-caret {
  font-size: var(--fs-caption);
  color: var(--text-tertiary);
  transition: transform 0.2s ease;
}
.dropdown-trigger-caret.is-open { transform: rotate(180deg); }
.custom-dropdown-panel {
  position: absolute;
  top: calc(100% + 4px);
  left: 0;
  z-index: var(--z-overlay);
  min-width: 216px;
  max-width: 280px;
  max-height: 300px;
  overflow-y: auto;
  overscroll-behavior: contain;
  background: var(--bg-elevated);
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-md);
  box-shadow: var(--shadow-modal);
  padding: 6px;
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.dropdown-group-header {
  font-size: var(--fs-caption);
  font-weight: 700;
  color: var(--text-tertiary);
  padding: 6px 8px 3px;
  user-select: none;
}
.dropdown-group-header.with-action {
  display: flex;
  align-items: center;
  justify-content: space-between;
}
.dropdown-clear-link {
  border: 0;
  background: transparent;
  color: var(--text-secondary);
  font-size: var(--fs-caption);
  font-family: inherit;
  cursor: pointer;
  padding: 0 4px;
}
.dropdown-clear-link:hover { color: var(--danger-text); }
.dropdown-menu-item {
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
  transition: background 0.12s;
}
.dropdown-menu-item:hover { background: var(--bg-hover-soft); }
.dropdown-menu-item.is-selected { background: var(--bg-active); color: var(--accent-on-soft); font-weight: 600; }
.dropdown-menu-item > i { font-size: var(--fs-subtitle); color: var(--text-secondary); flex-shrink: 0; }
.dropdown-menu-item.is-selected > i { color: var(--accent-text); }
.bookmark-star-icon { color: var(--warn-text); }
.dropdown-bookmark-row {
  display: flex;
  align-items: center;
  gap: 2px;
}
.bookmark-item-btn { flex: 1; min-width: 0; }
.bookmark-remove-btn {
  width: 22px;
  height: 22px;
  border: 0;
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--text-tertiary);
  display: grid;
  place-items: center;
  cursor: pointer;
  flex-shrink: 0;
}
.bookmark-remove-btn:hover { background: var(--bg-hover-soft); color: var(--danger-text); }
.item-main-text {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.item-tag-text,
.item-sub-text {
  font-size: var(--fs-caption);
  color: var(--text-tertiary);
  flex-shrink: 0;
}
.pane-breadcrumb {
  flex: 1;
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 2px;
  font-size: var(--fs-caption);
  overflow: hidden;
}
.crumb-copy-btn,
.crumb-action-btn {
  width: 24px;
  height: 24px;
  border: 0;
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--text-tertiary);
  display: grid;
  place-items: center;
  cursor: pointer;
  flex-shrink: 0;
}
.crumb-copy-btn:hover,
.crumb-action-btn:hover { background: var(--bg-hover-soft); color: var(--text-primary); }
.crumb-action-btn.is-starred { color: var(--warn-text); }
.crumb-item {
  background: none;
  border: 0;
  color: var(--text-secondary);
  cursor: pointer;
  font-size: var(--fs-caption);
  padding: 2px 5px;
  border-radius: var(--radius-sm);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  min-width: 24px;
  flex: 0 1 auto;
  font-family: inherit;
}
.crumb-item:hover { color: var(--accent-text); background: var(--bg-hover-soft); }
.crumb-item.is-current {
  color: var(--text-primary);
  font-weight: 600;
  cursor: default;
  flex: 0 1 auto;
  min-width: 44px;
}
.crumb-sep { color: var(--text-tertiary); font-size: var(--fs-caption); flex-shrink: 0; }

@container (max-width: 245px) {
  .custom-dropdown-trigger {
    min-width: 58px;
    max-width: 96px;
    padding: 2px 5px;
  }
}
</style>

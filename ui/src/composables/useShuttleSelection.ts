import { computed, ref, type Ref } from "vue";
import {
  filterAndSortEntries,
  type FileKindFilter,
  type ShuttleFileLike,
  type SortDir,
  type SortField,
} from "../utils/shuttleList";

export interface PaneBookmarkEntry {
  key: string;
  label: string;
  volume: string;
  relPath: string;
}

export function useShuttlePaneControls<T extends ShuttleFileLike>(options: {
  items: Ref<T[]>;
  selectedKeys: Ref<Set<string>>;
  keyOf: (item: T) => string;
  canSelect?: (item: T) => boolean;
  onSelectBlocked?: (item: T) => void;
}) {
  const searchQuery = ref("");
  const kindFilter = ref<FileKindFilter>("all");
  const sortField = ref<SortField>("name");
  const sortDir = ref<SortDir>("asc");
  const anchorKey = ref("");

  const filteredItems = computed(() =>
    filterAndSortEntries(
      options.items.value,
      searchQuery.value,
      sortField.value,
      sortDir.value,
      kindFilter.value
    )
  );

  const hasActiveFilter = computed(
    () => searchQuery.value.trim().length > 0 || kindFilter.value !== "all"
  );

  function toggleSort(field: SortField) {
    if (sortField.value === field) {
      sortDir.value = sortDir.value === "asc" ? "desc" : "asc";
    } else {
      sortField.value = field;
      sortDir.value = field === "name" ? "asc" : "desc";
    }
  }

  function isSelectable(item: T): boolean {
    return options.canSelect ? options.canSelect(item) : true;
  }

  function toggleItem(item: T) {
    if (!isSelectable(item)) {
      options.onSelectBlocked?.(item);
      return;
    }
    const key = options.keyOf(item);
    if (options.selectedKeys.value.has(key)) options.selectedKeys.value.delete(key);
    else options.selectedKeys.value.add(key);
  }

  function handleRowSelect(item: T, e?: MouseEvent, forceToggle = false) {
    if (!isSelectable(item)) {
      options.onSelectBlocked?.(item);
      return;
    }
    const key = options.keyOf(item);
    if (e?.shiftKey && anchorKey.value) {
      const list = filteredItems.value;
      const aIdx = list.findIndex((it) => options.keyOf(it) === anchorKey.value);
      const bIdx = list.findIndex((it) => options.keyOf(it) === key);
      if (aIdx >= 0 && bIdx >= 0) {
        if (!(e.ctrlKey || e.metaKey)) {
          options.selectedKeys.value.clear();
        }
        const [start, end] = aIdx <= bIdx ? [aIdx, bIdx] : [bIdx, aIdx];
        for (let i = start; i <= end; i++) {
          if (!isSelectable(list[i])) continue;
          options.selectedKeys.value.add(options.keyOf(list[i]));
        }
        return;
      }
    }
    // Windows 资源管理器交互：复选框或 Ctrl/Cmd+点击 切换多选；普通单击仅选中当前项
    if (forceToggle || e?.ctrlKey || e?.metaKey) {
      toggleItem(item);
      anchorKey.value = key;
      return;
    }
    options.selectedKeys.value.clear();
    options.selectedKeys.value.add(key);
    anchorKey.value = key;
  }

  function selectAllVisible() {
    for (const item of filteredItems.value) {
      if (!isSelectable(item)) continue;
      options.selectedKeys.value.add(options.keyOf(item));
    }
  }

  function toggleSelectAllVisible() {
    const selectable = filteredItems.value.filter(isSelectable);
    if (selectable.length === 0) return;
    const allSelected = selectable.every((it) =>
      options.selectedKeys.value.has(options.keyOf(it))
    );
    if (allSelected) {
      for (const it of selectable) {
        options.selectedKeys.value.delete(options.keyOf(it));
      }
    } else {
      for (const it of selectable) {
        options.selectedKeys.value.add(options.keyOf(it));
      }
    }
  }

  function invertVisible() {
    for (const item of filteredItems.value) {
      if (!isSelectable(item)) continue;
      const k = options.keyOf(item);
      if (options.selectedKeys.value.has(k)) options.selectedKeys.value.delete(k);
      else options.selectedKeys.value.add(k);
    }
  }

  function clearSelection() {
    options.selectedKeys.value.clear();
    anchorKey.value = "";
  }

  function resetFilters() {
    searchQuery.value = "";
    kindFilter.value = "all";
  }

  function resetView() {
    searchQuery.value = "";
    kindFilter.value = "all";
    anchorKey.value = "";
  }

  return {
    searchQuery,
    kindFilter,
    sortField,
    sortDir,
    anchorKey,
    filteredItems,
    hasActiveFilter,
    toggleSort,
    toggleItem,
    handleRowSelect,
    selectAllVisible,
    toggleSelectAllVisible,
    invertVisible,
    clearSelection,
    resetFilters,
    resetView,
  };
}

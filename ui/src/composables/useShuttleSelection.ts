import { computed, ref, type Ref } from "vue";
import {
  filterAndSortEntries,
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
  const sortField = ref<SortField>("name");
  const sortDir = ref<SortDir>("asc");
  const anchorKey = ref("");

  const filteredItems = computed(() =>
    filterAndSortEntries(
      options.items.value,
      searchQuery.value,
      sortField.value,
      sortDir.value
    )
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

  function handleRowSelect(item: T, e?: MouseEvent) {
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
        const [start, end] = aIdx <= bIdx ? [aIdx, bIdx] : [bIdx, aIdx];
        for (let i = start; i <= end; i++) {
          if (!isSelectable(list[i])) continue;
          options.selectedKeys.value.add(options.keyOf(list[i]));
        }
        return;
      }
    }
    toggleItem(item);
    anchorKey.value = key;
  }

  function selectAllVisible() {
    for (const item of filteredItems.value) {
      if (!isSelectable(item)) continue;
      options.selectedKeys.value.add(options.keyOf(item));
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

  function resetView() {
    searchQuery.value = "";
    anchorKey.value = "";
  }

  return {
    searchQuery,
    sortField,
    sortDir,
    anchorKey,
    filteredItems,
    toggleSort,
    toggleItem,
    handleRowSelect,
    selectAllVisible,
    invertVisible,
    clearSelection,
    resetView,
  };
}

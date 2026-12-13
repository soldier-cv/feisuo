import { ref } from "vue";
import type { PaneBookmarkEntry } from "./useShuttleSelection";

const STORAGE_KEY = "feisuo.shuttle.bookmarks.v1";
const MAX_RECENT = 8;
const MAX_FAVORITES = 16;

interface ScopeBookmarks {
  favorites: PaneBookmarkEntry[];
  recent: PaneBookmarkEntry[];
}

interface StoredBookmarks {
  local: ScopeBookmarks;
  devices: Record<string, ScopeBookmarks>;
}

function emptyScope(): ScopeBookmarks {
  return { favorites: [], recent: [] };
}

function makeKey(volume: string, relPath: string): string {
  const norm = relPath.replace(/\\/g, "/").replace(/^\/+|\/+$/g, "");
  return `${volume || "INBOX"}::${norm}`;
}

function makeLabel(volume: string, relPath: string): string {
  const norm = relPath.replace(/\\/g, "/").replace(/^\/+|\/+$/g, "");
  if (!volume) {
    return norm ? `收件箱 / ${norm.split("/").join(" / ")}` : "收件箱";
  }
  if (/^[A-Za-z]:$/.test(volume)) {
    return norm ? `${volume}\\${norm.replace(/\//g, "\\")}` : `${volume}\\`;
  }
  const cleanVol = volume === "/" ? "" : volume.replace(/\/+$/, "");
  if (volume === "/") {
    return norm ? `/${norm}` : "/";
  }
  return norm ? `${cleanVol}/${norm}` : cleanVol;
}

function normalizeScope(raw: unknown): ScopeBookmarks {
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) {
    return emptyScope();
  }
  const obj = raw as Partial<ScopeBookmarks>;
  return {
    favorites: Array.isArray(obj.favorites) ? obj.favorites : [],
    recent: Array.isArray(obj.recent) ? obj.recent : [],
  };
}

function loadInitial(): StoredBookmarks {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return { local: emptyScope(), devices: {} };
    const parsed = JSON.parse(raw) as Partial<StoredBookmarks>;
    const devices: Record<string, ScopeBookmarks> = {};
    if (parsed.devices && typeof parsed.devices === "object" && !Array.isArray(parsed.devices)) {
      for (const [id, scope] of Object.entries(parsed.devices)) {
        devices[id] = normalizeScope(scope);
      }
    }
    return {
      local: normalizeScope(parsed.local),
      devices,
    };
  } catch {
    return { local: emptyScope(), devices: {} };
  }
}

export function useShuttleBookmarks() {
  const state = ref<StoredBookmarks>(loadInitial());

  function persist() {
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(state.value));
    } catch {
      /* 忽略存储受限异常 */
    }
  }

  function scopeOf(deviceId?: string): ScopeBookmarks {
    if (!deviceId) return state.value.local;
    if (!state.value.devices[deviceId]) {
      state.value.devices[deviceId] = emptyScope();
    }
    return state.value.devices[deviceId];
  }

  function getFavorites(deviceId?: string): PaneBookmarkEntry[] {
    if (deviceId && !state.value.devices[deviceId]) return [];
    return (deviceId ? state.value.devices[deviceId] : state.value.local).favorites;
  }

  function getRecent(deviceId?: string): PaneBookmarkEntry[] {
    if (deviceId && !state.value.devices[deviceId]) return [];
    return (deviceId ? state.value.devices[deviceId] : state.value.local).recent;
  }

  function isFavorite(volume: string, relPath: string, deviceId?: string): boolean {
    const key = makeKey(volume, relPath);
    return getFavorites(deviceId).some((f) => f.key === key);
  }

  function toggleFavorite(volume: string, relPath: string, deviceId?: string): boolean {
    const scope = scopeOf(deviceId);
    const key = makeKey(volume, relPath);
    const idx = scope.favorites.findIndex((f) => f.key === key);
    if (idx >= 0) {
      scope.favorites.splice(idx, 1);
      persist();
      return false;
    }
    const norm = relPath.replace(/\\/g, "/").replace(/^\/+|\/+$/g, "");
    scope.favorites.unshift({
      key,
      label: makeLabel(volume, norm),
      volume,
      relPath: norm,
    });
    if (scope.favorites.length > MAX_FAVORITES) {
      scope.favorites.length = MAX_FAVORITES;
    }
    persist();
    return true;
  }

  function removeFavorite(key: string, deviceId?: string) {
    const scope = scopeOf(deviceId);
    const idx = scope.favorites.findIndex((f) => f.key === key);
    if (idx >= 0) {
      scope.favorites.splice(idx, 1);
      persist();
    }
  }

  function recordRecent(volume: string, relPath: string, deviceId?: string) {
    const norm = relPath.replace(/\\/g, "/").replace(/^\/+|\/+$/g, "");
    // 收件箱根始终固定在下拉第一项，不重复占最近访问名额
    if (!volume && !norm) return;
    const scope = scopeOf(deviceId);
    const key = makeKey(volume, norm);
    const next = scope.recent.filter((r) => r.key !== key);
    next.unshift({
      key,
      label: makeLabel(volume, norm),
      volume,
      relPath: norm,
    });
    if (next.length > MAX_RECENT) next.length = MAX_RECENT;
    scope.recent = next;
    persist();
  }

  function clearRecent(deviceId?: string) {
    const scope = scopeOf(deviceId);
    scope.recent = [];
    persist();
  }

  return {
    getFavorites,
    getRecent,
    isFavorite,
    toggleFavorite,
    removeFavorite,
    recordRecent,
    clearRecent,
  };
}

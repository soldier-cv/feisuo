export type SortField = "name" | "modified" | "size";
export type SortDir = "asc" | "desc";

export interface ShuttleFileLike {
  name: string;
  is_dir: boolean;
  size: number;
  size_formatted: string;
  modified: string;
}

export interface DirStatCacheEntry {
  fileCount: number;
  totalBytes: number;
}

/**
 * 过滤并排序穿梭列表中的已加载条目（目录始终优先排在文件之前）。
 */
export function filterAndSortEntries<T extends ShuttleFileLike>(
  items: T[],
  query: string,
  sortField: SortField,
  sortDir: SortDir
): T[] {
  const q = query.trim().toLowerCase();
  const filtered = q
    ? items.filter((item) => item.name.toLowerCase().includes(q))
    : items.slice();

  const factor = sortDir === "asc" ? 1 : -1;
  filtered.sort((a, b) => {
    if (a.is_dir !== b.is_dir) {
      return a.is_dir ? -1 : 1;
    }
    let cmp = 0;
    if (sortField === "name") {
      cmp = a.name.localeCompare(b.name, "zh-CN", { numeric: true, sensitivity: "base" });
    } else if (sortField === "size") {
      cmp = (a.size || 0) - (b.size || 0);
    } else if (sortField === "modified") {
      cmp = (a.modified || "").localeCompare(b.modified || "");
    }
    if (cmp !== 0) return cmp * factor;
    return a.name.localeCompare(b.name, "zh-CN", { numeric: true, sensitivity: "base" });
  });
  return filtered;
}

export interface SelectionSummary {
  totalCount: number;
  fileCount: number;
  dirCount: number;
  knownBytes: number;
  unknownDirCount: number;
  knownDirFiles: number;
}

/**
 * 统计当前已选项的数量与容量。
 *
 * 目录项本身的 size（如 NTFS 4KB）绝不计入内容总量；仅当缓存中存在
 * 真实递归预览结果时累加其字节数，其余标记为 unknownDirCount（待统计）。
 */
export function summarizeSelection<T extends ShuttleFileLike>(
  selectedKeys: Set<string>,
  loadedItems: T[],
  keyOf: (item: T) => string,
  dirStatsCache?: Map<string, DirStatCacheEntry>,
  dirStatsPrefix?: string
): SelectionSummary {
  const byKey = new Map<string, T>();
  for (const item of loadedItems) {
    byKey.set(keyOf(item), item);
  }
  let fileCount = 0;
  let dirCount = 0;
  let knownBytes = 0;
  let unknownDirCount = 0;
  let knownDirFiles = 0;

  for (const key of selectedKeys) {
    const item = byKey.get(key);
    if (!item) {
      unknownDirCount += 1;
      continue;
    }
    if (item.is_dir) {
      dirCount += 1;
      const cacheKey = dirStatsPrefix ? `${dirStatsPrefix}::${key}` : key;
      const cached = dirStatsCache?.get(cacheKey);
      if (cached) {
        knownBytes += cached.totalBytes;
        knownDirFiles += cached.fileCount;
      } else {
        unknownDirCount += 1;
      }
    } else {
      fileCount += 1;
      knownBytes += Math.max(0, item.size || 0);
    }
  }

  return {
    totalCount: selectedKeys.size,
    fileCount,
    dirCount,
    knownBytes,
    unknownDirCount,
    knownDirFiles,
  };
}

/**
 * 计算可靠的剩余时间（ETA）。
 *
 * 只有在总大小明确、已传字节大于 0、且瞬时平滑速度合理（>= 1 KB/s）时才返回，
 * 避免刚起步或样本不足时吐出跳变/荒谬的剩余时间。
 */
export function formatRemainingEta(
  bytesTransferred: number,
  totalBytes: number,
  speedBytesPerSec: number
): string {
  if (!totalBytes || totalBytes <= bytesTransferred) return "";
  if (bytesTransferred <= 0 || speedBytesPerSec < 1024) return "";
  const remainBytes = totalBytes - bytesTransferred;
  const secs = Math.ceil(remainBytes / speedBytesPerSec);
  if (!Number.isFinite(secs) || secs <= 0 || secs > 86400 * 7) return "";
  if (secs < 60) return `剩 ${secs} 秒`;
  const mins = Math.floor(secs / 60);
  const remSecs = secs % 60;
  if (mins < 60) return remSecs > 0 ? `剩 ${mins} 分 ${remSecs} 秒` : `剩 ${mins} 分钟`;
  const hours = Math.floor(mins / 60);
  const remMins = mins % 60;
  return remMins > 0 ? `剩 ${hours} 小时 ${remMins} 分` : `剩 ${hours} 小时`;
}

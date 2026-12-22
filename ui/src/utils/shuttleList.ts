export type SortField = "name" | "modified" | "size";
export type SortDir = "asc" | "desc";
export type FileKindFilter = "all" | "dir" | "image" | "doc" | "media" | "archive";

export const FILE_KIND_OPTIONS: Array<{ value: FileKindFilter; label: string }> = [
  { value: "all", label: "全部" },
  { value: "dir", label: "文件夹" },
  { value: "image", label: "图片" },
  { value: "doc", label: "文档" },
  { value: "media", label: "音视频" },
  { value: "archive", label: "压缩" },
];

const zhCollator = new Intl.Collator("zh-CN", { numeric: true, sensitivity: "base" });

const IMAGE_EXT_RE = /\.(jpg|jpeg|png|webp|gif|bmp|svg|ico|heic|heif|avif|tif|tiff)$/i;
const DOC_EXT_RE = /\.(pdf|doc|docx|xls|xlsx|csv|ppt|pptx|txt|md|rtf|odt|ods|odp|json|xml|yaml|yml|log|ini|toml|html|htm)$/i;
const MEDIA_EXT_RE = /\.(mp4|mov|mkv|avi|webm|wmv|flv|m4v|mp3|wav|flac|m4a|aac|ogg|wma|opus)$/i;
const ARCHIVE_EXT_RE = /\.(zip|tar|gz|bz2|xz|zst|7z|rar|iso|dmg|tgz)$/i;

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

export interface HighlightSegment {
  text: string;
  match: boolean;
}

/**
 * 判断条目是否命中分类筛选。
 */
export function matchesFileKind(item: ShuttleFileLike, kind: FileKindFilter): boolean {
  if (kind === "all") return true;
  if (kind === "dir") return item.is_dir;
  if (item.is_dir) return false;
  const name = item.name || "";
  if (kind === "image") return IMAGE_EXT_RE.test(name);
  if (kind === "doc") return DOC_EXT_RE.test(name);
  if (kind === "media") return MEDIA_EXT_RE.test(name);
  if (kind === "archive") return ARCHIVE_EXT_RE.test(name);
  return true;
}

/**
 * 过滤并排序穿梭列表中的已加载条目（目录始终优先排在文件之前）。
 */
export function filterAndSortEntries<T extends ShuttleFileLike>(
  items: T[],
  query: string,
  sortField: SortField,
  sortDir: SortDir,
  kindFilter: FileKindFilter = "all"
): T[] {
  const q = query.trim().toLowerCase();
  const filtered = items.filter((item) => {
    if (!matchesFileKind(item, kindFilter)) return false;
    if (q && !item.name.toLowerCase().includes(q)) return false;
    return true;
  });

  const factor = sortDir === "asc" ? 1 : -1;
  filtered.sort((a, b) => {
    if (a.is_dir !== b.is_dir) {
      return a.is_dir ? -1 : 1;
    }
    let cmp = 0;
    if (sortField === "name") {
      cmp = zhCollator.compare(a.name, b.name);
    } else if (sortField === "size") {
      cmp = (a.size || 0) - (b.size || 0);
    } else if (sortField === "modified") {
      cmp = (a.modified || "").localeCompare(b.modified || "");
    }
    if (cmp !== 0) return cmp * factor;
    return zhCollator.compare(a.name, b.name);
  });
  return filtered;
}

/**
 * 将文本按查询词（忽略大小写）切分为高亮片段，供列表内搜索命中高亮使用。
 */
export function splitHighlightSegments(text: string, query: string): HighlightSegment[] {
  const q = query.trim().toLowerCase();
  if (!text || !q) return text ? [{ text, match: false }] : [];
  const lower = text.toLowerCase();
  const segments: HighlightSegment[] = [];
  let cursor = 0;
  while (cursor < text.length) {
    const idx = lower.indexOf(q, cursor);
    if (idx === -1) {
      segments.push({ text: text.slice(cursor), match: false });
      break;
    }
    if (idx > cursor) {
      segments.push({ text: text.slice(cursor, idx), match: false });
    }
    segments.push({ text: text.slice(idx, idx + q.length), match: true });
    cursor = idx + q.length;
  }
  return segments;
}

/**
 * 将文件名拆为 head/tail 并同时保留跨边界的搜索高亮。
 */
export function splitHighlightedName(
  head: string,
  tail: string,
  query: string
): { head: HighlightSegment[]; tail: HighlightSegment[] } {
  const q = query.trim().toLowerCase();
  if (!q) {
    return {
      head: head ? [{ text: head, match: false }] : [],
      tail: tail ? [{ text: tail, match: false }] : [],
    };
  }
  const full = head + tail;
  const fullLower = full.toLowerCase();
  const matched = new Array<boolean>(full.length).fill(false);
  let cursor = 0;
  while (cursor < fullLower.length) {
    const idx = fullLower.indexOf(q, cursor);
    if (idx === -1) break;
    for (let i = idx; i < idx + q.length; i++) {
      matched[i] = true;
    }
    cursor = idx + q.length;
  }
  const build = (start: number, end: number): HighlightSegment[] => {
    const out: HighlightSegment[] = [];
    for (let i = start; i < end; i++) {
      const ch = full[i];
      const isMatch = matched[i];
      if (out.length > 0 && out[out.length - 1].match === isMatch) {
        out[out.length - 1].text += ch;
      } else {
        out.push({ text: ch, match: isMatch });
      }
    }
    return out;
  };
  return {
    head: build(0, head.length),
    tail: build(head.length, full.length),
  };
}

/**
 * 格式化列表列内的紧凑修改时间：当年省略年份，跨年保留年份，尽量短且易扫读。
 */
export function formatCompactModified(modified?: string): string {
  const raw = (modified || "").trim();
  if (!raw) return "";
  const fullMatch = raw.match(/^(\d{4})-(\d{2})-(\d{2})(?:[ T](\d{2}:\d{2}))?/);
  if (fullMatch) {
    const [, year, month, day, time] = fullMatch;
    const currentYear = String(new Date().getFullYear());
    if (year === currentYear && time) {
      return `${month}-${day} ${time}`;
    }
    return `${year}-${month}-${day}`;
  }
  const shortMatch = raw.match(/^(\d{2}-\d{2}\s+\d{2}:\d{2})/);
  if (shortMatch) return shortMatch[1];
  return raw;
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

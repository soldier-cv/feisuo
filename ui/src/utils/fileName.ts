export interface MiddleEllipsisParts {
  head: string;
  tail: string;
}

const COMPOUND_EXTENSIONS = [
  ".tar.gz",
  ".tar.bz2",
  ".tar.xz",
  ".tar.zst",
  ".d.ts",
  ".spec.ts",
  ".test.ts",
  ".min.js",
  ".min.css",
  ".map.json",
];

function extractExtension(name: string): string {
  const lower = name.toLowerCase();
  for (const ext of COMPOUND_EXTENSIONS) {
    if (lower.endsWith(ext) && name.length > ext.length + 1) {
      return name.slice(name.length - ext.length);
    }
  }
  const lastDot = name.lastIndexOf(".");
  if (lastDot <= 0 || lastDot === name.length - 1) return "";
  const ext = name.slice(lastDot);
  if (/^\.[a-zA-Z0-9]{1,8}$/.test(ext)) {
    return ext;
  }
  return "";
}

/**
 * 将文件名拆分为可省略的前段和固定保留的尾段。
 *
 * 配合 flex 布局（head 弹性省略 + tail 固定不收缩），在任意像素宽度下都能
 * 尽量保留扩展名、版本号与末尾差异，避免同前缀文件截成一模一样的前几个字。
 */
export function splitMiddleEllipsis(name: string, isDir = false): MiddleEllipsisParts {
  if (!name) return { head: "", tail: "" };
  const chars = Array.from(name);
  if (chars.length <= 10) {
    return { head: name, tail: "" };
  }

  if (isDir) {
    const keepTail = Math.min(6, Math.max(4, Math.floor(chars.length / 3)));
    if (chars.length - keepTail < 4) return { head: name, tail: "" };
    return {
      head: chars.slice(0, chars.length - keepTail).join(""),
      tail: chars.slice(chars.length - keepTail).join(""),
    };
  }

  const ext = extractExtension(name);
  const stem = ext ? name.slice(0, name.length - ext.length) : name;
  const stemChars = Array.from(stem);

  if (stemChars.length <= 6) {
    return ext
      ? { head: stem, tail: ext }
      : { head: name, tail: "" };
  }

  // 在扩展名之外再保留主干末尾的差异片段（如 _v2.1、-final、(2)、日期等），
  // 但限制尾段主干不超过 6 字符且前段至少保留 4 字符，避免窄列时前段完全消失。
  let suffixKeep = 4;
  const versionMatch = stem.match(/([_\-\s.(](?:v?\d+(?:\.\d+)*|final|draft|copy|rev\d*|第.+[批版]|[a-zA-Z]?\d{1,4})\)?)$/i);
  if (versionMatch) {
    const matchLen = Array.from(versionMatch[1]).length;
    if (matchLen >= 2 && matchLen <= 8 && stemChars.length - matchLen >= 4) {
      suffixKeep = matchLen;
    }
  } else {
    suffixKeep = Math.min(5, Math.max(3, Math.floor(stemChars.length / 4)));
  }

  if (stemChars.length - suffixKeep < 4) {
    return ext ? { head: stem, tail: ext } : { head: name, tail: "" };
  }

  const head = stemChars.slice(0, stemChars.length - suffixKeep).join("");
  const tail = stemChars.slice(stemChars.length - suffixKeep).join("") + ext;
  return { head, tail };
}

export function formatFileTooltip(item: {
  name: string;
  is_dir: boolean;
  size_formatted?: string;
  modified?: string;
}): string {
  const parts = [item.name];
  if (!item.is_dir && item.size_formatted) {
    parts.push(item.size_formatted);
  }
  if (item.modified) {
    parts.push(item.modified);
  }
  return parts.join(" · ");
}

/**
 * 基于已内置的 @phosphor-icons/web (fill) 映射细粒度文件类型图标。
 *
 * 所有图标类均已离线打包至 public/phosphor/fill.css，无需外部 CDN 或额外依赖；
 * 颜色类名配合组件内主题语义色令牌使用，深浅双主题均保持高辨识度。
 */
export function getFileIconClass(name: string): string {
  const lower = (name || "").toLowerCase();
  if (lower.endsWith(".pdf")) return "ph-fill ph-file-pdf file-glyph pdf";
  if (/\.(docx?|rtf|odt)$/.test(lower)) return "ph-fill ph-file-doc file-glyph word";
  if (/\.(xlsx?|ods)$/.test(lower)) return "ph-fill ph-file-xls file-glyph sheet";
  if (/\.(csv|tsv)$/.test(lower)) return "ph-fill ph-file-csv file-glyph sheet";
  if (/\.(pptx?|odp)$/.test(lower)) return "ph-fill ph-file-ppt file-glyph ppt";
  if (/\.(md|markdown|mdx)$/.test(lower)) return "ph-fill ph-file-md file-glyph word";
  if (/\.(txt|log)$/.test(lower)) return "ph-fill ph-file-txt file-glyph";
  if (/\.(ini|toml|ya?ml|cfg|conf|env)$/.test(lower)) return "ph-fill ph-file-ini file-glyph";

  if (lower.endsWith(".png")) return "ph-fill ph-file-png file-glyph img";
  if (/\.(jpe?g)$/.test(lower)) return "ph-fill ph-file-jpg file-glyph img";
  if (lower.endsWith(".svg")) return "ph-fill ph-file-svg file-glyph video";
  if (/\.(webp|gif|bmp|ico|heic|heif|avif|tiff?)$/.test(lower)) return "ph-fill ph-file-image file-glyph img";
  if (lower.endsWith(".fig")) return "ph-fill ph-figma-logo file-glyph design";

  if (/\.(mp4|mov|mkv|avi|webm|wmv|flv|m4v)$/.test(lower)) return "ph-fill ph-file-video file-glyph video";
  if (/\.(mp3|wav|flac|m4a|aac|ogg|wma|opus)$/.test(lower)) return "ph-fill ph-file-audio file-glyph audio";

  if (lower.endsWith(".zip")) return "ph-fill ph-file-zip file-glyph zip";
  if (/\.(tar|7z|rar|gz|bz2|xz|zst|tgz)$/.test(lower)) return "ph-fill ph-file-archive file-glyph zip";

  if (/\.(exe|msi)$/.test(lower)) return "ph-fill ph-app-window file-glyph app";
  if (/\.(apk|aab)$/.test(lower)) return "ph-fill ph-android-logo file-glyph android";
  if (/\.(dmg|pkg|deb|rpm|iso)$/.test(lower)) return "ph-fill ph-package file-glyph zip";
  if (/\.(sh|bat|cmd|ps1)$/.test(lower)) return "ph-fill ph-terminal-window file-glyph code";
  if (/\.(db|sqlite3?)$/.test(lower)) return "ph-fill ph-database file-glyph data";
  if (lower.endsWith(".sql")) return "ph-fill ph-file-sql file-glyph data";
  if (/\.(pem|key|crt|cer|pfx|p12)$/.test(lower)) return "ph-fill ph-file-lock file-glyph sec";

  if (/\.(js|mjs|cjs)$/.test(lower)) return "ph-fill ph-file-js file-glyph video";
  if (lower.endsWith(".jsx")) return "ph-fill ph-file-jsx file-glyph word";
  if (/\.(ts|mts|cts)$/.test(lower)) return "ph-fill ph-file-ts file-glyph word";
  if (lower.endsWith(".tsx")) return "ph-fill ph-file-tsx file-glyph word";
  if (lower.endsWith(".vue")) return "ph-fill ph-file-vue file-glyph sheet";
  if (lower.endsWith(".py")) return "ph-fill ph-file-py file-glyph word";
  if (lower.endsWith(".rs")) return "ph-fill ph-file-rs file-glyph video";
  if (/\.(html?)$/.test(lower)) return "ph-fill ph-file-html file-glyph video";
  if (/\.(css|scss|sass|less)$/.test(lower)) return "ph-fill ph-file-css file-glyph word";
  if (/\.(c|h)$/.test(lower)) return "ph-fill ph-file-c file-glyph word";
  if (/\.(cpp|cc|cxx|hpp)$/.test(lower)) return "ph-fill ph-file-cpp file-glyph word";
  if (lower.endsWith(".cs")) return "ph-fill ph-file-c-sharp file-glyph zip";
  if (/\.(json|xml|java|go|kt|swift|rb|php|lua)$/.test(lower)) return "ph-fill ph-file-code file-glyph code";

  return "ph-fill ph-file-text file-glyph";
}

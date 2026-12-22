/**
 * 飞梭桌面端布局回归测试（FS-13）
 *
 * 零外部依赖：基于 Node 22+ 内置 fetch / WebSocket 直接驱动本地 Edge/Chrome Headless，
 * 验证深浅主题在 680 / 740 / 860 / 900 / 1060px 断点下的关键布局不变量：
 *   1. 文件与文件夹行严格等高（捕获 FS-01 隐式换行）
 *   2. 文件夹操作按钮不换行、不溢出、不遮盖文件名
 *   3. 两栏与壳层无横向溢出
 *   4. 文件名在窄窗下保持可辨认宽度并保留中间省略尾段
 *   5. 搜索空列表、选中汇总条、子目录长路径、深浅主题切换均正常无溢出
 *
 * 用法（先执行 pnpm --dir ui build）：
 *   node scripts/test-layout-regression.mjs
 */

import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import os from "node:os";
import { spawn } from "node:child_process";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, "..");
const DIST_DIR = path.join(ROOT, "ui", "dist");
const OUT_DIR = path.join(ROOT, "ui", "test-results", "layout");

if (!fs.existsSync(path.join(DIST_DIR, "index.html"))) {
  console.error("找不到 ui/dist/index.html，请先运行 `pnpm --dir ui build`");
  process.exit(2);
}

const BROWSER_CANDIDATES = [
  process.env.FEISUO_TEST_BROWSER,
  "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe",
  "C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe",
  "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
  "/usr/bin/microsoft-edge",
  "/usr/bin/google-chrome",
  "/usr/bin/chromium",
].filter(Boolean);

const browserPath = BROWSER_CANDIDATES.find((p) => fs.existsSync(p));
if (!browserPath) {
  console.error("未找到可用的 Edge/Chrome 浏览器，可通过 FEISUO_TEST_BROWSER 指定路径");
  process.exit(2);
}

fs.mkdirSync(OUT_DIR, { recursive: true });

const MIME = {
  ".html": "text/html; charset=utf-8",
  ".js": "application/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".svg": "image/svg+xml",
  ".woff2": "font/woff2",
  ".png": "image/png",
  ".ico": "image/x-icon",
};

const server = http.createServer((req, res) => {
  const urlPath = (req.url || "/").split("?")[0];
  let filePath = path.join(DIST_DIR, urlPath === "/" ? "index.html" : urlPath);
  if (!fs.existsSync(filePath) || fs.statSync(filePath).isDirectory()) {
    filePath = path.join(DIST_DIR, "index.html");
  }
  const ext = path.extname(filePath);
  res.writeHead(200, { "Content-Type": MIME[ext] || "application/octet-stream" });
  fs.createReadStream(filePath).pipe(res);
});

await new Promise((r) => server.listen(0, "127.0.0.1", r));
const port = server.address().port;
const debugPort = 9300 + Math.floor(Math.random() * 400);
const userDataDir = fs.mkdtempSync(path.join(os.tmpdir(), "feisuo-layout-test-"));

const browser = spawn(
  browserPath,
  [
    "--headless=new",
    "--disable-gpu",
    "--no-first-run",
    "--no-default-browser-check",
    `--remote-debugging-port=${debugPort}`,
    `--user-data-dir=${userDataDir}`,
    "about:blank",
  ],
  { stdio: "ignore" }
);

async function waitForCdp() {
  for (let i = 0; i < 50; i++) {
    try {
      const r = await fetch(`http://127.0.0.1:${debugPort}/json/list`);
      const list = await r.json();
      const page = list.find((t) => t.type === "page");
      if (page?.webSocketDebuggerUrl) return page.webSocketDebuggerUrl;
    } catch {}
    await new Promise((r) => setTimeout(r, 200));
  }
  throw new Error("CDP 连接超时");
}

const VIEWPORTS = [
  { w: 680, h: 500 },
  { w: 740, h: 560 },
  { w: 860, h: 620 },
  { w: 900, h: 620 },
  { w: 1060, h: 720 },
];

const failures = [];
function assert(cond, msg) {
  if (!cond) {
    failures.push(msg);
    console.error("  [FAIL]", msg);
  }
}

let ws;
try {
  const wsUrl = await waitForCdp();
  ws = new WebSocket(wsUrl);
  await new Promise((res, rej) => {
    ws.addEventListener("open", res);
    ws.addEventListener("error", rej);
  });

  let reqSeq = 1;
  const pending = new Map();
  ws.addEventListener("message", (ev) => {
    const msg = JSON.parse(ev.data);
    if (msg.id && pending.has(msg.id)) {
      const { resolve, reject } = pending.get(msg.id);
      pending.delete(msg.id);
      if (msg.error) reject(new Error(msg.error.message));
      else resolve(msg.result);
    }
  });
  const send = (method, params = {}) =>
    new Promise((resolve, reject) => {
      const id = reqSeq++;
      pending.set(id, { resolve, reject });
      ws.send(JSON.stringify({ id, method, params }));
    });

  const evalJs = async (expression) => {
    const r = await send("Runtime.evaluate", {
      expression,
      returnByValue: true,
      awaitPromise: true,
    });
    if (r.exceptionDetails) {
      throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text);
    }
    return r.result.value;
  };

  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

  await send("Page.enable");
  await send("Runtime.enable");
  await send("Page.navigate", { url: `http://127.0.0.1:${port}/` });
  await sleep(900);

  // 进入穿梭页
  await evalJs(`(() => {
    const btns = [...document.querySelectorAll('.segmented-tabs button')];
    const shuttle = btns.find(b => b.textContent.includes('穿梭'));
    if (shuttle) shuttle.click();
  })()`);
  await sleep(450);

  console.log("========================================================================");
  console.log("飞梭布局回归测试（深浅主题 × 5 断点 + 交互场景）");
  console.log("========================================================================");

  for (const theme of ["dark", "light"]) {
    const curTheme = await evalJs(`document.querySelector('.desktop-shell')?.getAttribute('data-theme')`);
    if (curTheme !== theme) {
      await evalJs(`document.querySelector('.caption-controls .caption-btn')?.click()`);
      await sleep(200);
    }

    for (const vp of VIEWPORTS) {
      await send("Emulation.setDeviceMetricsOverride", {
        width: vp.w,
        height: vp.h,
        deviceScaleFactor: 1,
        mobile: false,
      });
      await evalJs(`window.dispatchEvent(new Event('resize'))`);
      await sleep(220);

      const m = await evalJs(`(() => {
        const shell = document.querySelector('.desktop-shell');
        const panes = [...document.querySelectorAll('.shuttle-side-pane')];
        const leftPane = panes[0];
        const rightPane = panes[1];
        const allRows = [...document.querySelectorAll('.shuttle-file-line:not(.is-skeleton)')];
        const dirRows = allRows.filter(r => r.classList.contains('is-dir-row'));
        const fileRows = allRows.filter(r => !r.classList.contains('is-dir-row'));
        const dirH = dirRows.map(r => Math.round(r.getBoundingClientRect().height));
        const fileH = fileRows.map(r => Math.round(r.getBoundingClientRect().height));
        const labelW = fileRows.map(r => Math.round(r.querySelector('.file-label-col')?.getBoundingClientRect().width || 0));
        const hasTailSpan = fileRows.some(r => !!r.querySelector('.file-label-tail'));
        let btnBad = false;
        for (const r of dirRows) {
          const rr = r.getBoundingClientRect();
          const labelR = r.querySelector('.file-label-col')?.getBoundingClientRect();
          for (const btn of r.querySelectorAll('button')) {
            const br = btn.getBoundingClientRect();
            if (br.top < rr.top - 1 || br.bottom > rr.bottom + 1 || br.right > rr.right + 1) {
              btnBad = true;
            }
            if (labelR && btn.classList.contains('dir-open-btn') && br.left < labelR.right - 1) {
              btnBad = true;
            }
          }
        }
        const paneOverflow = panes.some(p => p.scrollWidth > p.clientWidth + 1);
        const shellOverflow = shell ? shell.scrollWidth > shell.clientWidth + 1 : true;
        const sendBtn = document.querySelector('.shuttle-op-button.send-op')?.getBoundingClientRect();
        const fetchBtn = document.querySelector('.shuttle-op-button.fetch-op')?.getBoundingClientRect();
        const footers = [...document.querySelectorAll('.shuttle-pane-footer')].map(el => el.textContent.trim());
        return {
          theme: shell?.getAttribute('data-theme'),
          paneCount: panes.length,
          dirH,
          fileH,
          minLabelW: labelW.length ? Math.min(...labelW) : 0,
          hasTailSpan,
          btnBad,
          paneOverflow,
          shellOverflow,
          sendOk: !!(sendBtn && sendBtn.width > 30 && sendBtn.height > 30),
          fetchOk: !!(fetchBtn && fetchBtn.width > 30 && fetchBtn.height > 30),
          footers,
        };
      })()`);

      const tag = `[${theme} ${vp.w}x${vp.h}]`;
      assert(m.paneCount === 2, `${tag} 应渲染左右双栏，实际 ${m.paneCount}`);
      assert(m.dirH.length >= 2 && m.fileH.length >= 2, `${tag} 演示数据应包含多个文件夹和文件`);
      const allH = [...m.dirH, ...m.fileH];
      const minH = Math.min(...allH);
      const maxH = Math.max(...allH);
      assert(maxH - minH <= 1 && minH >= 34 && maxH <= 38, `${tag} 文件/文件夹行高必须一致(34~38px)，实际 dir=${JSON.stringify(m.dirH)} file=${JSON.stringify(m.fileH)}`);
      assert(!m.btnBad, `${tag} 文件夹按钮发生换行、越界或遮盖文件名`);
      assert(!m.paneOverflow && !m.shellOverflow, `${tag} 存在横向溢出 pane=${m.paneOverflow} shell=${m.shellOverflow}`);
      assert(m.minLabelW >= 110, `${tag} 文件名最小可用宽度不足 (>=110px)，实际 ${m.minLabelW}px`);
      assert(m.hasTailSpan, `${tag} 未渲染中间省略尾段 .file-label-tail`);
      assert(m.sendOk && m.fetchOk, `${tag} 发送/取回操作按钮不可见或尺寸异常`);
      assert(m.footers.length === 2 && m.footers.every((t) => t.includes("保存到")), `${tag} 底部保存位置提示缺失`);

      // 留存代表性断点截图
      if (vp.w === 680 || vp.w === 900 || vp.w === 1060) {
        const shot = await send("Page.captureScreenshot", { format: "png" });
        fs.writeFileSync(
          path.join(OUT_DIR, `shuttle-${theme}-${vp.w}x${vp.h}.png`),
          Buffer.from(shot.data, "base64")
        );
      }

      console.log(`  [OK] ${tag} 行高=${minH}px 文件名最窄=${m.minLabelW}px 溢出=无`);
    }
  }

  // 交互回归场景：选中汇总 + 搜索空态 + 清空恢复 + 进入子目录
  await send("Emulation.setDeviceMetricsOverride", { width: 900, height: 620, deviceScaleFactor: 1, mobile: false });
  await evalJs(`window.dispatchEvent(new Event('resize'))`);
  await sleep(200);

  const interact = await evalJs(`(async () => {
    const wait = (ms) => new Promise(r => setTimeout(r, ms));
    const leftPane = document.querySelectorAll('.shuttle-side-pane')[0];
    // 1) 验证 Windows 式交互：普通单击仅选中单行；Ctrl+单击 切换多选并汇总（目录不计入自身大小）
    const rows = leftPane.querySelectorAll('.shuttle-file-line:not(.is-skeleton)');
    rows[0]?.click();
    await wait(80);
    rows[3]?.click();
    await wait(80);
    const singleSelectedCount = leftPane.querySelectorAll('.shuttle-file-line.is-selected').length;
    rows[0]?.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true, ctrlKey: true }));
    await wait(120);
    const summaryText = leftPane.querySelector('.selection-summary-text')?.textContent?.trim() || '';
    const selectedCount = leftPane.querySelectorAll('.shuttle-file-line.is-selected').length;

    // 2) 搜索无匹配项 -> 空列表提示；清空搜索 -> 恢复原数量
    const input = leftPane.querySelector('.pane-search-input');
    input.value = '__NO_SUCH_FILE_ZZZ__';
    input.dispatchEvent(new Event('input', { bubbles: true }));
    await wait(120);
    const emptyTip = leftPane.querySelector('.shuttle-empty-tip')?.textContent?.trim() || '';
    const clearBtn = leftPane.querySelector('.pane-search-clear');
    clearBtn?.click();
    await wait(120);
    const restoredCount = leftPane.querySelectorAll('.shuttle-file-line:not(.is-skeleton)').length;

    // 3) 收藏当前本机目录并核对下拉可见（FS-15）
    leftPane.querySelector('.crumb-action-btn')?.click();
    await wait(100);
    const starred = leftPane.querySelector('.crumb-action-btn')?.classList.contains('is-starred') || false;

    // 4) 点击文本/无扩展名文件行尾预览按钮打开按需预览弹窗（FS-16）
    leftPane.querySelector('.file-preview-btn')?.click();
    await wait(160);
    const previewOpen = !!document.querySelector('.file-preview-dialog');
    const previewText = document.querySelector('.preview-text')?.textContent?.trim() || '';
    document.querySelector('.file-preview-dialog .modal-close-icon')?.click();
    await wait(100);

    // 5) 点文件夹行尾打开按钮进入子目录，检查面包屑与无溢出
    leftPane.querySelector('.dir-open-btn')?.click();
    await wait(250);
    const crumbs = [...leftPane.querySelectorAll('.crumb-item')].map(el => el.textContent.trim());
    const subOverflow = leftPane.scrollWidth > leftPane.clientWidth + 1;

    return { singleSelectedCount, summaryText, selectedCount, emptyTip, restoredCount, starred, previewOpen, previewText, crumbs, subOverflow };
  })()`);

  assert(interact.singleSelectedCount === 1, `[交互] 普通单击应为单选，实际选中 ${interact.singleSelectedCount} 项`);
  assert(interact.selectedCount === 2, `[交互] Ctrl+单击多选应选中 2 项，实际 ${interact.selectedCount}`);
  assert(interact.summaryText.includes("已选 2 项") && interact.summaryText.includes("待统计"), `[交互] 选中目录+文件汇总应含待统计，实际: ${interact.summaryText}`);
  assert(interact.emptyTip.includes("没有匹配"), `[交互] 搜索无结果应显示空态提示，实际: ${interact.emptyTip}`);
  assert(interact.restoredCount >= 7, `[交互] 清空搜索后应恢复列表，实际 ${interact.restoredCount}`);
  assert(interact.starred, `[交互] 收藏当前目录星标状态未生效`);
  assert(interact.previewOpen && interact.previewText.includes("演示模式文本预览"), `[交互] 本机文件按需预览弹窗未正常渲染: ${JSON.stringify(interact)}`);
  assert(interact.crumbs.length >= 2 && !interact.subOverflow, `[交互] 进入子目录后面包屑异常或溢出: ${JSON.stringify(interact)}`);
  console.log(`  [OK] [交互场景] 选中汇总="${interact.summaryText}" 空态恢复=${interact.restoredCount} 收藏=ok 预览=ok 子目录面包屑=${JSON.stringify(interact.crumbs)}`);

  if (failures.length > 0) {
    console.error(`\n布局回归测试失败：${failures.length} 项`);
    process.exitCode = 1;
  } else {
    console.log(`\n全部布局回归断言通过！截图已保存至 ${path.relative(ROOT, OUT_DIR)}`);
  }
} finally {
  try { ws?.close(); } catch {}
  try { browser.kill(); } catch {}
  server.close();
  try { fs.rmSync(userDataDir, { recursive: true, force: true }); } catch {}
}

import { FONT_TOKENS, SPACE_TOKENS } from "./scaleTokens";

export type Appearance = {
  /** 界面大小：整体缩放（文字、间距、控件一起放大） */
  uiScale: number;
  /** 字体大小：只缩放字号 */
  fontScale: number;
  /** 间距：只缩放内边距 / 外边距 / 元素间距 */
  spaceScale: number;
};

export const DEFAULT_APPEARANCE: Appearance = { uiScale: 1, fontScale: 1, spaceScale: 1 };

/** 推荐给 UOS 20（低 DPI / 小字体）的组合：字大一点、间距紧一点 */
export const RECOMMENDED_APPEARANCE: Appearance = { uiScale: 1, fontScale: 1.15, spaceScale: 0.85 };

export const FONT_SCALE_OPTIONS = [
  { label: "标准", value: 1 },
  { label: "较大", value: 1.15 },
  { label: "大", value: 1.3 },
  { label: "特大", value: 1.5 },
];

export const SPACE_SCALE_OPTIONS = [
  { label: "紧凑", value: 0.8 },
  { label: "标准", value: 1 },
  { label: "宽松", value: 1.2 },
];

export const UI_SCALE_OPTIONS = [
  { label: "90%", value: 0.9 },
  { label: "100%", value: 1 },
  { label: "110%", value: 1.1 },
  { label: "125%", value: 1.25 },
  { label: "140%", value: 1.4 },
];

const STORAGE_KEY = "apm-appearance";

function clamp(value: unknown, min: number, max: number, fallback: number): number {
  const n = typeof value === "number" ? value : Number(value);
  if (!Number.isFinite(n)) return fallback;
  return Math.min(max, Math.max(min, n));
}

export function loadAppearance(): Appearance {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return DEFAULT_APPEARANCE;
    const parsed = JSON.parse(raw) as Partial<Appearance>;
    return {
      uiScale: clamp(parsed.uiScale, 0.75, 1.5, 1),
      fontScale: clamp(parsed.fontScale, 0.85, 1.5, 1),
      spaceScale: clamp(parsed.spaceScale, 0.7, 1.3, 1),
    };
  } catch {
    return DEFAULT_APPEARANCE;
  }
}

export function saveAppearance(appearance: Appearance) {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(appearance));
  } catch {
    // 无磁盘/隐私模式时忽略，仅影响下次启动是否记住设置
  }
}

const FONT_VARS = FONT_TOKENS.map((n) => `--fs-${n}`);
const SPACE_VARS = SPACE_TOKENS.map((n) => `--sp-${n}`);

type ZoomMode = "standard" | "webkit" | "none";
let zoomModeCache: ZoomMode | null = null;

/** WebKitGTK 2.x 有的版本只认 -webkit-zoom，这里先探测再决定用哪种写法。 */
function detectZoomMode(): ZoomMode {
  if (zoomModeCache) return zoomModeCache;
  const probe = document.createElement("div");
  probe.style.zoom = "2";
  if (probe.style.zoom === "2") {
    zoomModeCache = "standard";
    return zoomModeCache;
  }
  probe.style.setProperty("-webkit-zoom", "2");
  if (probe.style.getPropertyValue("-webkit-zoom") === "2") {
    zoomModeCache = "webkit";
    return zoomModeCache;
  }
  zoomModeCache = "none";
  return zoomModeCache;
}

/**
 * 把外观设置应用到页面：
 * - 字号：覆盖 styles.css 中所有 var(--fs-N)
 * - 间距：覆盖 styles.css 中所有 var(--sp-N)
 * - 界面大小：整体 zoom（WebKitGTK / WebView2 均支持）
 */
export function applyAppearance(appearance: Appearance) {
  const root = document.documentElement;

  const { body } = document;
  const zoomMode = detectZoomMode();
  const uiFactor = zoomMode === "none" ? appearance.uiScale : 1;

  FONT_TOKENS.forEach((n, i) => {
    root.style.setProperty(FONT_VARS[i], `${(n * appearance.fontScale * uiFactor).toFixed(2)}px`);
  });
  SPACE_TOKENS.forEach((n, i) => {
    root.style.setProperty(SPACE_VARS[i], `${(n * appearance.spaceScale * uiFactor).toFixed(2)}px`);
  });

  if (body) {
    if (zoomMode === "standard") body.style.zoom = String(appearance.uiScale);
    else if (zoomMode === "webkit") body.style.setProperty("-webkit-zoom", String(appearance.uiScale));
    else body.style.zoom = "";
  }
  root.style.zoom = ""; // 只对 body 缩放，避免 html 层 zoom 与 vh 叠加
  // zoom 会把 100vh 的物理高度放大 uiScale 倍，这里反向补偿，避免窗口总是出现滚动条
  root.style.setProperty("--app-viewport-h", `${(100 / (zoomMode === "none" ? 1 : appearance.uiScale)).toFixed(4)}vh`);
  root.dataset.uiScale = String(appearance.uiScale);
  root.dataset.fontScale = String(appearance.fontScale);
  root.dataset.spaceScale = String(appearance.spaceScale);
}

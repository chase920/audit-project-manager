import { TEXT_SCALES, ZOOM_LEVELS, useApp, type TextScaleKey } from "../app/AppContext";

const SIZE_LABELS: Record<TextScaleKey, string> = { md: "标准", lg: "大", xl: "特大" };

export default function ReadabilityDock() {
  const app = useApp();
  const index = ZOOM_LEVELS.indexOf(app.pageZoom as typeof ZOOM_LEVELS[number]);
  const step = (dir: 1 | -1) => {
    const next = Math.min(ZOOM_LEVELS.length - 1, Math.max(0, (index < 0 ? 3 : index) + dir));
    app.setPageZoom(ZOOM_LEVELS[next]);
  };

  return <div className="read-dock" role="toolbar" aria-label="页面缩放与字号">
    <button type="button" aria-label="缩小页面" title="缩小（Ctrl + -）" disabled={index <= 0} onClick={() => step(-1)}>−</button>
    <button type="button" className="zoom-value" aria-label="复位缩放至 100%" title="复位 100%（Ctrl + 0）" onClick={() => app.setPageZoom(1)}>
      {Math.round(app.pageZoom * 100)}%
    </button>
    <button type="button" aria-label="放大页面" title="放大（Ctrl + =）" disabled={index >= ZOOM_LEVELS.length - 1} onClick={() => step(1)}>+</button>
    <span className="dock-sep" aria-hidden="true" />
    {(Object.keys(TEXT_SCALES) as TextScaleKey[]).map(key =>
      <button type="button" key={key} className={"size-btn " + (app.textScaleKey === key ? "active" : "")}
        aria-pressed={app.textScaleKey === key} title={"字号：" + SIZE_LABELS[key]}
        onClick={() => app.setTextScaleKey(key)}>{SIZE_LABELS[key]}</button>)}
  </div>;
}

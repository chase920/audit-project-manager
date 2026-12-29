import { useEffect, useState } from "react";
import { HelpCircle, X } from "lucide-react";
import { useApp } from "../app/AppContext";

const TOUR_STEPS = [
  { selector: ".project-picker", title: "1 / 4 · 选择或新建项目", body: "每个审计项目拥有独立的本地资料库与证据链，所有数据仅保存在本机。" },
  { selector: ".search-trigger", title: "2 / 4 · 快速检索与跳转", body: "按 Ctrl + K 打开命令面板，可直接切换模块、项目或界面外观。" },
  { selector: ".nav-item", title: "3 / 4 · 按证据链顺序工作", body: "从调阅资料、SQL 工作台、检查日志到异常与项目成果，各模块双向链接。" },
  { selector: ".read-dock", title: "4 / 4 · 可读缩放与字号", body: "支持 75%–150% 页面缩放与标准 / 大 / 特大三档字号，也可按 Ctrl 加滚轮调节。" },
];

export function HelpButton() {
  const app = useApp();
  return <button type="button" className="help-btn" aria-label="帮助" onClick={() => app.setHelpOpen(true)}>
    <HelpCircle size={16} aria-hidden="true" strokeWidth={1.75} />帮助
  </button>;
}

export default function OnboardingLayer() {
  const app = useApp();
  const [bannerClosed, setBannerClosed] = useState(false);
  const [spot, setSpot] = useState<{ top: number; left: number; width: number; height: number } | null>(null);

  const step = app.tourStep === null ? null : TOUR_STEPS[app.tourStep] || null;

  useEffect(() => {
    if (!step) { setSpot(null); return; }
    const measure = () => {
      const el = document.querySelector(step.selector);
      if (!el) { setSpot(null); return; }
      const rect = el.getBoundingClientRect();
      setSpot({ top: rect.top, left: rect.left, width: rect.width, height: rect.height });
    };
    measure();
    window.addEventListener("resize", measure);
    window.addEventListener("scroll", measure, true);
    return () => {
      window.removeEventListener("resize", measure);
      window.removeEventListener("scroll", measure, true);
    };
  }, [step]);

  useEffect(() => {
    if (!step && !app.helpOpen) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      if (app.helpOpen) app.setHelpOpen(false);
      else if (step) { app.setTourStep(null); app.setTourDismissed(true); }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [step, app.helpOpen, app]);

  const finishTour = () => { app.setTourStep(null); app.setTourDismissed(true); };
  const cardTop = spot ? Math.min(window.innerHeight - 220, Math.max(12, spot.top + spot.height + 12)) : 96;
  const cardLeft = spot ? Math.min(window.innerWidth - 376, Math.max(12, spot.left)) : 24;

  const showLightBanner = app.visitCount >= 2 && app.visitCount <= 3 && !bannerClosed && app.tourStep === null && !app.helpOpen;

  return <>
    {showLightBanner && <div className="tour-banner" role="status">
      <span>需要重新查看操作指引吗？点击右上角「帮助」可随时查看 3 步指引并重看新手引导。</span>
      <button type="button" className="btn btn-ghost" onClick={() => setBannerClosed(true)}>知道了</button>
    </div>}

    {step && spot && <div className="tour-spotlight" style={{ top: spot.top, left: spot.left, width: spot.width, height: spot.height }} aria-hidden="true" />}
    {step && <div className="tour-card" role="dialog" aria-label="新手指引" style={{ top: cardTop, left: cardLeft }}>
      <h3>{step.title}</h3>
      <p>{step.body}</p>
      <div className="modal-actions">
        <span className="tour-progress">{app.tourStep !== null ? app.tourStep + 1 : 1} / {TOUR_STEPS.length}</span>
        <button type="button" className="btn btn-ghost" onClick={finishTour}>跳过</button>
        <button type="button" className="btn btn-secondary" disabled={app.tourStep === 0}
          onClick={() => app.setTourStep(prev => prev === null ? null : Math.max(0, prev - 1))}>上一步</button>
        <button type="button" className="btn btn-primary"
          onClick={() => {
            if (app.tourStep === null || app.tourStep >= TOUR_STEPS.length - 1) finishTour();
            else app.setTourStep(app.tourStep + 1);
          }}>{app.tourStep === TOUR_STEPS.length - 1 ? "完成" : "下一步"}</button>
      </div>
    </div>}

    {app.helpOpen && <div className="modal-backdrop" onMouseDown={e => { if (e.target === e.currentTarget) app.setHelpOpen(false); }}>
      <div className="modal" role="dialog" aria-modal="true" aria-label="帮助">
        <div className="modal-top">
          <div className="modal-icon"><HelpCircle size={16} strokeWidth={1.75} /></div>
          <button type="button" className="btn btn-ghost" aria-label="关闭帮助" onClick={() => app.setHelpOpen(false)}><X size={16} strokeWidth={1.75} /></button>
        </div>
        <h2>使用帮助</h2>
        <p>审计项目管理器 · 本地优先的证据链知识管理工具，不联网、不执行 SQL。</p>
        <div className="section-title" style={{ margin: "12px 0 8px" }}>三步开始</div>
        <ol style={{ margin: 0, paddingLeft: 22, fontSize: "var(--fs-14)", lineHeight: 1.7 }}>
          <li>新建或打开本地审计项目文件夹，导入调阅资料。</li>
          <li>编写 SQL 脚本并记录检查日志，用双向链接关联资料与疑点。</li>
          <li>在异常与证据、项目成果中整理事实确认书并导出成果包。</li>
        </ol>
        <div className="section-title" style={{ margin: "12px 0 8px" }}>常见问题</div>
        <ul style={{ margin: 0, paddingLeft: 22, fontSize: "var(--fs-14)", lineHeight: 1.7 }}>
          <li>数据存在哪里？项目资料与数据库均保存在所选本地文件夹。</li>
          <li>SQL 会连接数据库吗？不会，仅做文本管理与离线静态检查。</li>
          <li>文字看不清怎么办？使用右下角缩放 / 字号控件或 Ctrl + 滚轮。</li>
        </ul>
        <div className="modal-actions">
          <button type="button" className="btn btn-secondary" onClick={() => { app.setHelpOpen(false); app.setTourStep(0); }}>重看操作指引</button>
          <button type="button" className="btn btn-primary" onClick={() => app.setHelpOpen(false)}>我知道了</button>
        </div>
      </div>
    </div>}
  </>;
}

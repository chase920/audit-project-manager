import { useCallback, useState } from "react";
import { AlertTriangle, ShieldCheck } from "lucide-react";
import { useApp } from "../app/AppContext";
import AnomalyWorkbench from "../workbenches/AnomalyWorkbench";
import SuspicionWorkbench from "../workbenches/SuspicionWorkbench";

const GUIDE = [
  { title: "分类文件夹", desc: "按异常数据类型归类，支持状态机流转与变更历史。" },
  { title: "证据绑定", desc: "证据可指向资料、日志、SQL 脚本或人工运行记录，附 SHA-256。" },
  { title: "版本漂移", desc: "上游产生新版本时显式标黄，需复核并更新引用。" },
  { title: "矛盾登记", desc: "冲突证据与未决矛盾显式可见，出报告前须清零。" },
];

export default function AnomaliesView() {
  const app = useApp();
  const [busy, setBusy] = useState(false);
  const notify = useCallback((message: string) => app.setNotice(message), [app.setNotice]);
  const run = useCallback(async (task: () => Promise<void>) => {
    setBusy(true);
    app.setNotice("");
    try { await task(); } catch (error) { app.setNotice(String(error)); } finally { setBusy(false); }
  }, [app.setNotice]);

  return <>
    <section className="list-pane" aria-label="异常分类说明">
      <div className="list-head"><h2>异常与证据</h2><p className="caption" style={{ margin: "4px 0 0" }}>分类 · 状态机 · 证据链</p></div>
      <div className="list-scroll">
        <div className="wb-list">{GUIDE.map((item, index) => <div className="list-item" key={item.title}>
          <span className="li-icon anomaly">{index === 0 ? <AlertTriangle size={16} strokeWidth={1.75} /> : <ShieldCheck size={16} strokeWidth={1.75} />}</span>
          <span><span className="li-title">{item.title}</span><span className="li-meta">{item.desc}</span></span>
        </div>)}</div>
        <p className="list-empty" style={{ marginTop: 16 }}>状态机：待核实 → 核实中 → 待整改 → 整改中 → 待复核 → 已关闭；支持暂缓。每次流转均写入只追加历史。</p>
      </div>
    </section>

    <main className="content" aria-label="异常与证据内容">
      <div className="content-inner">
        <div className="page-head">
          <div><h1>异常与证据</h1><p>每个异常条目可绑定多条证据与状态流转记录；证据来源与哈希全程可追溯。</p></div>
        </div>
        {app.active?.folderPath
          ? <><AnomalyWorkbench projectPath={app.active.folderPath} busy={busy} run={run} notify={notify} />
              <SuspicionWorkbench /></>
          : <div className="empty-state"><h3>请先选择或创建项目</h3><p>异常与证据数据保存在当前项目数据库中。</p></div>}
      </div>
    </main>
  </>;
}

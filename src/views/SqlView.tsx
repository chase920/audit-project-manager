import { useCallback, useEffect, useState } from "react";
import { Code2, Crosshair, ShieldAlert, Wand2 } from "lucide-react";
import { SQL_DIALECTS, useApp, type SqlDiagnostic } from "../app/AppContext";
import Dropdown, { toOptions } from "../components/Dropdown";
import CodeEditor from "../components/CodeEditor";
import { formatSql } from "../lib/sqlFormatter.js";
import { resolveSqlDialect } from "../lib/sqlDialectMap";
import SqlWorkbench from "../workbenches/SqlWorkbench";
import SqlSnippetWorkbench from "../workbenches/SqlSnippetWorkbench";

export default function SqlView() {
  const app = useApp();
  const [busy, setBusy] = useState(false);
  const [category, setCategory] = useState("全部");
  const [dialect, setDialect] = useState(app.dialect || "标准 SQL");
  const [jumpTo, setJumpTo] = useState<{ line: number; column: number; token: number } | null>(null);
  const notify = useCallback((message: string) => app.setNotice(message), [app.setNotice]);
  const run = useCallback(async (task: () => Promise<void>) => {
    setBusy(true);
    app.setNotice("");
    try { await task(); } catch (error) { app.setNotice(String(error)); } finally { setBusy(false); }
  }, [app.setNotice]);

  const categories = ["全部", ...Array.from(new Set(app.sqlScripts.map(s => s.category).filter(Boolean)))];
  const scripts = app.sqlScripts.filter(s => category === "全部" || s.category === category);
  const selected = app.sqlScripts.find(s => s.id === app.selectedSqlScriptId);

  useEffect(() => {
    setDialect(selected?.dialect || app.dialect || "标准 SQL");
  }, [selected?.id, selected?.dialect, app.dialect]);

  return <>
    <section className="list-pane" aria-label="SQL 脚本列表">
      <div className="list-head">
        <h2>SQL 工作台</h2>
        <p className="caption" style={{ margin: "4px 0 0" }}>{app.sqlScripts.length} 份脚本 · 仅存储与追溯</p>
        <div className="filter-row">
          {categories.map(c => <button type="button" key={c} className={"chip " + (category === c ? "active" : "")} onClick={() => setCategory(c)}>{c}</button>)}
        </div>
      </div>
      <div className="list-scroll">
        {scripts.length === 0 ? <p className="list-empty">尚无脚本。在右侧编写 SQL 并保存为首个不可变版本。</p> :
          <div className="wb-list">{scripts.map(script => <button type="button" key={script.id}
            className={"list-item " + (app.selectedSqlScriptId === script.id ? "active" : "")}
            onClick={() => app.setSelectedSqlScriptId(script.id)}>
            <span className="li-icon script"><Code2 size={16} strokeWidth={1.75} /></span>
            <span>
              <span className="li-title">{script.title}</span>
              <span className="li-meta">{script.dialect} · v{script.currentVersionNo} · {script.updatedAt}</span>
            </span>
          </button>)}</div>}
      </div>
    </section>

    <main className="content" aria-label="SQL 工作台内容">
      <div className="content-inner">
        <div className="page-head">
          <div><h1>SQL 工作台</h1><p>脚本按版本不可变保存，人工运行结果绑定到具体脚本版本并附 SHA-256。</p></div>
        </div>
        <div className="banner banner-info"><ShieldAlert size={16} strokeWidth={1.75} />本工具不建立数据库连接、不执行 SQL、不保存凭据。运行结果由审计人员在外部环境完成后手工登记。</div>

        <section className="panel">
          <div className="panel-title"><h3>新建脚本</h3><span>保存仅存储文本，不执行</span></div>
          <div className="form-grid">
            <label>脚本名称<input value={app.sqlTitle} onChange={e => app.setSqlTitle(e.target.value)} placeholder="例如：收入完整性核查" maxLength={120} /></label>
            <label>脚本分类<input value={app.sqlCategory} onChange={e => app.setSqlCategory(e.target.value)} placeholder="例如：收入、往来、资金" maxLength={40} /></label>
            <label>SQL 方言<Dropdown value={dialect} options={toOptions(SQL_DIALECTS)} onChange={setDialect} ariaLabel="SQL 方言" /></label>
          </div>
          <label className="field-label">脚本正文 <span className="caption">CodeMirror 6 · 语法高亮 · 粘贴自动换行缩进 · Ctrl+Shift+F 格式化</span></label>
          <CodeEditor language="sql" dialect={resolveSqlDialect(dialect)} value={app.sqlContent} onChange={app.setSqlContent}
            editorTheme={app.editorThemeResolved} placeholder="在此粘贴或编写 SQL 脚本。保存只会存储文本，不会执行。"
            ariaLabel="SQL 脚本正文" minHeight={200} maxHeight={560} formatOnPaste
            onFormat={text => app.setSqlContent(formatSql(text))} jumpTo={jumpTo} />
          <div className="editor-toolbar">
            <button type="button" className="btn btn-secondary" onClick={() => app.setSqlContent(formatSql(app.sqlContent))}
              disabled={!app.sqlContent.trim()} title="自动换行、缩进并整理关键字（Ctrl+Shift+F）"><Wand2 size={16} strokeWidth={1.75} />格式化 SQL</button>
            <button type="button" className="btn btn-secondary" onClick={() => void app.validateSqlDraft()} disabled={app.validatingSql || !app.sqlContent.trim()}>{app.validatingSql ? "正在检查…" : "离线静态检查"}</button>
            <button type="button" className="btn btn-primary" onClick={() => void app.createSqlScript(dialect)} disabled={app.sqlBusy || !app.active?.folderPath || !app.sqlTitle.trim() || !app.sqlContent.trim()}>保存为新脚本</button>
            <button type="button" className="btn btn-secondary" onClick={() => void app.saveSqlVersion()} disabled={app.sqlBusy || !app.selectedSqlScriptId || !app.sqlContent.trim()}>保存新版本</button>
            <input value={app.sqlChangeNote} onChange={e => app.setSqlChangeNote(e.target.value)} placeholder="版本说明" maxLength={500} />
          </div>
          <p className="editor-hint">离线检查引号、注释、括号平衡与常见 SQL 陷阱，定位到问题语句并给出修改建议；不连接数据库、不执行 SQL。</p>
          {app.sqlValidation && (() => {
            const items = app.sqlValidation.diagnostics ?? [];
            const errors = items.filter(d => d.severity === "error").length;
            const warnings = items.length - errors;
            const locate = (diagnostic: SqlDiagnostic) => setJumpTo({
              line: diagnostic.line,
              column: diagnostic.column,
              token: Date.now() + Math.random(),
            });
            return <div className={"sql-validation-result " + (app.sqlValidation.valid ? "valid" : "invalid")} role="status">
              <div className="diag-head">
                <strong>{app.sqlValidation.valid ? "静态检查通过" : `发现 ${items.length} 处需要检查的问题`}</strong>
                <span>错误 {errors} · 提示 {warnings} · 已检查 {app.sqlValidation.checkedBytes} 字节</span>
              </div>
              {items.length === 0 && app.sqlValidation.issues.map((issue, index) => <p key={index}>{issue}</p>)}
              {items.map((diagnostic, index) => <article key={index} className={"diag-item diag-" + diagnostic.severity}>
                <div className="diag-row">
                  <span className={"diag-badge " + (diagnostic.severity === "error" ? "error" : "warning")}>
                    {diagnostic.severity === "error" ? "错误" : "提示"} · {diagnostic.code}
                  </span>
                  <span className="diag-loc">第 {diagnostic.line} 行第 {diagnostic.column} 列</span>
                  <button type="button" className="diag-locate" onClick={() => locate(diagnostic)}
                    title="在编辑器中定位到该语句"><Crosshair size={16} strokeWidth={1.75} />定位语句</button>
                </div>
                <p className="diag-message">{diagnostic.message}</p>
                {diagnostic.snippet && <pre className="diag-snippet">{diagnostic.snippet}</pre>}
                <p className="diag-suggestion"><b>修改建议：</b>{diagnostic.suggestion}</p>
                {diagnostic.statementLine !== diagnostic.line && <p className="diag-meta">所属语句起始于第 {diagnostic.statementLine} 行</p>}
              </article>)}
            </div>;
          })()}
        </section>

        {selected && <>
          <h3 className="section-title">版本历史 · {selected.title} <span className="caption">v{selected.currentVersionNo} · {selected.dialect}</span></h3>
          <section className="panel">
            {app.selectedSqlScriptId && <div className="sql-history">
              <div className="wb-list">
                <b>版本列表</b>
                {app.sqlVersions.map(version => <button type="button" key={version.id} className="text-button" style={{ textAlign: "left" }}
                  onClick={() => { app.setSelectedSqlVersionId(version.id); app.setSqlContent(version.content); }}>
                  <span className="badge badge-info">v{version.versionNo}</span> {version.changeNote || "无说明"} <span className="mono caption">{version.contentSha256.slice(0, 12)}…</span>
                </button>)}
              </div>
              <div className="panel" style={{ padding: 0, border: 0, background: "transparent" }}>
                <b>人工运行结果登记（不执行 SQL）</b>
                <div className="form-grid">
                  <label>运行时间<input value={app.sqlRunAt} onChange={e => app.setSqlRunAt(e.target.value)} /></label>
                  <label>执行人<input value={app.sqlExecutor} onChange={e => app.setSqlExecutor(e.target.value)} placeholder="审计人员" /></label>
                  <label>外部环境<input value={app.sqlEnvironment} onChange={e => app.setSqlEnvironment(e.target.value)} placeholder="例如：只读审计环境" /></label>
                  <label>结果类型<Dropdown value={app.sqlOutcome} ariaLabel="结果类型"
                    options={[
                      { value: "manual-success", label: "人工确认成功" },
                      { value: "manual-failure", label: "人工确认失败" },
                      { value: "partial", label: "部分成功" },
                      { value: "unknown", label: "结果未知" },
                    ]} onChange={app.setSqlOutcome} /></label>
                </div>
                <input value={app.sqlRunSummary} onChange={e => app.setSqlRunSummary(e.target.value)} placeholder="结果摘要" maxLength={2000} />
                <textarea value={app.sqlRunNote} onChange={e => app.setSqlRunNote(e.target.value)} placeholder="运行备注" rows={2} maxLength={4000} />
                <button type="button" className="btn btn-secondary" onClick={() => void app.saveManualSqlRun()} disabled={app.sqlBusy || !app.selectedSqlVersionId || !app.sqlRunAt.trim()}>保存人工运行记录（绑定所选版本）</button>
                <div className="row-list">{app.sqlRuns.map(run => <article key={run.id} className="tl-item">
                  <div className="tl-body"><strong>{run.runAt} · {run.outcome}</strong>
                    <div className="caption">版本 {app.sqlVersions.find(version => version.id === run.scriptVersionId)?.versionNo ?? run.scriptVersionId} · {run.executor || "未填写执行人"} · {run.environment || "未填写环境"}</div>
                    <p>{run.summary || "无结果摘要"}</p>
                  </div>
                </article>)}</div>
              </div>
            </div>}
          </section>
        </>}

        <SqlSnippetWorkbench />

        <h3 className="section-title">版本差异、恢复与归档导出</h3>
        {app.active?.folderPath && <SqlWorkbench projectPath={app.active.folderPath} busy={busy} run={run} notify={notify} />}
      </div>
    </main>
  </>;
}

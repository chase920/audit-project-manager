import { useCallback, useEffect, useState } from "react";
import { BookmarkPlus, Plus, Trash2 } from "lucide-react";
import { SQL_DIALECTS, useApp, type SqlSnippet } from "../app/AppContext";
import Dropdown, { toOptions } from "../components/Dropdown";

export default function SqlSnippetWorkbench() {
  const app = useApp();
  const projectPath = app.active?.folderPath || "";
  const [snippets, setSnippets] = useState<SqlSnippet[]>([]);
  const [categoryFilter, setCategoryFilter] = useState("");
  const [title, setTitle] = useState("");
  const [dialect, setDialect] = useState(app.dialect || "标准 SQL");
  const [category, setCategory] = useState("通用");
  const [body, setBody] = useState("");
  const [busy, setBusy] = useState(false);

  const reload = useCallback(async () => {
    setSnippets(await app.listSqlSnippets(categoryFilter));
  }, [app.listSqlSnippets, categoryFilter]);

  useEffect(() => {
    if (projectPath) void reload();
  }, [projectPath, reload]);

  const save = async () => {
    setBusy(true);
    try {
      const result = await app.saveSqlSnippet({
        title: title.trim(),
        dialect,
        category: category.trim() || "通用",
        body: body.trim() || app.sqlContent,
      });
      if (result) {
        setTitle("");
        setBody("");
        await reload();
      }
    } finally { setBusy(false); }
  };

  const remove = async (snippet: SqlSnippet) => {
    setBusy(true);
    try {
      if (await app.deleteSqlSnippet(snippet.id)) {
        app.setNotice(`SQL 片段「${snippet.title}」已删除。`);
        await reload();
      }
    } finally { setBusy(false); }
  };

  return <section className="panel">
    <div className="panel-title"><h3>SQL 片段复用（FR-2.2）</h3><span>按标题保存 · 一键插入编辑器</span></div>
    <p className="caption">片段保存在项目数据库中，可复用常用核查语句；插入后仍由审计人员人工确认，不自动执行。</p>
    <div className="form-grid">
      <label>片段标题<input value={title} onChange={e => setTitle(e.target.value)} maxLength={80} placeholder="例如：应收账龄分析" /></label>
      <label>片段分类<input value={category} onChange={e => setCategory(e.target.value)} maxLength={60} placeholder="通用" /></label>
      <label>SQL 方言<Dropdown value={dialect} ariaLabel="片段方言" options={toOptions(SQL_DIALECTS)} onChange={setDialect} /></label>
    </div>
    <label className="field-label">片段正文 <span className="caption">留空时保存当前编辑器正文</span></label>
    <textarea value={body} onChange={e => setBody(e.target.value)} rows={4} maxLength={20000} placeholder="粘贴需要复用的 SQL 片段，或留空保存上方编辑器中的脚本正文" />
    <div className="inline-row">
      <button type="button" className="btn btn-primary" disabled={busy || !title.trim() || (!body.trim() && !app.sqlContent.trim())} onClick={() => void save()}>
        <BookmarkPlus size={16} strokeWidth={1.75} />保存片段
      </button>
      <button type="button" className="btn btn-ghost" onClick={() => setBody(app.sqlContent)} disabled={!app.sqlContent.trim()}>载入当前脚本正文</button>
    </div>

    <div className="inline-row" style={{ marginTop: 16 }}>
      <span className="caption">分类筛选</span>
      <input value={categoryFilter} onChange={e => setCategoryFilter(e.target.value)} maxLength={60} placeholder="输入分类（留空显示全部）" />
      <button type="button" className="btn btn-ghost" onClick={() => void reload()}>刷新</button>
    </div>
    {snippets.length === 0 ? <p className="list-empty">尚无保存的 SQL 片段。</p> :
      <div className="row-list">{snippets.map(snippet => <article key={snippet.id} className="tl-item">
        <div className="tl-body"><strong>{snippet.title} <span className="badge badge-muted">{snippet.category}</span> <span className="caption">{snippet.dialect}</span></strong>
          <pre className="diag-snippet">{snippet.body}</pre>
          <div className="inline-row">
            <button type="button" className="btn btn-secondary" onClick={() => {
              app.setSqlContent(app.sqlContent.trim() ? `${app.sqlContent.trimEnd()}\n\n${snippet.body}` : snippet.body);
              app.setNotice(`已将片段「${snippet.title}」追加到编辑器。`);
            }}><Plus size={16} strokeWidth={1.75} />插入编辑器</button>
            <button type="button" className="btn btn-ghost" disabled={busy} onClick={() => void remove(snippet)}><Trash2 size={16} strokeWidth={1.75} />删除</button>
          </div>
        </div>
      </article>)}</div>}
  </section>;
}

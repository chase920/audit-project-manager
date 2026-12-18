import { useMemo } from "react";

type Token = { kind: "keyword" | "function" | "string" | "comment" | "number" | "operator"; value: string };
const TOKEN_PATTERN = /(--[^\n]*|\/\*[\s\S]*?\*\/|'(?:''|[^'])*'|"(?:""|[^"])*"|\b(?:SELECT|FROM|WHERE|JOIN|LEFT|RIGHT|INNER|OUTER|FULL|ON|AS|AND|OR|NOT|NULL|IS|IN|EXISTS|BETWEEN|LIKE|GROUP|BY|ORDER|HAVING|UNION|ALL|DISTINCT|INSERT|INTO|VALUES|UPDATE|SET|DELETE|CREATE|ALTER|DROP|TABLE|VIEW|WITH|CASE|WHEN|THEN|ELSE|END|ASC|DESC|LIMIT|OFFSET|FETCH|OVER|PARTITION|ROW|ROWS|CURRENT_DATE|CURRENT_TIMESTAMP)\b|\b(?:COUNT|SUM|AVG|MIN|MAX|COALESCE|NVL|CAST|CONVERT|SUBSTR|SUBSTRING|TRIM|UPPER|LOWER|ROUND|ABS|ROW_NUMBER|RANK|DENSE_RANK)\b|\b\d+(?:\.\d+)?\b|<>|!=|<=|>=|:=|[=<>+*/%-])/gi;

function tokenizeSql(source: string): Token[] {
  const tokens: Token[] = [];
  let cursor = 0;
  for (const match of source.matchAll(TOKEN_PATTERN)) {
    const index = match.index ?? cursor;
    if (index > cursor) tokens.push({ kind: "operator", value: source.slice(cursor, index) });
    const value = match[0];
    const upper = value.toUpperCase();
    const kind: Token["kind"] = value.startsWith("--") || value.startsWith("/*") ? "comment"
      : value.startsWith("'") || value.startsWith('"') ? "string"
      : /^\d/.test(value) ? "number"
      : /^(COUNT|SUM|AVG|MIN|MAX|COALESCE|NVL|CAST|CONVERT|SUBSTR|SUBSTRING|TRIM|UPPER|LOWER|ROUND|ABS|ROW_NUMBER|RANK|DENSE_RANK)$/i.test(value) ? "function"
      : /^(<>|!=|<=|>=|:=|[=<>+*/%-])$/.test(value) ? "operator"
      : "keyword";
    tokens.push({ kind, value });
    cursor = index + value.length;
  }
  if (cursor < source.length) tokens.push({ kind: "operator", value: source.slice(cursor) });
  return tokens;
}

export default function SqlCodeViewer({ content }: { content: string }) {
  const tokens = useMemo(() => tokenizeSql(content), [content]);
  return <pre className="sql-code sql-code-highlight" aria-label="SQL 语法高亮预览"><code>
    {tokens.map((token, index) => token.kind === "operator"
      ? <span key={index}>{token.value}</span>
      : <span key={index} className={\`sql-token-\${token.kind}\`}>{token.value}</span>)}
  </code></pre>;
}

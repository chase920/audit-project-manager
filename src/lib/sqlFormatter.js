// 离线 SQL 文本格式化：仅做词法整理、关键字大写、自动换行与缩进，不连接数据库、不执行 SQL。
const CLAUSE_PHRASES = [
  "UNION ALL", "INSERT INTO", "DELETE FROM", "CREATE TABLE", "CREATE VIEW",
  "ALTER TABLE", "DROP TABLE", "TRUNCATE TABLE", "MERGE INTO", "LEFT JOIN",
  "RIGHT JOIN", "INNER JOIN", "FULL JOIN", "CROSS JOIN", "GROUP BY", "ORDER BY",
  "FETCH FIRST", "WHEN MATCHED", "WHEN NOT MATCHED",
  "SELECT", "FROM", "WHERE", "HAVING", "LIMIT", "OFFSET", "UNION", "INTERSECT",
  "EXCEPT", "VALUES", "UPDATE", "SET", "WITH", "JOIN", "ON", "USING",
  "RETURNING", "DISTINCT",
];

const KEYWORDS = new Set([
  ...CLAUSE_PHRASES,
  "AND", "OR", "NOT", "IN", "IS", "NULL", "LIKE", "BETWEEN", "EXISTS", "AS", "BY",
  "ASC", "DESC", "CASE", "WHEN", "THEN", "ELSE", "END", "CAST", "OVER", "PARTITION",
  "ROWS", "RANGE", "UNBOUNDED", "PRECEDING", "FOLLOWING", "CURRENT", "ROW",
  "COUNT", "SUM", "AVG", "MIN", "MAX", "COALESCE", "IFNULL", "ROUND", "SUBSTRING",
  "CONCAT", "TRIM", "UPPER", "LOWER", "DATE", "TIMESTAMP", "INT", "BIGINT",
  "VARCHAR", "DECIMAL", "NUMERIC", "BOOLEAN", "TEXT", "PRIMARY", "KEY", "FOREIGN",
  "REFERENCES", "UNIQUE", "DEFAULT", "CHECK", "INDEX", "TABLE", "VIEW", "SCHEMA",
  "BEGIN", "COMMIT", "ROLLBACK", "TRANSACTION", "RECURSIVE", "INTO", "TOP",
  "TRUE", "FALSE", "FOR", "ALL", "ANY", "SOME", "GROUPING", "SETS", "CUBE",
  "ROLLUP", "QUALIFY", "WINDOW", "FILTER", "WITHIN", "LATERAL", "APPLY",
]);

const CLAUSE_RANK = new Set([
  "SELECT", "FROM", "WHERE", "GROUP BY", "HAVING", "ORDER BY", "LIMIT", "OFFSET",
  "UNION", "UNION ALL", "INTERSECT", "EXCEPT", "INSERT INTO", "VALUES", "UPDATE",
  "SET", "DELETE FROM", "WITH", "JOIN", "INNER JOIN", "LEFT JOIN", "RIGHT JOIN",
  "FULL JOIN", "CROSS JOIN", "ON", "USING", "CREATE TABLE", "CREATE VIEW",
  "ALTER TABLE", "DROP TABLE", "TRUNCATE TABLE", "MERGE INTO", "RETURNING",
  "WHEN MATCHED", "WHEN NOT MATCHED", "FETCH FIRST",
]);

const LIST_CLAUSES = new Set([
  "SELECT", "FROM", "WHERE", "GROUP BY", "HAVING", "ORDER BY", "SET", "VALUES",
  "ON", "INSERT INTO", "UPDATE", "DELETE FROM", "WITH",
]);

const OPEN_PAREN_SPACE = new Set(["IN", "VALUES", "AS", "ON", "AND", "OR", "WHERE", "FROM", "SELECT", "CASE", "WHEN", "EXISTS", "NOT", "OVER"]);
const BLOCK_PAREN_PREFIX = new Set(["FROM", "JOIN", "INNER JOIN", "LEFT JOIN", "RIGHT JOIN", "FULL JOIN", "CROSS JOIN", "AS", "WITH"]);

function tokenize(input) {
  const tokens = [];
  const src = String(input || "").replace(/\r\n?/g, "\n");
  let i = 0;
  while (i < src.length) {
    const ch = src[i];
    if (/\s/.test(ch)) { i++; continue; }
    if (ch === "-" && src[i + 1] === "-") {
      let end = src.indexOf("\n", i);
      if (end < 0) end = src.length;
      tokens.push({ type: "comment", value: src.slice(i, end).trimEnd() });
      i = end;
      continue;
    }
    if (ch === "/" && src[i + 1] === "*") {
      const end = src.indexOf("*/", i + 2);
      const stop = end < 0 ? src.length : end + 2;
      tokens.push({ type: "comment", value: src.slice(i, stop) });
      i = stop;
      continue;
    }
    if (ch === "'" || ch === '"' || ch === "`") {
      let j = i + 1;
      while (j < src.length) {
        if (src[j] === ch) {
          if (src[j + 1] === ch) { j += 2; continue; }
          j++;
          break;
        }
        j++;
      }
      tokens.push({ type: ch === "'" ? "string" : "quoted", value: src.slice(i, j) });
      i = j;
      continue;
    }
    if (ch === "[") {
      const end = src.indexOf("]", i + 1);
      const stop = end < 0 ? src.length : end + 1;
      tokens.push({ type: "quoted", value: src.slice(i, stop) });
      i = stop;
      continue;
    }
    if (/[0-9]/.test(ch) || (ch === "." && /[0-9]/.test(src[i + 1] || ""))) {
      let j = i;
      while (j < src.length && /[0-9.eE+-]/.test(src[j])) {
        if ((src[j] === "+" || src[j] === "-") && !/[eE]/.test(src[j - 1] || "")) break;
        j++;
      }
      tokens.push({ type: "number", value: src.slice(i, j) });
      i = j;
      continue;
    }
    if (/[A-Za-z_\u4e00-\u9fff]/.test(ch)) {
      let j = i;
      while (j < src.length && /[A-Za-z0-9_$\u4e00-\u9fff]/.test(src[j])) j++;
      tokens.push({ type: "word", value: src.slice(i, j) });
      i = j;
      continue;
    }
    const two = src.slice(i, i + 2);
    if (["<=", ">=", "<>", "!=", "||", "::", "=>"].includes(two)) {
      tokens.push({ type: "op", value: two });
      i += 2;
      continue;
    }
    tokens.push({ type: "punct", value: ch });
    i++;
  }
  return tokens;
}

function normalizeWords(tokens) {
  const out = [];
  for (let i = 0; i < tokens.length; i++) {
    const t = tokens[i];
    if (t.type !== "word") { out.push(t); continue; }
    const upper = t.value.toUpperCase();
    const phrase = CLAUSE_PHRASES.find(p => {
      const parts = p.split(" ");
      if (upper !== parts[0] || i + parts.length > tokens.length) return false;
      return parts.slice(1).every((word, k) => tokens[i + k + 1].type === "word" && tokens[i + k + 1].value.toUpperCase() === word);
    });
    if (phrase) {
      out.push({ type: "word", value: phrase, clause: true });
      i += phrase.split(" ").length - 1;
      continue;
    }
    out.push({ type: "word", value: KEYWORDS.has(upper) ? upper : t.value, clause: CLAUSE_RANK.has(upper) });
  }
  return out;
}

export function formatSql(input, options = {}) {
  const step = " ".repeat(Math.max(2, Math.min(4, Number(options.indentSize) || 2)));
  const tokens = normalizeWords(tokenize(input));
  const lines = [];
  let cur = "";
  let depth = 0;
  let clauseDepth = 0;
  let betweenPending = false;
  const caseStack = [];
  const parenStack = [];
  let last = null;

  const flush = () => {
    const trimmed = cur.trimEnd();
    if (trimmed) lines.push(trimmed);
    cur = "";
  };
  const push = (value, space = true) => {
    if (space && cur && !cur.endsWith(" ")) cur += " ";
    cur += value;
  };
  const breakLine = (level) => {
    flush();
    cur = step.repeat(Math.max(0, Math.min(6, level)));
  };
  const spaceBefore = (t) => {
    if (!last) return false;
    if (last.type === "punct" && ["(", ".", "::"].includes(last.value)) return false;
    if (t.type === "punct" && [",", ")", ";", "."].includes(t.value)) return false;
    if (t.type === "punct" && t.value === "(") {
      return last.type === "word" && OPEN_PAREN_SPACE.has(last.value);
    }
    return true;
  };

  for (let i = 0; i < tokens.length; i++) {
    const t = tokens[i];

    if (t.type === "comment") {
      if (t.value.startsWith("/*") && t.value.includes("\n")) {
        t.value.split("\n").forEach((part, idx) => {
          if (idx === 0) {
            if (cur.trim()) { flush(); lines.push(step.repeat(depth) + part); }
            else push(part, false);
          } else {
            flush();
            lines.push(part);
          }
        });
        cur = "";
      } else {
        if (cur.trim()) flush();
        lines.push(step.repeat(depth) + t.value);
      }
      last = t;
      continue;
    }

    if (t.type === "word" && t.clause && CLAUSE_RANK.has(t.value)) {
      breakLine(depth);
      push(t.value, false);
      clauseDepth = depth;
      betweenPending = false;
      if (LIST_CLAUSES.has(t.value)) breakLine(depth + 1);
      last = t;
      continue;
    }

    if (t.type === "word" && (t.value === "AND" || t.value === "OR") && depth === clauseDepth) {
      if (t.value === "AND" && betweenPending) {
        betweenPending = false;
        push(t.value, true);
      } else {
        breakLine(depth + 1);
        push(t.value, false);
      }
      last = t;
      continue;
    }

    if (t.value === "BETWEEN") betweenPending = true;

    if (t.type === "word" && ["CASE", "WHEN", "THEN", "ELSE", "END"].includes(t.value)) {
      const base = caseStack.length ? caseStack[caseStack.length - 1] : depth;
      if (t.value === "CASE") {
        const currentIndent = (cur.match(/^ */)?.[0].length || 0) / step.length;
        const level = cur.trim() ? currentIndent : depth + 1;
        caseStack.push(level);
        breakLine(level);
        push("CASE", false);
      } else if (t.value === "END") {
        caseStack.pop();
        breakLine(base);
        push("END", false);
      } else {
        breakLine(base + 1);
        push(t.value, false);
      }
      last = t;
      continue;
    }

    if (t.type === "punct" && t.value === "," && depth === clauseDepth) {
      cur = cur.trimEnd().replace(/,$/, "").trimEnd();
      push(",", false);
      breakLine(depth + 1);
      last = t;
      continue;
    }

    if (t.type === "punct" && t.value === "(") {
      const isBlock = last?.type === "word" && BLOCK_PAREN_PREFIX.has(last.value);
      push("(", spaceBefore(t));
      depth++;
      parenStack.push(isBlock);
      if (isBlock) clauseDepth = depth;
      last = t;
      continue;
    }

    if (t.type === "punct" && t.value === ")") {
      const wasBlock = parenStack.pop();
      depth = Math.max(0, depth - 1);
      if (wasBlock) clauseDepth = Math.min(clauseDepth, depth);
      cur = cur.trimEnd();
      push(")", false);
      last = t;
      continue;
    }

    if (t.type === "punct" && t.value === ";") {
      cur = cur.trimEnd();
      push(";", false);
      flush();
      lines.push("");
      clauseDepth = depth;
      last = t;
      continue;
    }

    push(t.value, spaceBefore(t));
    last = t;
  }
  flush();
  return lines.join("\n").replace(/[ \t]+\n/g, "\n").replace(/\n{3,}/g, "\n\n").trim();
}

export default formatSql;

import test from "node:test";
import assert from "node:assert/strict";
import { formatSql } from "./sqlFormatter.js";

test("formats select clauses, commas, operators and keywords", () => {
  const out = formatSql("select a.id,a.amount from t_a a where a.amount>100 and a.flag=1 order by a.amount desc limit 10;");
  assert.match(out, /^SELECT\n  a\.id,\n  a\.amount\nFROM\n  t_a a\nWHERE\n  a\.amount > 100\n  AND a\.flag = 1\nORDER BY\n  a\.amount DESC\nLIMIT 10;$/);
});

test("keeps string literals, comments and quoted identifiers intact", () => {
  const sql = "select '中文,逗号;分号--注释' as txt, \"Amount\" from `ledger` /* 块\n注释 */ where [name] = 'it''s ok'";
  const out = formatSql(sql);
  assert.ok(out.includes("'中文,逗号;分号--注释'"));
  assert.ok(out.includes('"Amount"'));
  assert.ok(out.includes("`ledger`"));
  assert.ok(out.includes("[name]"));
  assert.ok(out.includes("'it''s ok'"));
  assert.ok(out.includes("/* 块\n注释 */"));
});

test("keeps BETWEEN ... AND on the same line", () => {
  const out = formatSql("select id from t where dt between '2026-01-01' and '2026-12-31' and amount > 0");
  assert.ok(out.includes("BETWEEN '2026-01-01' AND '2026-12-31'"));
  assert.ok(out.includes("\n  AND amount > 0"));
});

test("indents CASE expressions and preserves function calls", () => {
  const out = formatSql("select case when a>0 then '正' else '负' end as flag, coalesce(x,0) as val from t");
  assert.ok(out.includes("  CASE\n    WHEN a > 0\n    THEN '正'\n    ELSE '负'\n  END AS flag,"));
  assert.ok(out.includes("COALESCE(x, 0) AS val"));
});

test("separates multiple statements and is idempotent", () => {
  const sql = "select 1 from t; update t set a=1 where id=2;";
  const once = formatSql(sql);
  assert.ok(once.includes(";\n\nUPDATE"));
  assert.equal(formatSql(once), once);
});

test("handles empty input, whitespace and inline comments", () => {
  assert.equal(formatSql(""), "");
  assert.equal(formatSql("   \n\t "), "");
  const out = formatSql("select id -- 主键\nfrom t");
  assert.ok(out.includes("-- 主键"));
  assert.ok(out.includes("FROM"));
});

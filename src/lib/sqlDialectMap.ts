import { MSSQL, MySQL, PLSQL, PostgreSQL, SQLDialect, SQLite, StandardSQL } from "@codemirror/lang-sql";

const DM = SQLDialect.define({
  keywords: "select from where group by having order by limit offset join left right inner outer full on as union all insert into values update set delete create alter drop table view index sequence trigger procedure function begin end declare cursor fetch commit rollback grant revoke connect by start with nvl decode rownum case when then else end exists in like between is null not and or distinct with",
  types: "number varchar2 char date timestamp clob blob decimal integer float raw",
});

const HIVE = SQLDialect.define({
  keywords: "select from where group by having order by limit join left right inner outer full on as union all insert overwrite into table create alter drop view database partition clustered sorted tblproperties distribute sort cluster by lateral view explode collect_set collect_list cast regexp get_json_object case when then else end exists in like between is null not and or distinct with",
  types: "int bigint smallint tinyint string varchar boolean float double decimal date timestamp binary array map struct",
});

const CLICKHOUSE = SQLDialect.define({
  keywords: "select from where group by having order by limit offset join left right inner outer full on as union all insert into values update delete create alter drop table view database engine partition by ttl settings prewhere array join with toStartOfDay toYYYYMM sumIf countIf groupArray case when then else end exists in like between is null not and or distinct",
  types: "int8 int16 int32 int64 uint8 uint16 uint32 uint64 float32 float64 string fixedstring date datetime decimal boolean nullable lowcardinality array tuple map",
});

export const EXTRA_SQL_KEYWORDS: Record<string, string> = {
  "达梦 DM SQL": "top connect by start with nvl decode rownum",
  "人大金仓 KingbaseES": "returning ilike",
  "GaussDB SQL": "distribute by distribute replication",
  "Hive SQL": "partition by lateral view explode collect_set",
  "Spark SQL": "partition by lateral view explode collect_list",
  "ClickHouse SQL": "prewhere engine ttl settings",
  "Snowflake SQL": "qualify lateral flatten",
  "BigQuery SQL": "unnest qualify struct",
};

export function resolveSqlDialect(name: string | undefined): SQLDialect {
  switch (name) {
    case "MySQL": return MySQL;
    case "PostgreSQL": return PostgreSQL;
    case "Microsoft SQL Server (T-SQL)": return MSSQL;
    case "Oracle SQL / PL/SQL": return PLSQL;
    case "SQLite": return SQLite;
    case "达梦 DM SQL": return DM;
    case "人大金仓 KingbaseES": return PostgreSQL;
    case "GaussDB SQL": return PostgreSQL;
    case "Hive SQL":
    case "Spark SQL": return HIVE;
    case "ClickHouse SQL": return CLICKHOUSE;
    default: return StandardSQL;
  }
}

export type SqlFormatOptions = {
  indentSize?: number;
};

export declare function formatSql(input: string, options?: SqlFormatOptions): string;
export default formatSql;

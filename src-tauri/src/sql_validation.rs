use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct SqlValidationIssue {
    pub line: usize,
    pub severity: String,
    pub message: String,
}
#[derive(Debug, Serialize)]
pub struct SqlValidationReport {
    pub statement_count: usize,
    pub issues: Vec<SqlValidationIssue>,
    pub balanced: bool,
}

#[derive(Clone,Copy,PartialEq)]
enum State { Normal, Single, Double, Backtick, LineComment, BlockComment }

pub fn validate_sql_text(sql:&str)->SqlValidationReport{
    let chars:Vec<char>=sql.chars().collect();
    let mut state=State::Normal;
    let mut line=1usize;
    let mut stack:Vec<(char,usize)>=Vec::new();
    let mut issues=Vec::new();
    let mut statements=0usize;
    let mut i=0usize;
    while i<chars.len(){
        let ch=chars[i];
        let next=chars.get(i+1).copied();
        match state{
            State::Normal=>{
                if ch=='-'&&next==Some('-'){state=State::LineComment;i+=1}
                else if ch=='/'&&next==Some('*'){state=State::BlockComment;i+=1}
                else if ch=='\''{state=State::Single}
                else if ch=='"'{state=State::Double}
                else if ch=='`'{state=State::Backtick}
                else if ch=='('{stack.push((ch,line))}
                else if ch=='['{stack.push((ch,line))}
                else if ch=='{'{stack.push((ch,line))}
                else if ch==')'||ch==']'||ch=='}'{
                    let expected=match ch{')'=>'(',']'=>'[',_=>'{'}; 
                    if stack.last().map(|v|v.0)==Some(expected){stack.pop();}
                    else{issues.push(SqlValidationIssue{line,severity:"error".into(),message:format!("存在未匹配的结束符号 {ch}")});}
                }else if ch==';'{statements+=1}
            }
            State::Single=>{if ch=='\''{if next==Some('\''){i+=1}else{state=State::Normal}}}
            State::Double=>{if ch=='"'{if next==Some('"'){i+=1}else{state=State::Normal}}}
            State::Backtick=>{if ch=='`'{if next==Some('`'){i+=1}else{state=State::Normal}}}
            State::LineComment=>{if ch=='\n'{state=State::Normal}}
            State::BlockComment=>{if ch=='*'&&next==Some('/'){state=State::Normal;i+=1}}
        }
        if ch=='\n'{line+=1}
        i+=1;
    }
    match state{
        State::Single=>issues.push(SqlValidationIssue{line,severity:"error".into(),message:"字符串单引号未闭合".into()}),
        State::Double=>issues.push(SqlValidationIssue{line,severity:"error".into(),message:"双引号标识符未闭合".into()}),
        State::Backtick=>issues.push(SqlValidationIssue{line,severity:"error".into(),message:"反引号标识符未闭合".into()}),
        State::BlockComment=>issues.push(SqlValidationIssue{line,severity:"error".into(),message:"块注释 /* 未闭合".into()}),
        _=>{}
    }
    for (opening,opening_line) in stack.into_iter().rev(){
        issues.push(SqlValidationIssue{line:opening_line,severity:"error".into(),message:format!("第 {opening_line} 行的括号 {opening} 未闭合")});
    }
    let balanced=issues.is_empty();
    SqlValidationReport{statement_count:statements,issues,balanced}
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn ignores_brackets_inside_strings_and_comments(){
        let r=validate_sql_text("SELECT '(' AS x; -- )\nSELECT /* ( */ 2;");
        assert!(r.balanced);
        assert_eq!(r.statement_count,2);
    }
    #[test]
    fn finds_unclosed_quote_comment_and_brackets(){
        assert!(!validate_sql_text("SELECT 'abc").balanced);
        assert!(!validate_sql_text("SELECT /* abc").balanced);
        assert!(!validate_sql_text("SELECT (1").balanced);
        assert!(!validate_sql_text("SELECT 1)").balanced);
    }
    #[test]
    fn supports_escaped_quotes_and_nested_parentheses(){
        let r=validate_sql_text("SELECT 'it''s fine', ((2 + 3));");
        assert!(r.balanced);
        assert_eq!(r.statement_count,1);
    }
}

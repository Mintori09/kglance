use crate::features::sheet::types::SheetData;

const MAX_PASSES: usize = 5;

#[derive(Debug, Clone, PartialEq)]
enum Value {
    Number(f64),
    Text(String),
    Bool(bool),
    Empty,
}

impl Value {
    fn from_cell(raw: &str) -> Self {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            Value::Empty
        } else if trimmed.eq_ignore_ascii_case("true") {
            Value::Bool(true)
        } else if trimmed.eq_ignore_ascii_case("false") {
            Value::Bool(false)
        } else if let Ok(n) = trimmed.parse::<f64>() {
            Value::Number(n)
        } else {
            Value::Text(trimmed.to_string())
        }
    }

    fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Number(n) => Some(*n),
            Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
            Value::Text(s) => s.trim().parse::<f64>().ok(),
            Value::Empty => Some(0.0),
        }
    }

    fn as_bool(&self) -> bool {
        match self {
            Value::Bool(b) => *b,
            Value::Number(n) => *n != 0.0,
            Value::Text(s) => !s.is_empty() && !s.eq_ignore_ascii_case("false"),
            Value::Empty => false,
        }
    }

    fn as_text(&self) -> String {
        match self {
            Value::Number(n) => format_number(*n),
            Value::Text(s) => s.clone(),
            Value::Bool(b) => if *b { "TRUE" } else { "FALSE" }.to_string(),
            Value::Empty => String::new(),
        }
    }
}

fn format_number(n: f64) -> String {
    if n.is_nan() {
        return "#VALUE!".to_string();
    }
    if n.is_infinite() {
        return "#DIV/0!".to_string();
    }
    if (n - n.round()).abs() < 1e-9 && n.abs() < 1e15 {
        format!("{}", n.round() as i64)
    } else {
        let s = format!("{n:.4}");
        let trimmed = s.trim_end_matches('0').trim_end_matches('.');
        if trimmed == "-0" {
            "0".to_string()
        } else {
            trimmed.to_string()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CellRef {
    sheet: Option<String>,
    row: usize,
    col: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RangeRef {
    sheet: Option<String>,
    start_row: usize,
    end_row: usize,
    start_col: usize,
    end_col: usize,
}

#[derive(Debug, Clone)]
enum Expr {
    Literal(Value),
    Cell(CellRef),
    Range(RangeRef),
    UnaryNeg(Box<Expr>),
    BinaryOp {
        left: Box<Expr>,
        op: BinOp,
        right: Box<Expr>,
    },
    FuncCall {
        name: String,
        args: Vec<Expr>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Concat,
    Eq,
    Neq,
    Lt,
    Lte,
    Gt,
    Gte,
}

#[derive(Debug, Clone, PartialEq)]
enum EvalError {
    Pending,
    DivZero,
    Unsupported,
    Syntax,
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Number(f64),
    StringLit(String),
    Ident(String),
    SheetPrefix(String),
    LParen,
    RParen,
    Comma,
    Colon,
    Plus,
    Minus,
    Star,
    Slash,
    Amp,
    Eq,
    Neq,
    Lt,
    Lte,
    Gt,
    Gte,
}

fn tokenize(input: &str) -> Result<Vec<Token>, EvalError> {
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    let mut tokens = Vec::new();

    while i < chars.len() {
        let ch = chars[i];
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        match ch {
            '(' => {
                tokens.push(Token::LParen);
                i += 1;
            }
            ')' => {
                tokens.push(Token::RParen);
                i += 1;
            }
            ',' | ';' => {
                tokens.push(Token::Comma);
                i += 1;
            }
            ':' => {
                tokens.push(Token::Colon);
                i += 1;
            }
            '+' => {
                tokens.push(Token::Plus);
                i += 1;
            }
            '-' => {
                tokens.push(Token::Minus);
                i += 1;
            }
            '*' => {
                tokens.push(Token::Star);
                i += 1;
            }
            '/' => {
                tokens.push(Token::Slash);
                i += 1;
            }
            '&' => {
                tokens.push(Token::Amp);
                i += 1;
            }
            '=' => {
                tokens.push(Token::Eq);
                i += 1;
            }
            '<' => {
                if chars.get(i + 1) == Some(&'>') {
                    tokens.push(Token::Neq);
                    i += 2;
                } else if chars.get(i + 1) == Some(&'=') {
                    tokens.push(Token::Lte);
                    i += 2;
                } else {
                    tokens.push(Token::Lt);
                    i += 1;
                }
            }
            '>' => {
                if chars.get(i + 1) == Some(&'=') {
                    tokens.push(Token::Gte);
                    i += 2;
                } else {
                    tokens.push(Token::Gt);
                    i += 1;
                }
            }
            '"' => {
                i += 1;
                let mut s = String::new();
                let mut closed = false;
                while i < chars.len() {
                    if chars[i] == '"' {
                        if chars.get(i + 1) == Some(&'"') {
                            s.push('"');
                            i += 2;
                        } else {
                            i += 1;
                            closed = true;
                            break;
                        }
                    } else {
                        s.push(chars[i]);
                        i += 1;
                    }
                }
                if !closed {
                    return Err(EvalError::Syntax);
                }
                tokens.push(Token::StringLit(s));
            }
            '\'' => {
                i += 1;
                let mut name = String::new();
                let mut closed = false;
                while i < chars.len() {
                    if chars[i] == '\'' {
                        if chars.get(i + 1) == Some(&'\'') {
                            name.push('\'');
                            i += 2;
                        } else {
                            i += 1;
                            closed = true;
                            break;
                        }
                    } else {
                        name.push(chars[i]);
                        i += 1;
                    }
                }
                if !closed {
                    return Err(EvalError::Syntax);
                }
                if chars.get(i) == Some(&'!') {
                    i += 1;
                    tokens.push(Token::SheetPrefix(name));
                } else {
                    tokens.push(Token::Ident(name));
                }
            }
            c if c.is_ascii_digit() || c == '.' => {
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                    i += 1;
                }
                let s: String = chars[start..i].iter().collect();
                let n = s.parse::<f64>().map_err(|_| EvalError::Syntax)?;
                tokens.push(Token::Number(n));
            }
            c if c.is_alphanumeric() || c == '_' || c == '$' => {
                let start = i;
                while i < chars.len()
                    && (chars[i].is_alphanumeric() || chars[i] == '_' || chars[i] == '$')
                {
                    i += 1;
                }
                let s: String = chars[start..i].iter().collect();
                if chars.get(i) == Some(&'!') {
                    i += 1;
                    tokens.push(Token::SheetPrefix(s));
                } else {
                    tokens.push(Token::Ident(s));
                }
            }
            _ => return Err(EvalError::Syntax),
        }
    }

    Ok(tokens)
}

fn parse_cell_coord(s: &str) -> Option<(usize, usize)> {
    let cleaned: String = s.chars().filter(|&c| c != '$').collect();
    let mut col_part = String::new();
    let mut row_part = String::new();
    let mut in_digits = false;

    for ch in cleaned.chars() {
        if ch.is_ascii_alphabetic() && !in_digits {
            col_part.push(ch.to_ascii_uppercase());
        } else if ch.is_ascii_digit() {
            in_digits = true;
            row_part.push(ch);
        } else {
            return None;
        }
    }

    if col_part.is_empty() || col_part.len() > 3 || row_part.is_empty() {
        return None;
    }

    let mut col = 0usize;
    for b in col_part.bytes() {
        col = col.checked_mul(26)?.checked_add((b - b'A' + 1) as usize)?;
    }
    let row = row_part.parse::<usize>().ok()?;
    if row == 0 || col == 0 || col > 16_384 {
        return None;
    }
    Some((row - 1, col - 1))
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<Token> {
        let tok = self.tokens.get(self.pos).cloned();
        if tok.is_some() {
            self.pos += 1;
        }
        tok
    }

    fn parse_expr(&mut self) -> Result<Expr, EvalError> {
        self.parse_comparison()
    }

    fn parse_comparison(&mut self) -> Result<Expr, EvalError> {
        let mut left = self.parse_concat()?;
        while let Some(op) = match self.peek() {
            Some(Token::Eq) => Some(BinOp::Eq),
            Some(Token::Neq) => Some(BinOp::Neq),
            Some(Token::Lt) => Some(BinOp::Lt),
            Some(Token::Lte) => Some(BinOp::Lte),
            Some(Token::Gt) => Some(BinOp::Gt),
            Some(Token::Gte) => Some(BinOp::Gte),
            _ => None,
        } {
            self.next();
            let right = self.parse_concat()?;
            left = Expr::BinaryOp {
                left: Box::new(left),
                op,
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_concat(&mut self) -> Result<Expr, EvalError> {
        let mut left = self.parse_add()?;
        while matches!(self.peek(), Some(Token::Amp)) {
            self.next();
            let right = self.parse_add()?;
            left = Expr::BinaryOp {
                left: Box::new(left),
                op: BinOp::Concat,
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_add(&mut self) -> Result<Expr, EvalError> {
        let mut left = self.parse_mul()?;
        while let Some(op) = match self.peek() {
            Some(Token::Plus) => Some(BinOp::Add),
            Some(Token::Minus) => Some(BinOp::Sub),
            _ => None,
        } {
            self.next();
            let right = self.parse_mul()?;
            left = Expr::BinaryOp {
                left: Box::new(left),
                op,
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_mul(&mut self) -> Result<Expr, EvalError> {
        let mut left = self.parse_unary()?;
        while let Some(op) = match self.peek() {
            Some(Token::Star) => Some(BinOp::Mul),
            Some(Token::Slash) => Some(BinOp::Div),
            _ => None,
        } {
            self.next();
            let right = self.parse_unary()?;
            left = Expr::BinaryOp {
                left: Box::new(left),
                op,
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr, EvalError> {
        if matches!(self.peek(), Some(Token::Minus)) {
            self.next();
            return Ok(Expr::UnaryNeg(Box::new(self.parse_unary()?)));
        }
        if matches!(self.peek(), Some(Token::Plus)) {
            self.next();
            return self.parse_unary();
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Result<Expr, EvalError> {
        match self.next().ok_or(EvalError::Syntax)? {
            Token::Number(n) => Ok(Expr::Literal(Value::Number(n))),
            Token::StringLit(s) => Ok(Expr::Literal(Value::Text(s))),
            Token::LParen => {
                let expr = self.parse_expr()?;
                if !matches!(self.next(), Some(Token::RParen)) {
                    return Err(EvalError::Syntax);
                }
                Ok(expr)
            }
            Token::SheetPrefix(sheet_name) => {
                let start_ident = match self.next() {
                    Some(Token::Ident(s)) => s,
                    _ => return Err(EvalError::Syntax),
                };
                let (sr, sc) = parse_cell_coord(&start_ident).ok_or(EvalError::Syntax)?;
                if matches!(self.peek(), Some(Token::Colon)) {
                    self.next();
                    let end_ident = match self.next() {
                        Some(Token::Ident(s)) => s,
                        _ => return Err(EvalError::Syntax),
                    };
                    let (er, ec) = parse_cell_coord(&end_ident).ok_or(EvalError::Syntax)?;
                    Ok(Expr::Range(RangeRef {
                        sheet: Some(sheet_name),
                        start_row: sr.min(er),
                        end_row: sr.max(er),
                        start_col: sc.min(ec),
                        end_col: sc.max(ec),
                    }))
                } else {
                    Ok(Expr::Cell(CellRef {
                        sheet: Some(sheet_name),
                        row: sr,
                        col: sc,
                    }))
                }
            }
            Token::Ident(ident) => {
                if matches!(self.peek(), Some(Token::LParen)) {
                    self.next();
                    let mut args = Vec::new();
                    if !matches!(self.peek(), Some(Token::RParen)) {
                        loop {
                            args.push(self.parse_expr()?);
                            if matches!(self.peek(), Some(Token::Comma)) {
                                self.next();
                            } else {
                                break;
                            }
                        }
                    }
                    if !matches!(self.next(), Some(Token::RParen)) {
                        return Err(EvalError::Syntax);
                    }
                    Ok(Expr::FuncCall {
                        name: ident.to_ascii_uppercase(),
                        args,
                    })
                } else if ident.eq_ignore_ascii_case("TRUE") {
                    Ok(Expr::Literal(Value::Bool(true)))
                } else if ident.eq_ignore_ascii_case("FALSE") {
                    Ok(Expr::Literal(Value::Bool(false)))
                } else if let Some((sr, sc)) = parse_cell_coord(&ident) {
                    if matches!(self.peek(), Some(Token::Colon)) {
                        self.next();
                        let end_ident = match self.next() {
                            Some(Token::Ident(s)) => s,
                            _ => return Err(EvalError::Syntax),
                        };
                        let (er, ec) = parse_cell_coord(&end_ident).ok_or(EvalError::Syntax)?;
                        Ok(Expr::Range(RangeRef {
                            sheet: None,
                            start_row: sr.min(er),
                            end_row: sr.max(er),
                            start_col: sc.min(ec),
                            end_col: sc.max(ec),
                        }))
                    } else {
                        Ok(Expr::Cell(CellRef {
                            sheet: None,
                            row: sr,
                            col: sc,
                        }))
                    }
                } else {
                    Err(EvalError::Unsupported)
                }
            }
            _ => Err(EvalError::Syntax),
        }
    }
}

fn find_sheet<'a>(
    sheets: &'a [SheetData],
    active_sheet: usize,
    name: Option<&str>,
) -> Option<&'a SheetData> {
    match name {
        None => sheets.get(active_sheet),
        Some(n) => sheets
            .iter()
            .find(|s| s.name == n || s.name.eq_ignore_ascii_case(n)),
    }
}

fn get_cell_value(
    sheets: &[SheetData],
    active_sheet: usize,
    cref: &CellRef,
) -> Result<Value, EvalError> {
    let sheet =
        find_sheet(sheets, active_sheet, cref.sheet.as_deref()).ok_or(EvalError::Unsupported)?;
    let raw = sheet
        .rows
        .get(cref.row)
        .and_then(|r| r.get(cref.col))
        .map(String::as_str)
        .unwrap_or("");
    if raw.starts_with('=') {
        return Err(EvalError::Pending);
    }
    Ok(Value::from_cell(raw))
}

fn get_range_values(
    sheets: &[SheetData],
    active_sheet: usize,
    rref: &RangeRef,
) -> Result<Vec<Value>, EvalError> {
    let sheet =
        find_sheet(sheets, active_sheet, rref.sheet.as_deref()).ok_or(EvalError::Unsupported)?;
    if sheet.rows.is_empty() {
        return Ok(Vec::new());
    }
    let end_row = rref.end_row.min(sheet.rows.len().saturating_sub(1));
    let mut vals = Vec::new();
    for r in rref.start_row..=end_row {
        let row = &sheet.rows[r];
        let end_col = rref.end_col.min(row.len().saturating_sub(1));
        for c in rref.start_col..=end_col {
            let raw = row.get(c).map(String::as_str).unwrap_or("");
            if raw.starts_with('=') {
                return Err(EvalError::Pending);
            }
            vals.push(Value::from_cell(raw));
        }
    }
    Ok(vals)
}

fn wildcard_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.to_lowercase().chars().collect();
    let t: Vec<char> = text.to_lowercase().chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star_idx, mut match_idx) = (None, 0usize);

    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_idx = Some(pi);
            match_idx = ti;
            pi += 1;
        } else if let Some(si) = star_idx {
            pi = si + 1;
            match_idx += 1;
            ti = match_idx;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

fn matches_criteria(val: &Value, criteria: &str) -> bool {
    let crit = criteria.trim();
    let (op, rhs) = if let Some(rest) = crit.strip_prefix(">=") {
        (">=", rest.trim())
    } else if let Some(rest) = crit.strip_prefix("<=") {
        ("<=", rest.trim())
    } else if let Some(rest) = crit.strip_prefix("<>") {
        ("<>", rest.trim())
    } else if let Some(rest) = crit.strip_prefix('>') {
        (">", rest.trim())
    } else if let Some(rest) = crit.strip_prefix('<') {
        ("<", rest.trim())
    } else if let Some(rest) = crit.strip_prefix('=') {
        ("=", rest.trim())
    } else {
        ("=", crit)
    };

    if let (Some(lv), Ok(rv)) = (val.as_f64(), rhs.parse::<f64>())
        && !matches!(val, Value::Empty)
    {
        return match op {
            "=" => (lv - rv).abs() < 1e-9,
            "<>" => (lv - rv).abs() >= 1e-9,
            ">" => lv > rv,
            ">=" => lv >= rv,
            "<" => lv < rv,
            "<=" => lv <= rv,
            _ => false,
        };
    }

    let lt = val.as_text();
    if op == "=" && (rhs.contains('*') || rhs.contains('?')) {
        return wildcard_match(rhs, &lt);
    }
    if op == "<>" && (rhs.contains('*') || rhs.contains('?')) {
        return !wildcard_match(rhs, &lt);
    }

    let lc = lt.to_lowercase();
    let rc = rhs.to_lowercase();
    match op {
        "=" => lc == rc,
        "<>" => lc != rc,
        ">" => lc > rc,
        ">=" => lc >= rc,
        "<" => lc < rc,
        "<=" => lc <= rc,
        _ => false,
    }
}

fn compare_values(lv: &Value, rv: &Value, op: BinOp) -> bool {
    if let (Some(ln), Some(rn)) = (lv.as_f64(), rv.as_f64())
        && !matches!(lv, Value::Empty)
        && !matches!(rv, Value::Empty)
    {
        return match op {
            BinOp::Eq => (ln - rn).abs() < 1e-9,
            BinOp::Neq => (ln - rn).abs() >= 1e-9,
            BinOp::Lt => ln < rn,
            BinOp::Lte => ln <= rn,
            BinOp::Gt => ln > rn,
            BinOp::Gte => ln >= rn,
            _ => false,
        };
    }

    let lt = lv.as_text().to_lowercase();
    let rt = rv.as_text().to_lowercase();
    match op {
        BinOp::Eq => lt == rt,
        BinOp::Neq => lt != rt,
        BinOp::Lt => lt < rt,
        BinOp::Lte => lt <= rt,
        BinOp::Gt => lt > rt,
        BinOp::Gte => lt >= rt,
        _ => false,
    }
}

fn eval_arg_values(
    sheets: &[SheetData],
    active_sheet: usize,
    expr: &Expr,
) -> Result<Vec<Value>, EvalError> {
    match expr {
        Expr::Range(rref) => get_range_values(sheets, active_sheet, rref),
        other => Ok(vec![eval_expr(sheets, active_sheet, other)?]),
    }
}

fn eval_expr(sheets: &[SheetData], active_sheet: usize, expr: &Expr) -> Result<Value, EvalError> {
    match expr {
        Expr::Literal(v) => Ok(v.clone()),
        Expr::Cell(cref) => get_cell_value(sheets, active_sheet, cref),
        Expr::Range(_) => Err(EvalError::Unsupported),
        Expr::UnaryNeg(inner) => {
            let v = eval_expr(sheets, active_sheet, inner)?;
            Ok(Value::Number(-v.as_f64().ok_or(EvalError::Syntax)?))
        }
        Expr::BinaryOp { left, op, right } => {
            let lv = eval_expr(sheets, active_sheet, left)?;
            let rv = eval_expr(sheets, active_sheet, right)?;
            match op {
                BinOp::Add => Ok(Value::Number(
                    lv.as_f64().unwrap_or(0.0) + rv.as_f64().unwrap_or(0.0),
                )),
                BinOp::Sub => Ok(Value::Number(
                    lv.as_f64().unwrap_or(0.0) - rv.as_f64().unwrap_or(0.0),
                )),
                BinOp::Mul => Ok(Value::Number(
                    lv.as_f64().unwrap_or(0.0) * rv.as_f64().unwrap_or(0.0),
                )),
                BinOp::Div => {
                    let denom = rv.as_f64().unwrap_or(0.0);
                    if denom == 0.0 {
                        Err(EvalError::DivZero)
                    } else {
                        Ok(Value::Number(lv.as_f64().unwrap_or(0.0) / denom))
                    }
                }
                BinOp::Concat => Ok(Value::Text(format!("{}{}", lv.as_text(), rv.as_text()))),
                BinOp::Eq | BinOp::Neq | BinOp::Lt | BinOp::Lte | BinOp::Gt | BinOp::Gte => {
                    Ok(Value::Bool(compare_values(&lv, &rv, *op)))
                }
            }
        }
        Expr::FuncCall { name, args } => eval_func(sheets, active_sheet, name, args),
    }
}

fn eval_func(
    sheets: &[SheetData],
    active_sheet: usize,
    name: &str,
    args: &[Expr],
) -> Result<Value, EvalError> {
    match name {
        "SUM" => {
            let mut sum = 0.0;
            for arg in args {
                for v in eval_arg_values(sheets, active_sheet, arg)? {
                    if let Value::Number(n) = v {
                        sum += n;
                    }
                }
            }
            Ok(Value::Number(sum))
        }
        "AVERAGE" => {
            let mut sum = 0.0;
            let mut count = 0usize;
            for arg in args {
                for v in eval_arg_values(sheets, active_sheet, arg)? {
                    if let Value::Number(n) = v {
                        sum += n;
                        count += 1;
                    }
                }
            }
            if count == 0 {
                Err(EvalError::DivZero)
            } else {
                Ok(Value::Number(sum / count as f64))
            }
        }
        "COUNT" => {
            let mut count = 0usize;
            for arg in args {
                for v in eval_arg_values(sheets, active_sheet, arg)? {
                    if matches!(v, Value::Number(_)) {
                        count += 1;
                    }
                }
            }
            Ok(Value::Number(count as f64))
        }
        "COUNTA" => {
            let mut count = 0usize;
            for arg in args {
                for v in eval_arg_values(sheets, active_sheet, arg)? {
                    if !matches!(v, Value::Empty) {
                        count += 1;
                    }
                }
            }
            Ok(Value::Number(count as f64))
        }
        "MIN" => {
            let mut min_v: Option<f64> = None;
            for arg in args {
                for v in eval_arg_values(sheets, active_sheet, arg)? {
                    if let Value::Number(n) = v {
                        min_v = Some(min_v.map_or(n, |m| m.min(n)));
                    }
                }
            }
            Ok(Value::Number(min_v.unwrap_or(0.0)))
        }
        "MAX" => {
            let mut max_v: Option<f64> = None;
            for arg in args {
                for v in eval_arg_values(sheets, active_sheet, arg)? {
                    if let Value::Number(n) = v {
                        max_v = Some(max_v.map_or(n, |m| m.max(n)));
                    }
                }
            }
            Ok(Value::Number(max_v.unwrap_or(0.0)))
        }
        "COUNTIF" => {
            if args.len() != 2 {
                return Err(EvalError::Syntax);
            }
            let vals = eval_arg_values(sheets, active_sheet, &args[0])?;
            let crit = eval_expr(sheets, active_sheet, &args[1])?.as_text();
            let count = vals.iter().filter(|v| matches_criteria(v, &crit)).count();
            Ok(Value::Number(count as f64))
        }
        "SUMIF" => {
            if args.len() < 2 || args.len() > 3 {
                return Err(EvalError::Syntax);
            }
            let crit_vals = eval_arg_values(sheets, active_sheet, &args[0])?;
            let crit = eval_expr(sheets, active_sheet, &args[1])?.as_text();
            let sum_vals = if let Some(sum_arg) = args.get(2) {
                eval_arg_values(sheets, active_sheet, sum_arg)?
            } else {
                crit_vals.clone()
            };
            let mut sum = 0.0;
            for (idx, v) in crit_vals.iter().enumerate() {
                if matches_criteria(v, &crit)
                    && let Some(Value::Number(n)) = sum_vals.get(idx)
                {
                    sum += n;
                }
            }
            Ok(Value::Number(sum))
        }
        "COUNTIFS" => {
            if args.is_empty() || !args.len().is_multiple_of(2) {
                return Err(EvalError::Syntax);
            }
            let mut pairs = Vec::with_capacity(args.len() / 2);
            for chunk in args.as_chunks::<2>().0 {
                let vals = eval_arg_values(sheets, active_sheet, &chunk[0])?;
                let crit = eval_expr(sheets, active_sheet, &chunk[1])?.as_text();
                pairs.push((vals, crit));
            }
            let len = pairs.iter().map(|(v, _)| v.len()).min().unwrap_or(0);
            let mut count = 0usize;
            for idx in 0..len {
                if pairs
                    .iter()
                    .all(|(vals, crit)| matches_criteria(&vals[idx], crit))
                {
                    count += 1;
                }
            }
            Ok(Value::Number(count as f64))
        }
        "SUMIFS" => {
            if args.len() < 3 || !(args.len() - 1).is_multiple_of(2) {
                return Err(EvalError::Syntax);
            }
            let sum_vals = eval_arg_values(sheets, active_sheet, &args[0])?;
            let mut pairs = Vec::with_capacity((args.len() - 1) / 2);
            for chunk in args[1..].as_chunks::<2>().0 {
                let vals = eval_arg_values(sheets, active_sheet, &chunk[0])?;
                let crit = eval_expr(sheets, active_sheet, &chunk[1])?.as_text();
                pairs.push((vals, crit));
            }
            let mut sum = 0.0;
            for (idx, sv) in sum_vals.iter().enumerate() {
                if let Value::Number(n) = sv
                    && pairs.iter().all(|(vals, crit)| {
                        vals.get(idx).is_some_and(|v| matches_criteria(v, crit))
                    })
                {
                    sum += n;
                }
            }
            Ok(Value::Number(sum))
        }
        "IF" => {
            if args.len() < 2 || args.len() > 3 {
                return Err(EvalError::Syntax);
            }
            let cond = eval_expr(sheets, active_sheet, &args[0])?.as_bool();
            if cond {
                eval_expr(sheets, active_sheet, &args[1])
            } else if let Some(else_arg) = args.get(2) {
                eval_expr(sheets, active_sheet, else_arg)
            } else {
                Ok(Value::Bool(false))
            }
        }
        "IFERROR" => {
            if args.len() != 2 {
                return Err(EvalError::Syntax);
            }
            match eval_expr(sheets, active_sheet, &args[0]) {
                Ok(v) => Ok(v),
                Err(EvalError::Pending) => Err(EvalError::Pending),
                Err(_) => eval_expr(sheets, active_sheet, &args[1]),
            }
        }
        "ROUND" => {
            if args.is_empty() || args.len() > 2 {
                return Err(EvalError::Syntax);
            }
            let n = eval_expr(sheets, active_sheet, &args[0])?
                .as_f64()
                .unwrap_or(0.0);
            let digits = if let Some(d) = args.get(1) {
                eval_expr(sheets, active_sheet, d)?.as_f64().unwrap_or(0.0) as i32
            } else {
                0
            };
            let factor = 10f64.powi(digits);
            Ok(Value::Number((n * factor).round() / factor))
        }
        "ABS" => {
            if args.len() != 1 {
                return Err(EvalError::Syntax);
            }
            let n = eval_expr(sheets, active_sheet, &args[0])?
                .as_f64()
                .unwrap_or(0.0);
            Ok(Value::Number(n.abs()))
        }
        "AND" => {
            let mut all_true = true;
            for arg in args {
                if !eval_expr(sheets, active_sheet, arg)?.as_bool() {
                    all_true = false;
                    break;
                }
            }
            Ok(Value::Bool(all_true))
        }
        "OR" => {
            let mut any_true = false;
            for arg in args {
                if eval_expr(sheets, active_sheet, arg)?.as_bool() {
                    any_true = true;
                    break;
                }
            }
            Ok(Value::Bool(any_true))
        }
        "LEN" => {
            if args.len() != 1 {
                return Err(EvalError::Syntax);
            }
            let s = eval_expr(sheets, active_sheet, &args[0])?.as_text();
            Ok(Value::Number(s.chars().count() as f64))
        }
        "CONCAT" | "CONCATENATE" => {
            let mut out = String::new();
            for arg in args {
                for v in eval_arg_values(sheets, active_sheet, arg)? {
                    out.push_str(&v.as_text());
                }
            }
            Ok(Value::Text(out))
        }
        _ => Err(EvalError::Unsupported),
    }
}

/// Evaluates `=...` formula cells in-place across all sheets using multi-pass resolution.
/// Unsupported formulas are left untouched as `=...` strings.
pub fn evaluate_workbook(sheets: &mut [SheetData]) {
    let has_formula = sheets
        .iter()
        .any(|s| s.rows.iter().any(|r| r.iter().any(|c| c.starts_with('='))));
    if !has_formula {
        return;
    }

    for _pass in 0..MAX_PASSES {
        let mut updates: Vec<(usize, usize, usize, String)> = Vec::new();
        for (s_idx, sheet) in sheets.iter().enumerate() {
            for (r_idx, row) in sheet.rows.iter().enumerate() {
                for (c_idx, cell) in row.iter().enumerate() {
                    if let Some(formula_body) = cell.strip_prefix('=') {
                        let Ok(tokens) = tokenize(formula_body) else {
                            continue;
                        };
                        let mut parser = Parser { tokens, pos: 0 };
                        let Ok(expr) = parser.parse_expr() else {
                            continue;
                        };
                        if parser.pos != parser.tokens.len() {
                            continue;
                        }
                        match eval_expr(sheets, s_idx, &expr) {
                            Ok(val) => {
                                updates.push((s_idx, r_idx, c_idx, val.as_text()));
                            }
                            Err(EvalError::DivZero) => {
                                updates.push((s_idx, r_idx, c_idx, "#DIV/0!".to_string()));
                            }
                            Err(
                                EvalError::Pending | EvalError::Unsupported | EvalError::Syntax,
                            ) => {}
                        }
                    }
                }
            }
        }
        if updates.is_empty() {
            break;
        }
        for (s_idx, r_idx, c_idx, new_val) in updates {
            sheets[s_idx].rows[r_idx][c_idx] = new_val;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet(name: &str, rows: Vec<Vec<&str>>) -> SheetData {
        SheetData {
            name: name.to_string(),
            headers: Vec::new(),
            rows: rows
                .into_iter()
                .map(|r| r.into_iter().map(String::from).collect())
                .collect(),
            merged_cells: Vec::new(),
            formulas: std::collections::HashMap::new(),
        }
    }

    #[test]
    fn test_cross_sheet_countif_sumif_countifs() {
        let mut sheets = vec![
            sheet(
                "Overview",
                vec![vec![
                    "=COUNTIF('Tasks (Chi tiết)'!D2:D1000,\"Người A\")",
                    "=SUMIF('Tasks (Chi tiết)'!D2:D1000,\"Người A\",'Tasks (Chi tiết)'!E2:E1000)",
                    "=COUNTIFS('Tasks (Chi tiết)'!D2:D1000,\"Người A\",'Tasks (Chi tiết)'!F2:F1000,\"Done\")",
                ]],
            ),
            sheet(
                "Tasks (Chi tiết)",
                vec![
                    vec!["ID", "Name", "Phase", "Owner", "Hours", "Status"],
                    vec!["1", "T1", "M1", "Người A", "4", "Done"],
                    vec!["2", "T2", "M1", "Người B", "2", "Todo"],
                    vec!["3", "T3", "M2", "Người A", "6", "In Progress"],
                ],
            ),
        ];
        evaluate_workbook(&mut sheets);
        assert_eq!(sheets[0].rows[0], vec!["2", "10", "1"]);
    }

    #[test]
    fn test_multi_pass_and_div_zero_and_fallback() {
        let mut sheets = vec![sheet(
            "S1",
            vec![
                vec!["10", "5", "=A1+B1", "=C1/A1"],
                vec!["=VLOOKUP(A1,B1:C1,2,0)", "=A1/0", "=IFERROR(A1/0,0)"],
            ],
        )];
        evaluate_workbook(&mut sheets);
        assert_eq!(sheets[0].rows[0], vec!["10", "5", "15", "1.5"]);
        assert_eq!(sheets[0].rows[1][0], "=VLOOKUP(A1,B1:C1,2,0)");
        assert_eq!(sheets[0].rows[1][1], "#DIV/0!");
        assert_eq!(sheets[0].rows[1][2], "0");
    }

    #[test]
    fn test_circular_reference_terminates() {
        let mut sheets = vec![sheet("S1", vec![vec!["=B1", "=A1"]])];
        evaluate_workbook(&mut sheets);
        assert_eq!(sheets[0].rows[0], vec!["=B1", "=A1"]);
    }

    #[test]
    fn test_criteria_operators() {
        let mut sheets = vec![sheet(
            "S1",
            vec![
                vec!["1", "Done"],
                vec!["0", "Todo"],
                vec!["5", "Done"],
                vec!["=COUNTIF(A1:A3,\">0\")", "=COUNTIF(B1:B3,\"<>Done\")"],
            ],
        )];
        evaluate_workbook(&mut sheets);
        assert_eq!(sheets[0].rows[3], vec!["2", "1"]);
    }

    #[test]
    fn test_comparison_literal_and_trailing_tokens_and_long_ident() {
        let mut sheets = vec![sheet(
            "S1",
            vec![
                vec!["10", "=IF(A1=\">5\",1,0)", "=A1+1 B1"],
                vec!["=ANNUALBUDGETSUMMARY2026", "=A1=\"*\"", ""],
            ],
        )];
        evaluate_workbook(&mut sheets);
        assert_eq!(sheets[0].rows[0][1], "0");
        assert_eq!(sheets[0].rows[0][2], "=A1+1 B1");
        assert_eq!(sheets[0].rows[1][0], "=ANNUALBUDGETSUMMARY2026");
        assert_eq!(sheets[0].rows[1][1], "FALSE");
    }
}

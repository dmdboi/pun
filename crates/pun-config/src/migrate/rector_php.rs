//! Static reader for the common `rector.php` builder chain. It never runs PHP: the literal values of
//! `RectorConfig::configure()->withPaths([...])` and friends are evaluated here and turned into what
//! `pun migrate`'s PHP oracle prints, then the same [`super::rector`] mapping and composition code runs.

use super::rector::{self, Configured, RectorConfig};
use crate::PhpVersion;
use anyhow::{Result, anyhow, bail};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Ident(String),
    Var(String),
    Str(String),
    Int(i64),
    Float(f64),
    Arrow,
    DoubleColon,
    FatArrow,
    Dot,
    Comma,
    Semi,
    Colon,
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    Minus,
    Equals,
    Eof,
}

#[derive(Debug, Clone)]
struct Token {
    tok: Tok,
    line: usize,
}

fn is_ident_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_' || b >= 0x80
}

fn is_ident_continue(b: u8) -> bool {
    is_ident_start(b) || b.is_ascii_digit()
}

fn lex(src: &str) -> Result<Vec<Token>> {
    let bytes = src.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    let mut line = 1;
    if bytes.starts_with(b"\xEF\xBB\xBF") {
        i = 3;
    }
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\n' {
            line += 1;
            i += 1;
            continue;
        }
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if bytes[i..].starts_with(b"<?php") {
            i += 5;
            continue;
        }
        if bytes[i..].starts_with(b"<?") {
            return Err(anyhow!(
                "line {line}: short PHP open tags can't be evaluated statically"
            ));
        }
        if bytes[i..].starts_with(b"?>") {
            i += 2;
            continue;
        }
        if bytes[i..].starts_with(b"//") || (b == b'#' && !bytes[i..].starts_with(b"#[")) {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if bytes[i..].starts_with(b"/*") {
            let start_line = line;
            i += 2;
            while i + 1 < bytes.len() && !bytes[i..].starts_with(b"*/") {
                if bytes[i] == b'\n' {
                    line += 1;
                }
                i += 1;
            }
            if i + 1 >= bytes.len() {
                return Err(anyhow!("line {start_line}: unterminated comment"));
            }
            i += 2;
            continue;
        }
        if b == b'\'' || b == b'"' {
            let quote = b;
            let start_line = line;
            i += 1;
            let mut text = Vec::new();
            let mut closed = false;
            while i < bytes.len() {
                let c = bytes[i];
                if c == quote {
                    i += 1;
                    closed = true;
                    break;
                }
                if c == b'\\' {
                    i += 1;
                    if i >= bytes.len() {
                        return Err(anyhow!("line {start_line}: unterminated string literal"));
                    }
                    let e = bytes[i];
                    if e == quote || e == b'\\' {
                        text.push(e);
                        i += 1;
                    } else if quote == b'"' {
                        match e {
                            b'n' => {
                                text.push(b'\n');
                                i += 1;
                            }
                            b't' => {
                                text.push(b'\t');
                                i += 1;
                            }
                            b'r' => {
                                text.push(b'\r');
                                i += 1;
                            }
                            b'$' => {
                                text.push(b'$');
                                i += 1;
                            }
                            b'"' => {
                                text.push(b'"');
                                i += 1;
                            }
                            _ => {
                                text.push(b'\\');
                                text.push(e);
                                i += 1;
                            }
                        }
                    } else {
                        text.push(b'\\');
                        text.push(e);
                        i += 1;
                    }
                    continue;
                }
                if quote == b'"' && c == b'$' {
                    return Err(anyhow!(
                        "line {line}: interpolated strings can't be evaluated statically"
                    ));
                }
                if c == b'\n' {
                    line += 1;
                }
                text.push(c);
                i += 1;
            }
            if !closed {
                return Err(anyhow!("line {start_line}: unterminated string literal"));
            }
            let text = String::from_utf8(text)
                .map_err(|_| anyhow!("line {start_line}: invalid UTF-8 in string literal"))?;
            out.push(Token {
                tok: Tok::Str(text),
                line: start_line,
            });
            continue;
        }
        if b.is_ascii_digit() {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'_') {
                i += 1;
            }
            if i < bytes.len()
                && bytes[i] == b'.'
                && i + 1 < bytes.len()
                && bytes[i + 1].is_ascii_digit()
            {
                i += 1;
                while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'_') {
                    i += 1;
                }
                let raw: String = src[start..i].chars().filter(|c| *c != '_').collect();
                let n: f64 = raw
                    .parse()
                    .map_err(|_| anyhow!("line {line}: invalid number `{raw}`"))?;
                out.push(Token {
                    tok: Tok::Float(n),
                    line,
                });
            } else {
                let raw: String = src[start..i].chars().filter(|c| *c != '_').collect();
                let n: i64 = raw
                    .parse()
                    .map_err(|_| anyhow!("line {line}: invalid integer `{raw}`"))?;
                out.push(Token {
                    tok: Tok::Int(n),
                    line,
                });
            }
            continue;
        }
        if b == b'\\' && i + 1 < bytes.len() && is_ident_start(bytes[i + 1]) || is_ident_start(b) {
            let start = i;
            if b == b'\\' {
                i += 1;
            }
            loop {
                while i < bytes.len() && is_ident_continue(bytes[i]) {
                    i += 1;
                }
                if i + 1 < bytes.len() && bytes[i] == b'\\' && is_ident_start(bytes[i + 1]) {
                    i += 1;
                    continue;
                }
                break;
            }
            out.push(Token {
                tok: Tok::Ident(src[start..i].to_string()),
                line,
            });
            continue;
        }
        if b == b'$' {
            let start = i;
            i += 1;
            while i < bytes.len() && is_ident_continue(bytes[i]) {
                i += 1;
            }
            out.push(Token {
                tok: Tok::Var(src[start..i].to_string()),
                line,
            });
            continue;
        }
        let (tok, len) = if bytes[i..].starts_with(b"->") {
            (Tok::Arrow, 2)
        } else if bytes[i..].starts_with(b"::") {
            (Tok::DoubleColon, 2)
        } else if bytes[i..].starts_with(b"=>") {
            (Tok::FatArrow, 2)
        } else {
            let tok = match b {
                b'.' => Tok::Dot,
                b',' => Tok::Comma,
                b';' => Tok::Semi,
                b':' => Tok::Colon,
                b'(' => Tok::LParen,
                b')' => Tok::RParen,
                b'[' => Tok::LBracket,
                b']' => Tok::RBracket,
                b'{' => Tok::LBrace,
                b'}' => Tok::RBrace,
                b'-' => Tok::Minus,
                b'=' => Tok::Equals,
                _ => {
                    return Err(anyhow!(
                        "line {line}: unexpected character `{}` in rector.php",
                        char::from(b)
                    ));
                }
            };
            (tok, 1)
        };
        out.push(Token { tok, line });
        i += len;
    }
    out.push(Token {
        tok: Tok::Eof,
        line,
    });
    Ok(out)
}

#[derive(Debug, Clone)]
struct Arg {
    name: Option<String>,
    value: Expr,
}

#[derive(Debug, Clone)]
struct Expr {
    kind: ExprKind,
    line: usize,
}

#[derive(Debug, Clone)]
enum ExprKind {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    Name(String),
    Array(Vec<(Option<Expr>, Expr)>),
    ClassConst {
        class: String,
        constant: String,
    },
    StaticCall {
        class: String,
        method: String,
        args: Vec<Arg>,
    },
    MethodCall {
        target: Box<Expr>,
        method: String,
        args: Vec<Arg>,
    },
    FunctionCall {
        name: String,
        args: Vec<Arg>,
    },
    Concat(Box<Expr>, Box<Expr>),
}

#[derive(Debug, Clone)]
enum Val {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    Class(String),
    Sets(Vec<String>),
    Array(Vec<(Option<Val>, Val)>),
}

enum Close {
    Paren,
    Bracket,
}

impl Close {
    fn matches(&self, tok: &Tok) -> bool {
        matches!(
            (self, tok),
            (Close::Paren, Tok::RParen) | (Close::Bracket, Tok::RBracket)
        )
    }
}

struct Parser<'a> {
    root: &'a Path,
    path: &'a Path,
    tokens: Vec<Token>,
    pos: usize,
    uses: HashMap<String, String>,
    paths: Vec<String>,
    sets: Vec<String>,
    rules: Vec<String>,
    configured: BTreeMap<String, Configured>,
    skip_rules: Map<String, Value>,
    skip_paths: Vec<String>,
    php_sets: Option<Option<(u32, u32)>>,
    settings: Vec<String>,
    import_names: bool,
    import_docblock_names: bool,
    remove_unused_imports: bool,
    treat_classes_as_final: Option<bool>,
    php_version: Option<i64>,
    file_extensions: Option<Vec<String>>,
    indent_char: String,
    indent_size: i64,
    fluent_new_line: Option<bool>,
    type_guarded_classes: Vec<String>,
}

pub fn read_rector_php(root: &Path, path: &Path, text: &str) -> Result<RectorConfig> {
    let tokens = lex(text)?;
    let mut p = Parser {
        root,
        path,
        tokens,
        pos: 0,
        uses: HashMap::new(),
        paths: Vec::new(),
        sets: Vec::new(),
        rules: Vec::new(),
        configured: BTreeMap::new(),
        skip_rules: Map::new(),
        skip_paths: Vec::new(),
        php_sets: None,
        settings: Vec::new(),
        import_names: false,
        import_docblock_names: false,
        remove_unused_imports: false,
        treat_classes_as_final: None,
        php_version: None,
        file_extensions: None,
        indent_char: " ".to_string(),
        indent_size: 4,
        fluent_new_line: None,
        type_guarded_classes: Vec::new(),
    };
    let expr = p.parse_program()?;
    p.apply_config(expr)?;
    p.finish()
}

impl Parser<'_> {
    fn peek(&self) -> &Tok {
        &self.tokens[self.pos].tok
    }

    fn peek_at(&self, off: usize) -> &Tok {
        let i = (self.pos + off).min(self.tokens.len() - 1);
        &self.tokens[i].tok
    }

    fn line(&self) -> usize {
        self.tokens[self.pos].line
    }

    fn bump(&mut self) -> (Tok, usize) {
        let token = self.tokens[self.pos].clone();
        self.pos += 1;
        (token.tok, token.line)
    }

    fn at_ident(&self, name: &str) -> bool {
        matches!(self.peek(), Tok::Ident(s) if s.eq_ignore_ascii_case(name))
    }

    fn eat(&mut self, tok: &Tok) -> bool {
        if self.peek() == tok {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn parse_program(&mut self) -> Result<Expr> {
        let mut ret = None;
        loop {
            if matches!(self.peek(), Tok::Eof) {
                break;
            }
            if self.eat(&Tok::Semi) {
                continue;
            }
            let (tok, line) = self.bump();
            match tok {
                Tok::Ident(kw) if kw.eq_ignore_ascii_case("declare") => {
                    if !self.eat(&Tok::LParen) {
                        bail!("line {line}: malformed `declare` statement");
                    }
                    let mut depth = 1usize;
                    while depth > 0 {
                        match self.bump().0 {
                            Tok::LParen => depth += 1,
                            Tok::RParen => depth -= 1,
                            Tok::Eof => bail!("line {line}: unterminated `declare` statement"),
                            _ => {}
                        }
                    }
                    if !self.eat(&Tok::Semi) {
                        bail!("line {line}: expected `;` after `declare`");
                    }
                }
                Tok::Ident(kw) if kw.eq_ignore_ascii_case("use") => self.parse_use(line)?,
                Tok::Ident(kw) if kw.eq_ignore_ascii_case("return") => {
                    if ret.is_some() {
                        bail!("line {line}: rector.php has more than one `return`");
                    }
                    let expr = self.parse_expr()?;
                    if !self.eat(&Tok::Semi) && !matches!(self.peek(), Tok::Eof) {
                        bail!(
                            "line {}: expected `;` after the returned RectorConfig",
                            self.line()
                        );
                    }
                    ret = Some(expr);
                }
                Tok::Ident(kw)
                    if ["require", "require_once", "include", "include_once"]
                        .iter()
                        .any(|k| kw.eq_ignore_ascii_case(k)) =>
                {
                    bail!("line {line}: `{kw}` in rector.php can't be evaluated statically");
                }
                Tok::Ident(kw)
                    if [
                        "if", "else", "elseif", "foreach", "for", "while", "switch", "match",
                        "try", "function", "class",
                    ]
                    .iter()
                    .any(|k| kw.eq_ignore_ascii_case(k)) =>
                {
                    bail!(
                        "line {line}: `{kw}` in rector.php can't be evaluated statically; keep the config a single `return RectorConfig::configure()->...;` chain"
                    );
                }
                Tok::Var(name) => {
                    bail!(
                        "line {line}: PHP variable `{name}` can't be evaluated statically; use literal builder calls"
                    );
                }
                other => {
                    bail!(
                        "line {line}: unexpected `{}` in rector.php; only `use`/`declare` and a single `return RectorConfig::configure()->...;` chain are supported",
                        token_name(&other)
                    );
                }
            }
            if ret.is_some() && !matches!(self.peek(), Tok::Eof) && !self.eat(&Tok::Semi) {
                bail!(
                    "line {}: statements after the returned RectorConfig can't be evaluated statically",
                    self.line()
                );
            }
        }
        ret.ok_or_else(|| anyhow!("rector.php must return RectorConfig::configure()->..."))
    }

    fn parse_use(&mut self, line: usize) -> Result<()> {
        if matches!(self.peek(), Tok::Ident(s) if s.eq_ignore_ascii_case("function") || s.eq_ignore_ascii_case("const"))
        {
            bail!("line {line}: `use function` and `use const` aren't supported in rector.php");
        }
        loop {
            let (tok, _) = self.bump();
            let Tok::Ident(name) = tok else {
                bail!("line {line}: expected a class name after `use`");
            };
            let target = name.trim_start_matches('\\').to_string();
            let alias = if self.at_ident("as") {
                self.bump();
                let (tok, _) = self.bump();
                let Tok::Ident(alias) = tok else {
                    bail!("line {line}: expected an alias after `as`");
                };
                alias
            } else {
                target.rsplit('\\').next().unwrap().to_string()
            };
            self.uses.insert(alias.to_ascii_lowercase(), target);
            if self.eat(&Tok::Comma) {
                continue;
            }
            if !self.eat(&Tok::Semi) {
                bail!("line {line}: expected `;` after `use`");
            }
            return Ok(());
        }
    }

    fn parse_expr(&mut self) -> Result<Expr> {
        self.parse_concat()
    }

    fn parse_concat(&mut self) -> Result<Expr> {
        let mut left = self.parse_postfix()?;
        while self.peek() == &Tok::Dot {
            let line = self.line();
            self.bump();
            let right = self.parse_postfix()?;
            left = Expr {
                kind: ExprKind::Concat(Box::new(left), Box::new(right)),
                line,
            };
        }
        Ok(left)
    }

    fn parse_postfix(&mut self) -> Result<Expr> {
        let mut expr = self.parse_primary()?;
        loop {
            match self.peek() {
                Tok::DoubleColon => {
                    let line = self.line();
                    self.bump();
                    let (tok, _) = self.bump();
                    let Tok::Ident(member) = tok else {
                        bail!("line {line}: expected a class constant or method after `::`");
                    };
                    let ExprKind::Name(class) = expr.kind else {
                        bail!(
                            "line {line}: only named class constants and static calls can be evaluated statically"
                        );
                    };
                    if matches!(self.peek(), Tok::LParen) {
                        self.bump();
                        let args = self.parse_args()?;
                        expr = Expr {
                            kind: ExprKind::StaticCall {
                                class,
                                method: member,
                                args,
                            },
                            line,
                        };
                    } else {
                        expr = Expr {
                            kind: ExprKind::ClassConst {
                                class,
                                constant: member,
                            },
                            line,
                        };
                    }
                }
                Tok::Arrow => {
                    let line = self.line();
                    self.bump();
                    let (tok, _) = self.bump();
                    let Tok::Ident(method) = tok else {
                        bail!("line {line}: expected a method name after `->`");
                    };
                    if !self.eat(&Tok::LParen) {
                        bail!("line {line}: expected `(` after `->{method}`");
                    }
                    let args = self.parse_args()?;
                    expr = Expr {
                        kind: ExprKind::MethodCall {
                            target: Box::new(expr),
                            method,
                            args,
                        },
                        line,
                    };
                }
                _ => break,
            }
        }
        Ok(expr)
    }

    fn parse_primary(&mut self) -> Result<Expr> {
        let (tok, line) = self.bump();
        match tok {
            Tok::Str(s) => Ok(Expr {
                kind: ExprKind::Str(s),
                line,
            }),
            Tok::Int(n) => Ok(Expr {
                kind: ExprKind::Int(n),
                line,
            }),
            Tok::Float(n) => Ok(Expr {
                kind: ExprKind::Float(n),
                line,
            }),
            Tok::Minus => {
                let (tok, l) = self.bump();
                match tok {
                    Tok::Int(n) => Ok(Expr {
                        kind: ExprKind::Int(-n),
                        line,
                    }),
                    Tok::Float(n) => Ok(Expr {
                        kind: ExprKind::Float(-n),
                        line,
                    }),
                    _ => bail!("line {l}: expected a number after `-`"),
                }
            }
            Tok::LParen => {
                let e = self.parse_expr()?;
                if !self.eat(&Tok::RParen) {
                    bail!("line {line}: expected `)`");
                }
                Ok(e)
            }
            Tok::LBracket => {
                let items = self.parse_array_items(Close::Bracket)?;
                Ok(Expr {
                    kind: ExprKind::Array(items),
                    line,
                })
            }
            Tok::Ident(name) => {
                if name.eq_ignore_ascii_case("true") {
                    return Ok(Expr {
                        kind: ExprKind::Bool(true),
                        line,
                    });
                }
                if name.eq_ignore_ascii_case("false") {
                    return Ok(Expr {
                        kind: ExprKind::Bool(false),
                        line,
                    });
                }
                if name.eq_ignore_ascii_case("null") {
                    return Ok(Expr {
                        kind: ExprKind::Null,
                        line,
                    });
                }
                if name.eq_ignore_ascii_case("array") && matches!(self.peek(), Tok::LParen) {
                    self.bump();
                    let items = self.parse_array_items(Close::Paren)?;
                    return Ok(Expr {
                        kind: ExprKind::Array(items),
                        line,
                    });
                }
                if ["fn", "function", "static", "new", "match", "isset", "empty"]
                    .iter()
                    .any(|k| name.eq_ignore_ascii_case(k))
                {
                    bail!("line {line}: `{name}` in rector.php can't be evaluated statically");
                }
                if matches!(self.peek(), Tok::LParen) {
                    self.bump();
                    let args = self.parse_args()?;
                    Ok(Expr {
                        kind: ExprKind::FunctionCall { name, args },
                        line,
                    })
                } else {
                    Ok(Expr {
                        kind: ExprKind::Name(name),
                        line,
                    })
                }
            }
            Tok::Var(name) => {
                bail!("line {line}: PHP variable `{name}` can't be evaluated statically")
            }
            other => bail!(
                "line {line}: unexpected `{}` in rector.php",
                token_name(&other)
            ),
        }
    }

    fn parse_array_items(&mut self, close: Close) -> Result<Vec<(Option<Expr>, Expr)>> {
        let mut items = Vec::new();
        if close.matches(self.peek()) {
            self.bump();
            return Ok(items);
        }
        loop {
            let first = self.parse_expr()?;
            let item = if self.eat(&Tok::FatArrow) {
                let value = self.parse_expr()?;
                (Some(first), value)
            } else {
                (None, first)
            };
            items.push(item);
            if self.eat(&Tok::Comma) {
                if close.matches(self.peek()) {
                    self.bump();
                    return Ok(items);
                }
                continue;
            }
            if close.matches(self.peek()) {
                self.bump();
                return Ok(items);
            }
            bail!("line {}: expected `,` or the end of the array", self.line());
        }
    }

    fn parse_args(&mut self) -> Result<Vec<Arg>> {
        let mut args = Vec::new();
        if self.eat(&Tok::RParen) {
            return Ok(args);
        }
        loop {
            let name =
                if matches!(self.peek(), Tok::Ident(_)) && matches!(self.peek_at(1), Tok::Colon) {
                    let name = match self.peek() {
                        Tok::Ident(n) => n.clone(),
                        _ => unreachable!(),
                    };
                    self.bump();
                    self.bump();
                    Some(name)
                } else {
                    None
                };
            let value = self.parse_expr()?;
            args.push(Arg { name, value });
            if self.eat(&Tok::Comma) {
                if self.eat(&Tok::RParen) {
                    return Ok(args);
                }
                continue;
            }
            if self.eat(&Tok::RParen) {
                return Ok(args);
            }
            bail!(
                "line {}: expected `,` or `)` in method arguments",
                self.line()
            );
        }
    }

    fn resolve_class(&self, name: &str) -> String {
        let raw = name.trim_start_matches('\\');
        if name.starts_with('\\') {
            return raw.to_string();
        }
        let (first, rest) = raw.split_once('\\').map_or((raw, ""), |(a, b)| (a, b));
        if let Some(target) = self.uses.get(&first.to_ascii_lowercase()) {
            if rest.is_empty() {
                target.clone()
            } else {
                format!("{target}\\{rest}")
            }
        } else {
            raw.to_string()
        }
    }

    fn eval(&self, expr: &Expr) -> Result<Val> {
        let line = expr.line;
        match &expr.kind {
            ExprKind::Null => Ok(Val::Null),
            ExprKind::Bool(b) => Ok(Val::Bool(*b)),
            ExprKind::Int(n) => Ok(Val::Int(*n)),
            ExprKind::Float(n) => Ok(Val::Float(*n)),
            ExprKind::Str(s) => Ok(Val::Str(s.clone())),
            ExprKind::Name(name) => match name.as_str() {
                "__DIR__" => {
                    let dir = self.path.parent().unwrap_or(self.root);
                    Ok(Val::Str(dir.display().to_string()))
                }
                "__FILE__" => Ok(Val::Str(self.path.display().to_string())),
                _ => bail!("line {line}: `{name}` can't be evaluated statically"),
            },
            ExprKind::Concat(left, right) => {
                let a = self.eval_string(left)?;
                let b = self.eval_string(right)?;
                Ok(Val::Str(format!("{a}{b}")))
            }
            ExprKind::Array(items) => {
                let mut out = Vec::new();
                for (k, v) in items {
                    let key = match k {
                        Some(k) => Some(self.eval(k)?),
                        None => None,
                    };
                    let value = self.eval(v)?;
                    out.push((key, value));
                }
                Ok(Val::Array(out))
            }
            ExprKind::ClassConst { class, constant } => {
                let class = self.resolve_class(class);
                if constant == "class" {
                    return Ok(Val::Class(class));
                }
                if class == "Rector\\ValueObject\\PhpVersion"
                    && let Some(id) = php_version_constant(constant)
                {
                    return Ok(Val::Int(id));
                }
                let sets = set_constant(&class, constant, line)?;
                Ok(Val::Sets(sets))
            }
            ExprKind::StaticCall { method, .. } => {
                bail!(
                    "line {line}: static method call `::{method}()` can't be evaluated statically here"
                );
            }
            ExprKind::MethodCall { method, .. } => {
                bail!("line {line}: method call `->{method}()` can't be evaluated statically here");
            }
            ExprKind::FunctionCall { name, args } => {
                if name.eq_ignore_ascii_case("dirname") && args.len() == 1 && args[0].name.is_none()
                {
                    let value = self.eval_string(&args[0].value)?;
                    let parent = Path::new(&value)
                        .parent()
                        .map(|p| {
                            let s = p.display().to_string();
                            if s.is_empty() { ".".into() } else { s }
                        })
                        .unwrap_or_else(|| ".".into());
                    return Ok(Val::Str(parent));
                }
                bail!("line {line}: function call `{name}()` can't be evaluated statically")
            }
        }
    }

    fn eval_string(&self, expr: &Expr) -> Result<String> {
        match self.eval(expr)? {
            Val::Str(s) | Val::Class(s) => Ok(s),
            _ => bail!("line {}: expected a string value", expr.line),
        }
    }

    fn eval_bool(&self, expr: &Expr, method: &str, arg: &str) -> Result<bool> {
        match self.eval(expr)? {
            Val::Bool(b) => Ok(b),
            _ => bail!(
                "line {}: `->{method}()` argument `{arg}` must be a boolean",
                expr.line
            ),
        }
    }

    fn eval_int(&self, expr: &Expr, method: &str, arg: &str) -> Result<i64> {
        match self.eval(expr)? {
            Val::Int(n) => Ok(n),
            _ => bail!(
                "line {}: `->{method}()` argument `{arg}` must be an integer",
                expr.line
            ),
        }
    }

    fn eval_string_list(&self, expr: &Expr, method: &str, arg: &str) -> Result<Vec<String>> {
        let Val::Array(items) = self.eval(expr)? else {
            bail!(
                "line {}: `->{method}()` argument `{arg}` must be an array",
                expr.line
            );
        };
        let mut out = Vec::new();
        for (k, v) in items {
            if k.is_some() {
                bail!(
                    "line {}: `->{method}()` argument `{arg}` must be a list",
                    expr.line
                );
            }
            match v {
                Val::Str(s) | Val::Class(s) => out.push(s),
                _ => bail!(
                    "line {}: `->{method}()` argument `{arg}` must hold strings",
                    expr.line
                ),
            }
        }
        Ok(out)
    }

    fn eval_class_arg(&self, expr: &Expr, method: &str, arg: &str) -> Result<String> {
        match self.eval(expr)? {
            Val::Class(s) | Val::Str(s) => Ok(s),
            _ => bail!(
                "line {}: `->{method}()` argument `{arg}` must be a class name",
                expr.line
            ),
        }
    }

    fn apply_config(&mut self, expr: Expr) -> Result<()> {
        let mut chain = Vec::new();
        let mut cur = expr;
        loop {
            let Expr { kind, line } = cur;
            match kind {
                ExprKind::MethodCall {
                    target,
                    method,
                    args,
                } => {
                    chain.push((method, args, line));
                    cur = *target;
                }
                ExprKind::StaticCall {
                    class,
                    method,
                    args,
                } => {
                    let resolved = self.resolve_class(&class);
                    if resolved != "Rector\\Config\\RectorConfig" || method != "configure" {
                        bail!(
                            "line {line}: rector.php must start from `RectorConfig::configure()`; found `{resolved}::{method}()`"
                        );
                    }
                    if !args.is_empty() {
                        bail!("line {line}: `RectorConfig::configure()` takes no arguments");
                    }
                    break;
                }
                _ => bail!("line {line}: rector.php must return `RectorConfig::configure()->...;`"),
            }
        }
        chain.reverse();
        for (method, args, line) in chain {
            self.apply_method(&method, args, line)?;
        }
        Ok(())
    }

    fn apply_method(&mut self, method: &str, args: Vec<Arg>, line: usize) -> Result<()> {
        match method {
            "withPaths" => {
                let m = bind_args(method, args, &["paths"], line)?;
                let e = need(&m, "paths", method, line)?;
                let list = self.eval_string_list(e, method, "paths")?;
                self.paths = list.into_iter().map(|s| clean_path(&s)).collect();
            }
            "withSkip" => {
                let m = bind_args(method, args, &["skip"], line)?;
                let e = need(&m, "skip", method, line)?;
                let v = self.eval(e)?;
                self.add_skip(v, line)?;
            }
            "withSkipPath" => {
                let m = bind_args(method, args, &["skipPath"], line)?;
                let e = need(&m, "skipPath", method, line)?;
                let path = clean_path(&self.eval_string(e)?);
                self.skip_paths.push(path);
            }
            "withPreparedSets" => {
                const PARAMS: [&str; 19] = [
                    "deadCode",
                    "codeQuality",
                    "codingStyle",
                    "typeDeclarations",
                    "typeDeclarationDocblocks",
                    "privatization",
                    "naming",
                    "namedArgs",
                    "instanceOf",
                    "if",
                    "earlyReturn",
                    "carbon",
                    "rectorPreset",
                    "phpunitCodeQuality",
                    "phpunitNarrowAsserts",
                    "phpunitMockToStub",
                    "doctrineCodeQuality",
                    "symfonyCodeQuality",
                    "symfonyConfigs",
                ];
                let m = bind_args(method, args, &PARAMS, line)?;
                let mut flags = BTreeMap::new();
                for p in PARAMS {
                    let value = match m.get(p) {
                        Some(e) => self.eval_bool(e, method, p)?,
                        None => false,
                    };
                    flags.insert(p, value);
                }
                for (p, set) in [
                    ("deadCode", "rector/dead-code"),
                    ("codeQuality", "rector/code-quality"),
                    ("codingStyle", "rector/coding-style"),
                    ("typeDeclarations", "rector/type-declaration"),
                    (
                        "typeDeclarationDocblocks",
                        "rector/type-declaration-docblocks",
                    ),
                    ("privatization", "rector/privatization"),
                    ("namedArgs", "rector/named-args"),
                    ("carbon", "rector/datetime-to-carbon"),
                    ("rectorPreset", "rector/rector-preset"),
                    ("phpunitCodeQuality", "rector-phpunit/phpunit-code-quality"),
                    (
                        "phpunitNarrowAsserts",
                        "rector-phpunit/phpunit-narrow-asserts",
                    ),
                    ("phpunitMockToStub", "rector-phpunit/phpunit-mock-to-stub"),
                ] {
                    if flags[p] {
                        self.sets.push(set.to_string());
                    }
                }
                for p in ["naming", "instanceOf", "if", "earlyReturn"] {
                    if flags[p] {
                        // Rector 2.9 deprecated these prepared-set arguments: they add no set. Accepted so a
                        // config that still passes them loads exactly as Rector loads it.
                    }
                }
                for (p, why) in [
                    ("doctrineCodeQuality", "Pun has no Doctrine Rector set"),
                    ("symfonyCodeQuality", "Pun has no Symfony Rector set"),
                    ("symfonyConfigs", "Pun has no Symfony Rector set"),
                ] {
                    if flags[p] {
                        bail!(
                            "line {line}: `->withPreparedSets({p}: true)` can't be represented in Pun: {why}"
                        );
                    }
                }
            }
            "withSets" => {
                let m = bind_args(method, args, &["sets"], line)?;
                let e = need(&m, "sets", method, line)?;
                let Val::Array(items) = self.eval(e)? else {
                    bail!("line {}: `->withSets()` expects an array", e.line);
                };
                for (k, v) in items {
                    if k.is_some() {
                        bail!("line {line}: `->withSets()` expects a list of sets");
                    }
                    match v {
                        Val::Sets(list) => {
                            for set in list {
                                self.sets.push(set);
                            }
                        }
                        Val::Str(path) => {
                            let set = self.set_from_path(&path, line)?;
                            self.sets.push(set);
                        }
                        _ => bail!(
                            "line {line}: `->withSets()` entries must be SetList constants or set file paths"
                        ),
                    }
                }
            }
            "withPhpSets" => {
                const PARAMS: [&str; 16] = [
                    "php83", "php82", "php81", "php80", "php74", "php73", "php72", "php71",
                    "php70", "php56", "php55", "php54", "php53", "php84", "php85", "php86",
                ];
                let m = bind_args(method, args, &PARAMS, line)?;
                if self.php_sets.is_some() {
                    bail!("line {line}: `->withPhpSets()` can be called only once");
                }
                let mut picked = Vec::new();
                for p in PARAMS {
                    if let Some(e) = m.get(p)
                        && self.eval_bool(e, method, p)?
                    {
                        picked.push(p);
                    }
                }
                if picked.len() > 1 {
                    bail!(
                        "line {line}: `->withPhpSets()` takes only one PHP version; pick one true argument"
                    );
                }
                self.php_sets = Some(match picked.first() {
                    Some(p) => {
                        let digits = p.strip_prefix("php").unwrap();
                        let (major, minor) = digits.split_at(1);
                        let major: u32 = major
                            .parse()
                            .map_err(|_| anyhow!("line {line}: bad PHP version"))?;
                        let minor: u32 = minor
                            .parse()
                            .map_err(|_| anyhow!("line {line}: bad PHP version"))?;
                        Some((major, minor))
                    }
                    None => None,
                });
            }
            "withRules" => {
                let m = bind_args(method, args, &["rules"], line)?;
                let e = need(&m, "rules", method, line)?;
                let list = self.eval_string_list(e, method, "rules")?;
                self.rules.extend(list);
            }
            "withConfiguredRule" => {
                let m = bind_args(method, args, &["rectorClass", "configuration"], line)?;
                let class_expr = need(&m, "rectorClass", method, line)?;
                let config_expr = need(&m, "configuration", method, line)?;
                let class = self.eval_class_arg(class_expr, method, "rectorClass")?;
                let config = self.eval(config_expr)?;
                let json = val_to_json(&config, config_expr.line)?;
                self.rules.push(class.clone());
                self.configured.insert(
                    class,
                    Configured {
                        configuration: json,
                        constants: vec![],
                    },
                );
            }
            "withTypeCoverageLevel"
            | "withTypeCoverageDocblockLevel"
            | "withDeadCodeLevel"
            | "withCodeQualityLevel"
            | "withCodingStyleLevel" => {
                let m = bind_args(method, args, &["level"], line)?;
                let e = need(&m, "level", method, line)?;
                let level = self.eval_int(e, method, "level")?;
                if level != 0 {
                    bail!(
                        "line {line}: `->{method}({level})` can't be evaluated statically; Pun's static reader supports level 0 only (run `pun migrate` for other levels)"
                    );
                }
                self.add_level_zero(method);
            }
            "withImportNames" => {
                const PARAMS: [&str; 4] = [
                    "importNames",
                    "importDocBlockNames",
                    "importShortClasses",
                    "removeUnusedImports",
                ];
                let m = bind_args(method, args, &PARAMS, line)?;
                let bool_arg = |this: &Self, p: &str| -> Result<bool> {
                    match m.get(p) {
                        Some(e) => this.eval_bool(e, method, p),
                        None => Ok(true),
                    }
                };
                let import_names = bool_arg(self, "importNames")?;
                let import_docblock_names = bool_arg(self, "importDocBlockNames")?;
                let _import_short_classes = bool_arg(self, "importShortClasses")?;
                let remove_unused_imports = bool_arg(self, "removeUnusedImports")?;
                self.import_names = import_names;
                self.import_docblock_names = import_docblock_names;
                self.remove_unused_imports = remove_unused_imports;
            }
            "withTreatClassesAsFinal" => {
                let m = bind_args(method, args, &["isTreatClassesAsFinal"], line)?;
                let value = match m.get("isTreatClassesAsFinal") {
                    Some(e) => self.eval_bool(e, method, "isTreatClassesAsFinal")?,
                    None => true,
                };
                self.treat_classes_as_final = Some(value);
            }
            "withPhpVersion" => {
                let m = bind_args(method, args, &["phpVersion"], line)?;
                let e = need(&m, "phpVersion", method, line)?;
                let value = self.eval_int(e, method, "phpVersion")?;
                self.php_version = Some(value);
            }
            "withFileExtensions" => {
                let m = bind_args(method, args, &["fileExtensions"], line)?;
                let e = need(&m, "fileExtensions", method, line)?;
                let list = self.eval_string_list(e, method, "fileExtensions")?;
                self.file_extensions = Some(list);
            }
            "withIndent" => {
                let m = bind_args(method, args, &["indentChar", "indentSize"], line)?;
                if let Some(e) = m.get("indentChar") {
                    self.indent_char = self.eval_string(e)?;
                }
                if let Some(e) = m.get("indentSize") {
                    self.indent_size = self.eval_int(e, method, "indentSize")?;
                }
            }
            "withFluentCallNewLine" => {
                let m = bind_args(method, args, &["isFluentNewLine"], line)?;
                let value = match m.get("isFluentNewLine") {
                    Some(e) => self.eval_bool(e, method, "isFluentNewLine")?,
                    None => true,
                };
                self.fluent_new_line = Some(value);
            }
            "withTypeGuardedClasses" => {
                let m = bind_args(method, args, &["typeGuardedClasses"], line)?;
                let e = need(&m, "typeGuardedClasses", method, line)?;
                let list = self.eval_string_list(e, method, "typeGuardedClasses")?;
                self.type_guarded_classes = list;
            }
            "withRootFiles" => {
                let _ = bind_args(method, args, &[], line)?;
                let mut files: Vec<PathBuf> = Vec::new();
                let rd = std::fs::read_dir(self.root).map_err(|e| {
                    anyhow!("line {line}: can't read the project root for withRootFiles(): {e}")
                })?;
                for entry in rd.flatten() {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    let is_file = entry.file_type().map(|t| t.is_file()).unwrap_or(false);
                    if is_file && name.ends_with(".php") && name != ".phpstorm.meta.php" {
                        files.push(entry.path());
                    }
                }
                files.sort();
                for f in files {
                    self.paths.push(clean_path(&f.display().to_string()));
                }
            }
            "withComposerBased" => {
                const PARAMS: [&str; 7] = [
                    "twig",
                    "doctrine",
                    "phpunit",
                    "symfony",
                    "netteUtils",
                    "laravel",
                    "drupal",
                ];
                if args.is_empty() {
                    bail!(
                        "line {line}: `->withComposerBased()` with no arguments depends on installed packages and can't be evaluated statically; pass explicit arguments or use `withSets()`"
                    );
                }
                let m = bind_args(method, args, &PARAMS, line)?;
                let mut flags = BTreeMap::new();
                for p in PARAMS {
                    let value = match m.get(p) {
                        Some(e) => self.eval_bool(e, method, p)?,
                        None => false,
                    };
                    flags.insert(p, value);
                }
                if flags["phpunit"] {
                    self.sets.push("rector-phpunit/composer-based".to_string());
                }
                for (p, why) in [
                    ("twig", "Pun has no Twig Rector set"),
                    ("doctrine", "Pun has no Doctrine Rector set"),
                    ("symfony", "Pun has no Symfony Rector set"),
                    ("netteUtils", "Rector no longer applies it"),
                    (
                        "laravel",
                        "Pun has no single rector-laravel composer-based set",
                    ),
                    ("drupal", "Pun has no Drupal Rector set"),
                ] {
                    if flags[p] {
                        bail!(
                            "line {line}: `->withComposerBased({p}: true)` can't be represented statically: {why}"
                        );
                    }
                }
            }
            "withCache" => {
                let m = bind_args(
                    method,
                    args,
                    &["cacheDirectory", "cacheClass", "containerCacheDirectory"],
                    line,
                )?;
                for e in m.values() {
                    let _ = self.eval(e)?;
                }
            }
            "withParallel" => {
                let m = bind_args(
                    method,
                    args,
                    &["timeoutSeconds", "maxNumberOfProcess", "jobSize"],
                    line,
                )?;
                for e in m.values() {
                    let _ = self.eval(e)?;
                }
            }
            "withoutParallel" | "withNoDiffs" => {
                let _ = bind_args(method, args, &[], line)?;
            }
            "withMemoryLimit" => {
                let m = bind_args(method, args, &["memoryLimit"], line)?;
                let e = need(&m, "memoryLimit", method, line)?;
                let _ = self.eval_string(e)?;
            }
            "withAutoloadPaths" | "withBootstrapFiles" | "withPHPStanConfigs" => {
                let param = match method {
                    "withAutoloadPaths" => "autoloadPaths",
                    "withBootstrapFiles" => "bootstrapFiles",
                    _ => "phpstanConfigs",
                };
                let m = bind_args(method, args, &[param], line)?;
                let e = need(&m, param, method, line)?;
                let _ = self.eval_string_list(e, method, param)?;
            }
            "withSymfonyContainerXml" | "withSymfonyContainerPhp" => {
                let param = if method == "withSymfonyContainerXml" {
                    "symfonyContainerXmlFile"
                } else {
                    "symfonyContainerPhpFile"
                };
                let m = bind_args(method, args, &[param], line)?;
                let e = need(&m, param, method, line)?;
                let _ = self.eval_string(e)?;
            }
            "withRealPathReporting" => {
                let m = bind_args(method, args, &["absolutePath"], line)?;
                if let Some(e) = m.get("absolutePath") {
                    let _ = self.eval_bool(e, method, "absolutePath")?;
                }
            }
            "reportUnusedSkips" => {
                let m = bind_args(method, args, &["report"], line)?;
                if let Some(e) = m.get("report") {
                    let _ = self.eval_bool(e, method, "report")?;
                }
            }
            "withEditorUrl" => {
                let m = bind_args(method, args, &["editorUrl"], line)?;
                let e = need(&m, "editorUrl", method, line)?;
                let _ = self.eval_string(e)?;
            }
            "withAttributesSets"
            | "withDowngradeSets"
            | "withPhpLevel"
            | "withComposerBasedRule"
            | "registerService"
            | "registerDecoratingNodeVisitor" => {
                bail!(
                    "line {line}: `->{method}()` is not supported by Pun's static rector.php reader"
                );
            }
            _ => {
                bail!(
                    "line {line}: `->{method}()` is not supported by Pun's static rector.php reader"
                );
            }
        }
        Ok(())
    }

    fn set_from_path(&self, path: &str, line: usize) -> Result<String> {
        if let Some(set) = rector::set_of(path)
            .or_else(|| rector::set_of(&format!("/{}", path.trim_start_matches('/'))))
        {
            return Ok(set);
        }
        bail!(
            "line {line}: set file `{path}` can't be evaluated statically; use a known SetList constant or a supported Rector set path"
        );
    }

    fn add_skip(&mut self, value: Val, line: usize) -> Result<()> {
        let Val::Array(items) = value else {
            bail!("line {line}: `->withSkip()` expects an array");
        };
        for (key, value) in items {
            let Some(key) = key else {
                match value {
                    Val::Class(class) => {
                        self.skip_rules.insert(class, Value::Null);
                    }
                    Val::Str(s) if looks_like_class(&s) => {
                        self.skip_rules.insert(s, Value::Null);
                    }
                    Val::Str(s) => self.skip_paths.push(clean_path(&s)),
                    _ => bail!(
                        "line {line}: `->withSkip()` list entries must be rule classes or path strings"
                    ),
                }
                continue;
            };
            let class = match key {
                Val::Class(class) => class,
                Val::Str(s) if looks_like_class(&s) => s,
                _ => bail!("line {line}: `->withSkip()` array keys must be rule classes"),
            };
            let paths = match value {
                Val::Null => Value::Null,
                Val::Str(s) => Value::Array(vec![Value::String(clean_path(&s))]),
                Val::Array(items) => {
                    let mut out = Vec::new();
                    for (k, v) in items {
                        if k.is_some() {
                            bail!("line {line}: `->withSkip()` rule paths must be a list");
                        }
                        match v {
                            Val::Str(s) => out.push(Value::String(clean_path(&s))),
                            _ => bail!("line {line}: `->withSkip()` rule paths must be strings"),
                        }
                    }
                    Value::Array(out)
                }
                _ => bail!("line {line}: `->withSkip()` rule entries take null or a list of paths"),
            };
            self.skip_rules.insert(class, paths);
        }
        Ok(())
    }

    fn add_level_zero(&mut self, method: &str) {
        match method {
            "withTypeCoverageLevel" => self.rules.push(
                "Rector\\TypeDeclaration\\Rector\\Closure\\AddClosureVoidReturnTypeWhereNoReturnRector"
                    .to_string(),
            ),
            "withTypeCoverageDocblockLevel" => self.rules.push(
                "Rector\\TypeDeclarationDocblocks\\Rector\\Class_\\DocblockVarArrayFromPropertyDefaultsRector"
                    .to_string(),
            ),
            "withDeadCodeLevel" => self.rules.push(
                "Rector\\DeadCode\\Rector\\Foreach_\\RemoveUnusedForeachKeyRector".to_string(),
            ),
            "withCodeQualityLevel" => {
                self.rules.push(
                    "Rector\\CodeQuality\\Rector\\Property\\FixClassCaseSensitivityVarDocblockRector"
                        .to_string(),
                );
                let class = "Rector\\Renaming\\Rector\\FuncCall\\RenameFunctionRector".to_string();
                self.rules.push(class.clone());
                self.configured.insert(
                    class,
                    Configured {
                        configuration: code_quality_rename_function_config(),
                        constants: vec![],
                    },
                );
            }
            "withCodingStyleLevel" => self.rules.push(
                "Rector\\CodingStyle\\Rector\\Use_\\SeparateMultiUseImportsRector".to_string(),
            ),
            _ => {}
        }
    }

    fn add_setting(&mut self, setting: &str) {
        if !self.settings.iter().any(|s| s == setting) {
            self.settings.push(setting.to_string());
        }
    }

    fn finish(mut self) -> Result<RectorConfig> {
        let mut sets = self.sets.clone();
        if self.php_sets.is_some() {
            sets.push("rector/php-polyfills".to_string());
        }
        let mut seen_sets = HashSet::new();
        sets.retain(|s| seen_sets.insert(s.clone()));

        let mut rules = Vec::new();
        let mut seen_rules = HashSet::new();
        let mut add_rule = |class: String| {
            if seen_rules.insert(class.clone()) {
                rules.push(class);
            }
        };
        for set in &sets {
            for class in rector::set_members(set) {
                add_rule(class);
            }
        }
        if let Some(target) = &self.php_sets {
            let version = match target {
                None => crate::composer::detect(self.root)
                    .ok()
                    .and_then(|c| c.php_version())
                    .unwrap_or(PhpVersion::FLOOR),
                Some((major, minor)) => PhpVersion::new(*major, *minor),
            };
            let limit = version.major() * 10 + version.minor();
            for name in crate::schema::rector_sets().keys() {
                if let Some(v) = name
                    .strip_prefix("rector/php")
                    .and_then(|v| v.parse::<u32>().ok())
                    && v <= limit
                {
                    for class in rector::set_members(name) {
                        add_rule(class);
                    }
                }
            }
        }
        for class in &self.rules {
            add_rule(class.clone());
        }

        if self.import_names || self.import_docblock_names {
            if self.import_names {
                self.add_setting("auto_import_names");
            }
            if self.import_docblock_names {
                self.add_setting("auto_import_doc_block_names");
            }
        }
        if self.remove_unused_imports {
            self.add_setting("remove-unused-imports");
        }
        if self.treat_classes_as_final == Some(true) {
            self.add_setting("treat_classes_as_final");
        }
        if self.php_version.is_some() {
            self.add_setting("php_version_features");
        }
        if let Some(ext) = &self.file_extensions
            && (ext.len() != 1 || ext[0] != "php")
        {
            self.add_setting("file_extensions");
        }
        if self.indent_char != " " {
            self.add_setting("indent-char");
        }
        if self.indent_size != 4 {
            self.add_setting("indent-size");
        }
        if self.fluent_new_line == Some(true) {
            self.add_setting("new_line_on_fluent_call");
        }
        if !self.type_guarded_classes.is_empty() {
            self.add_setting("type_guarded_classes");
        }

        let set_paths = sets.iter().map(|s| rector::set_path(s)).collect();
        Ok(RectorConfig {
            rules,
            configured: self.configured,
            skip_rules: self.skip_rules,
            skip_paths: self.skip_paths,
            paths: self.paths,
            sets: set_paths,
            php_sets: self.php_sets.is_some(),
            settings: self.settings,
        })
    }
}

fn token_name(tok: &Tok) -> String {
    match tok {
        Tok::Ident(s) | Tok::Var(s) | Tok::Str(s) => s.clone(),
        Tok::Int(n) => n.to_string(),
        Tok::Float(n) => n.to_string(),
        Tok::Arrow => "->".into(),
        Tok::DoubleColon => "::".into(),
        Tok::FatArrow => "=>".into(),
        Tok::Dot => ".".into(),
        Tok::Comma => ",".into(),
        Tok::Semi => ";".into(),
        Tok::Colon => ":".into(),
        Tok::LParen => "(".into(),
        Tok::RParen => ")".into(),
        Tok::LBracket => "[".into(),
        Tok::RBracket => "]".into(),
        Tok::LBrace => "{".into(),
        Tok::RBrace => "}".into(),
        Tok::Minus => "-".into(),
        Tok::Equals => "=".into(),
        Tok::Eof => "end of file".into(),
    }
}

fn bind_args(
    method: &str,
    args: Vec<Arg>,
    params: &[&str],
    line: usize,
) -> Result<BTreeMap<String, Expr>> {
    let mut out = BTreeMap::new();
    let mut pos = 0usize;
    let mut named_seen = false;
    for arg in args {
        if let Some(name) = arg.name {
            named_seen = true;
            if !params.contains(&name.as_str()) {
                bail!(
                    "line {}: `->{method}()` has no argument named `{name}`",
                    arg.value.line
                );
            }
            if out.insert(name.clone(), arg.value).is_some() {
                bail!(
                    "line {}: `->{method}()` argument `{name}` given twice",
                    line
                );
            }
        } else {
            if named_seen {
                bail!(
                    "line {line}: `->{method}()` can't take a positional argument after a named one"
                );
            }
            let Some(param) = params.get(pos) else {
                bail!("line {line}: too many arguments to `->{method}()`");
            };
            out.insert((*param).to_string(), arg.value);
            pos += 1;
        }
    }
    Ok(out)
}

fn need<'a>(
    map: &'a BTreeMap<String, Expr>,
    key: &str,
    method: &str,
    line: usize,
) -> Result<&'a Expr> {
    map.get(key)
        .ok_or_else(|| anyhow!("line {line}: `->{method}()` is missing its `{key}` argument"))
}

fn clean_path(path: &str) -> String {
    let mut out = path.to_string();
    while out.starts_with("./") {
        out = out[2..].to_string();
    }
    while out.len() > 1 && out.ends_with('/') {
        out.pop();
    }
    out
}

fn looks_like_class(name: &str) -> bool {
    rector::known_class(name) || (name.contains('\\') && !name.contains('/'))
}

fn val_to_json(val: &Val, line: usize) -> Result<Value> {
    Ok(match val {
        Val::Null => Value::Null,
        Val::Bool(b) => Value::Bool(*b),
        Val::Int(n) => Value::from(*n),
        Val::Float(n) => serde_json::Number::from_f64(*n)
            .map(Value::Number)
            .ok_or_else(|| anyhow!("line {line}: float can't be represented in pun.toml"))?,
        Val::Str(s) | Val::Class(s) => Value::String(s.clone()),
        Val::Sets(_) => bail!("line {line}: a set can't be used as a rule configuration value"),
        Val::Array(items) => {
            let mut is_list = true;
            let mut expected = 0i64;
            for (key, _) in items {
                let index = match key {
                    None => expected,
                    Some(Val::Int(n)) => *n,
                    _ => {
                        is_list = false;
                        break;
                    }
                };
                if index != expected {
                    is_list = false;
                    break;
                }
                expected += 1;
            }
            if is_list {
                let mut out = Vec::new();
                for (_, value) in items {
                    out.push(val_to_json(value, line)?);
                }
                Value::Array(out)
            } else {
                let mut out = Map::new();
                for (key, value) in items {
                    let key = match key {
                        Some(Val::Str(s) | Val::Class(s)) => s.clone(),
                        Some(Val::Int(n)) => n.to_string(),
                        Some(Val::Bool(b)) => u8::from(*b).to_string(),
                        _ => bail!(
                            "line {line}: a configured rule's array key can't be evaluated statically"
                        ),
                    };
                    out.insert(key, val_to_json(value, line)?);
                }
                Value::Object(out)
            }
        }
    })
}

fn set_constant(class: &str, constant: &str, line: usize) -> Result<Vec<String>> {
    let one = |set: &str| -> Result<Vec<String>> {
        if crate::schema::rector_sets().contains_key(set) {
            Ok(vec![set.to_string()])
        } else {
            bail!("line {line}: Rector set `{set}` isn't one Pun knows")
        }
    };
    match class {
        "Rector\\Set\\ValueObject\\SetList" => match constant {
            "PHP_POLYFILLS" => one("rector/php-polyfills"),
            "CODE_QUALITY" => one("rector/code-quality"),
            "CODING_STYLE" => one("rector/coding-style"),
            "DEAD_CODE" => one("rector/dead-code"),
            "NAMED_ARGS" => one("rector/named-args"),
            "RECTOR_PRESET" => one("rector/rector-preset"),
            "PRIVATIZATION" => one("rector/privatization"),
            "TYPE_DECLARATION" => one("rector/type-declaration"),
            "TYPE_DECLARATION_DOCBLOCKS" => one("rector/type-declaration-docblocks"),
            "CARBON" => one("rector/datetime-to-carbon"),
            "BEHAT_ANNOTATIONS_TO_ATTRIBUTES" => one("rector/behat-annotations-to-attributes"),
            "PHP_VERSION_BASED_SET" => bail!(
                "line {line}: `SetList::PHP_VERSION_BASED_SET` can't be evaluated statically; use `withPhpSets()`"
            ),
            _ => {
                if let Some(v) = constant.strip_prefix("PHP_")
                    && let Some(version) = php_set_version(v)
                {
                    return one(&format!("rector/php{version}"));
                }
                bail!("line {line}: unknown Rector set constant `SetList::{constant}`")
            }
        },
        "Rector\\PHPUnit\\Set\\PHPUnitSetList" => match constant {
            "PHPUNIT_MOCK_TO_STUB" => one("rector-phpunit/phpunit-mock-to-stub"),
            "PHPUNIT_CODE_QUALITY" => one("rector-phpunit/phpunit-code-quality"),
            "PHPUNIT_NARROW_ASSERTS" => one("rector-phpunit/phpunit-narrow-asserts"),
            "ANNOTATIONS_TO_ATTRIBUTES" => one("rector-phpunit/annotations-to-attributes"),
            "COMPOSER_BASED" => one("rector-phpunit/composer-based"),
            _ => bail!("line {line}: unknown PHPUnit set constant `PHPUnitSetList::{constant}`"),
        },
        "Pest\\Rector\\Set\\PestSetList" => match constant {
            "CODING_STYLE" => one("pest/coding-style"),
            _ => bail!("line {line}: unknown Pest set constant `PestSetList::{constant}`"),
        },
        "RectorLaravel\\Set\\LaravelSetList" => match constant {
            "ARRAY_STR_FUNCTIONS_TO_STATIC_CALL" | "LARAVEL_ARRAY_STR_FUNCTION_TO_STATIC_CALL" => {
                one("rector-laravel/laravel-array-str-functions-to-static-call")
            }
            "LARAVEL_50" => one("rector-laravel/laravel-50"),
            "LARAVEL_51" => one("rector-laravel/laravel-51"),
            "LARAVEL_52" => one("rector-laravel/laravel-52"),
            "LARAVEL_53" => one("rector-laravel/laravel-53"),
            "LARAVEL_54" => one("rector-laravel/laravel-54"),
            "LARAVEL_55" => one("rector-laravel/laravel-55"),
            "LARAVEL_56" => one("rector-laravel/laravel-56"),
            "LARAVEL_57" => one("rector-laravel/laravel-57"),
            "LARAVEL_58" => one("rector-laravel/laravel-58"),
            "LARAVEL_60" => one("rector-laravel/laravel-60"),
            "LARAVEL_70" => one("rector-laravel/laravel-70"),
            "LARAVEL_80" => one("rector-laravel/laravel-80"),
            "LARAVEL_90" => one("rector-laravel/laravel-90"),
            "LARAVEL_100" => one("rector-laravel/laravel-100"),
            "LARAVEL_110" => one("rector-laravel/laravel-110"),
            "LARAVEL_120" => one("rector-laravel/laravel-120"),
            "LARAVEL_130" => one("rector-laravel/laravel-130"),
            "LARAVEL_130_WITHOUT_ATTRIBUTES" => {
                one("rector-laravel/laravel-130-without-attributes")
            }
            "LARAVEL_ARRAYACCESS_TO_METHOD_CALL" => {
                one("rector-laravel/laravel-arrayaccess-to-method-call")
            }
            "LARAVEL_CODE_QUALITY" => one("rector-laravel/laravel-code-quality"),
            "LARAVEL_COLLECTION" => one("rector-laravel/laravel-collection"),
            "LARAVEL_CONTAINER_STRING_TO_FULLY_QUALIFIED_NAME" => {
                one("rector-laravel/laravel-container-string-to-fully-qualified-name")
            }
            "LARAVEL_ELOQUENT_MAGIC_METHOD_TO_QUERY_BUILDER" => {
                one("rector-laravel/laravel-eloquent-magic-method-to-query-builder")
            }
            "LARAVEL_FACADE_ALIASES_TO_FULL_NAMES" => {
                one("rector-laravel/laravel-facade-aliases-to-full-names")
            }
            "LARAVEL_FACTORIES" => one("rector-laravel/laravel-factories"),
            "LARAVEL_IF_HELPERS" => one("rector-laravel/laravel-if-helpers"),
            "LARAVEL_LEGACY_FACTORIES_TO_CLASSES" => {
                one("rector-laravel/laravel-legacy-factories-to-classes")
            }
            "LARAVEL_STATIC_TO_INJECTION" => one("rector-laravel/laravel-static-to-injection"),
            "LARAVEL_TESTING" => one("rector-laravel/laravel-testing"),
            "LARAVEL_TYPE_DECLARATIONS" => one("rector-laravel/laravel-type-declarations"),
            "LUMEN" => one("rector-laravel/lumen"),
            "COMPOSER_BASED" => bail!(
                "line {line}: `LaravelSetList::COMPOSER_BASED` depends on installed package versions and can't be evaluated statically"
            ),
            _ => bail!("line {line}: unknown Laravel set constant `LaravelSetList::{constant}`"),
        },
        "Rector\\Set\\ValueObject\\LevelSetList" => {
            let version = constant
                .strip_prefix("UP_TO_PHP_")
                .and_then(|v| v.parse::<u32>().ok())
                .ok_or_else(|| {
                    anyhow!("line {line}: unknown level set constant `LevelSetList::{constant}`")
                })?;
            let mut out = Vec::new();
            for name in crate::schema::rector_sets().keys() {
                if let Some(v) = name
                    .strip_prefix("rector/php")
                    .and_then(|v| v.parse::<u32>().ok())
                    && v <= version
                {
                    out.push(name.clone());
                }
            }
            if out.is_empty() {
                bail!("line {line}: `LevelSetList::{constant}` has no known Pun PHP sets");
            }
            Ok(out)
        }
        _ => {
            bail!("line {line}: class constant `{class}::{constant}` can't be evaluated statically")
        }
    }
}

fn php_set_version(v: &str) -> Option<String> {
    match v {
        "52" | "53" | "54" | "55" | "56" | "70" | "71" | "72" | "73" | "74" | "80" | "81"
        | "82" | "83" | "84" | "85" | "86" => Some(v.to_string()),
        _ => None,
    }
}

fn php_version_constant(name: &str) -> Option<i64> {
    let v = name.strip_prefix("PHP_")?;
    let version = php_set_version(v)?;
    let (major, minor) = version.split_at(1);
    let major: i64 = major.parse().ok()?;
    let minor: i64 = minor.parse().ok()?;
    Some(major * 10_000 + minor * 100)
}

fn code_quality_rename_function_config() -> Value {
    serde_json::json!({
        "split": "explode",
        "join": "implode",
        "sizeof": "count",
        "chop": "rtrim",
        "doubleval": "floatval",
        "gzputs": "gzwrite",
        "fputs": "fwrite",
        "ini_alter": "ini_set",
        "is_double": "is_float",
        "is_integer": "is_int",
        "is_long": "is_int",
        "is_real": "is_float",
        "is_writeable": "is_writable",
        "key_exists": "array_key_exists",
        "pos": "current",
        "strchr": "strstr",
        "mbstrcut": "mb_strcut",
        "mbstrlen": "mb_strlen",
        "mbstrpos": "mb_strpos",
        "mbstrrpos": "mb_strrpos",
        "mbsubstr": "mb_substr",
    })
}

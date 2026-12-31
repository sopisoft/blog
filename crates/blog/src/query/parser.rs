use super::{Atom, Expr, valid_date};

const MAX_ATOMS: usize = 32;

#[derive(Debug, PartialEq, Eq)]
enum Token {
    LParen,
    RParen,
    Not,
    And,
    Or,
    Word(String),
    Phrase(String),
}

pub fn parse(input: &str) -> Option<Expr> {
    let tokens = tokenize(input);
    let mut parser = Parser {
        tokens: &tokens,
        pos: 0,
        atoms: 0,
    };
    parser.parse_or()
}

fn tokenize(input: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut chars = input.chars().peekable();
    while let Some(&ch) = chars.peek() {
        if ch.is_whitespace() {
            chars.next();
            continue;
        }
        match ch {
            '(' => {
                chars.next();
                tokens.push(Token::LParen);
            }
            ')' => {
                chars.next();
                tokens.push(Token::RParen);
            }
            '"' => {
                chars.next();
                let mut phrase = String::new();
                for c in chars.by_ref() {
                    if c == '"' {
                        break;
                    }
                    phrase.push(c);
                }
                if !phrase.is_empty() {
                    tokens.push(Token::Phrase(phrase));
                }
            }
            '-' => {
                chars.next();
                if matches!(chars.peek(), Some(&next) if !next.is_whitespace() && next != ')') {
                    tokens.push(Token::Not);
                } else {
                    tokens.push(Token::Word("-".into()));
                }
            }
            _ => {
                let mut word = String::new();
                while let Some(&c) = chars.peek() {
                    if c.is_whitespace() || matches!(c, '(' | ')' | '"') {
                        break;
                    }
                    word.push(c);
                    chars.next();
                }
                match word.as_str() {
                    "OR" => tokens.push(Token::Or),
                    "AND" => tokens.push(Token::And),
                    _ => tokens.push(Token::Word(word)),
                }
            }
        }
    }
    tokens
}

struct Parser<'a> {
    tokens: &'a [Token],
    pos: usize,
    atoms: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn parse_or(&mut self) -> Option<Expr> {
        let mut items = Vec::new();
        while let Some(tok) = self.peek() {
            if matches!(tok, Token::RParen) {
                break;
            }
            if matches!(tok, Token::Or | Token::And) {
                self.pos += 1;
                continue;
            }
            if let Some(expr) = self.parse_and() {
                items.push(expr);
            }
            if matches!(self.peek(), Some(Token::Or)) {
                self.pos += 1;
            } else {
                break;
            }
        }
        collapse(items, Expr::Or)
    }

    fn parse_and(&mut self) -> Option<Expr> {
        let mut items = Vec::new();
        while let Some(tok) = self.peek() {
            match tok {
                Token::RParen | Token::Or => break,
                Token::And => {
                    self.pos += 1;
                    continue;
                }
                _ => {
                    if let Some(expr) = self.parse_unary() {
                        items.push(expr);
                    } else {
                        break;
                    }
                }
            }
        }
        collapse(items, Expr::And)
    }

    fn parse_unary(&mut self) -> Option<Expr> {
        match self.peek()? {
            Token::Not => {
                self.pos += 1;
                self.parse_unary().map(|inner| Expr::Not(Box::new(inner)))
            }
            Token::LParen => {
                self.pos += 1;
                let inner = self.parse_or();
                if matches!(self.peek(), Some(Token::RParen)) {
                    self.pos += 1;
                }
                inner
            }
            Token::Phrase(phrase) => {
                let text = phrase.clone();
                self.pos += 1;
                self.take_atom(Atom::Text(text))
            }
            Token::Word(word) => {
                let word = word.clone();
                self.pos += 1;
                self.take_atom(parse_atom(&word))
            }
            Token::RParen | Token::And | Token::Or => None,
        }
    }

    fn take_atom(&mut self, atom: Atom) -> Option<Expr> {
        if self.atoms >= MAX_ATOMS {
            return None;
        }
        self.atoms += 1;
        Some(Expr::Atom(atom))
    }
}

fn collapse(mut items: Vec<Expr>, wrap: fn(Vec<Expr>) -> Expr) -> Option<Expr> {
    match items.len() {
        0 => None,
        1 => items.pop(),
        _ => Some(wrap(items)),
    }
}

fn parse_atom(word: &str) -> Atom {
    if let Some(tag) = word.strip_prefix('#').filter(|s| !s.is_empty()) {
        return Atom::Tag(tag.chars().take(32).collect());
    }
    if let Some((prefix, value)) = word.split_once(':')
        && !value.is_empty()
    {
        match prefix.to_ascii_lowercase().as_str() {
            "tag" => return Atom::Tag(value.trim_start_matches('#').chars().take(32).collect()),
            "since" if valid_date(value) => return Atom::Since(value.to_owned()),
            "until" if valid_date(value) => return Atom::Until(value.to_owned()),
            _ => {}
        }
    }
    Atom::Text(word.to_owned())
}

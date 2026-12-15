use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Literal {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Expr {
    Literal(Literal),
    Path(Vec<Rc<str>>),
    Not(Box<Expr>),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Equal(Box<Expr>, Box<Expr>),
    NotEqual(Box<Expr>, Box<Expr>),
    Conditional(Box<Expr>, Box<Expr>, Box<Expr>),
    Call {
        command: Vec<Rc<str>>,
        argument: Option<Box<Expr>>,
    },
    Convert {
        value: Box<Expr>,
        converter: Rc<str>,
    },
}

impl Expr {
    pub(crate) fn can_resolve_to_action(&self) -> bool {
        match self {
            Self::Path(_) | Self::Call { .. } | Self::Convert { .. } => true,
            Self::Conditional(_, yes, no) => {
                yes.can_resolve_to_action() || no.can_resolve_to_action()
            }
            Self::Literal(_)
            | Self::Not(_)
            | Self::And(_, _)
            | Self::Or(_, _)
            | Self::Equal(_, _)
            | Self::NotEqual(_, _) => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Placeholder {
    pub(crate) expr: Expr,
    pub(crate) two_way: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Part {
    Literal(String),
    Placeholder(Placeholder),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Template {
    pub(crate) parts: Vec<Part>,
}

impl Template {
    pub(crate) fn single(&self) -> Option<&Placeholder> {
        match self.parts.as_slice() {
            [Part::Placeholder(placeholder)] => Some(placeholder),
            _ => None,
        }
    }
}

const TWO_WAY_OPTION: &str = "mode=twoway";

pub(crate) fn parse_template(text: &str) -> Result<Option<Template>, String> {
    parse_template_with(text, parse_placeholder)
}

pub(crate) fn parse_event_template(text: &str) -> Result<Option<Template>, String> {
    parse_template_with(text, |body| parse_binding(body, true))
}

fn parse_template_with(
    text: &str,
    parse: fn(&str) -> Result<Placeholder, String>,
) -> Result<Option<Template>, String> {
    if !text.contains('{') {
        return Ok(None);
    }
    let mut parts = Vec::new();
    let mut literal = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let Some(close) = closing_brace(&rest[open + 1..]) else {
            break;
        };
        literal.push_str(&rest[..open]);
        let body = &rest[open + 1..open + 1 + close];
        let placeholder =
            parse(body).map_err(|reason| format!("invalid placeholder {{{body}}}: {reason}"))?;
        if !literal.is_empty() {
            parts.push(Part::Literal(std::mem::take(&mut literal)));
        }
        parts.push(Part::Placeholder(placeholder));
        rest = &rest[open + close + 2..];
    }
    if parts.is_empty() {
        return Ok(None);
    }
    literal.push_str(rest);
    if !literal.is_empty() {
        parts.push(Part::Literal(literal));
    }
    Ok(Some(Template { parts }))
}

pub(crate) fn parse_placeholder(body: &str) -> Result<Placeholder, String> {
    parse_binding(body, false)
}

fn parse_binding(body: &str, action: bool) -> Result<Placeholder, String> {
    let pieces = split_options(body);
    let mut two_way = false;
    for option in &pieces[1..] {
        let option = option.trim();
        if option.eq_ignore_ascii_case(TWO_WAY_OPTION) {
            two_way = true;
        } else if !option.is_empty() {
            return Err(format!("unknown option '{option}'"));
        }
    }

    let expr = parse_expression(pieces[0], action)?;
    if two_way && !matches!(expr, Expr::Path(_)) {
        return Err("a two-way binding must name a property".to_owned());
    }
    Ok(Placeholder { expr, two_way })
}

pub(crate) fn parse_expression(mut text: &str, action: bool) -> Result<Expr, String> {
    let mut converter = None;
    let mut quote = None;
    let mut pipe = None;
    for (index, character) in text.char_indices() {
        match (quote, character) {
            (Some(open), _) if character == open => quote = None,
            (Some(_), _) => {}
            (None, '\'' | '"') => quote = Some(character),
            (None, '|')
                if (index == 0 || text.as_bytes()[index - 1] != b'|')
                    && text.as_bytes().get(index + 1) != Some(&b'|') =>
            {
                pipe = Some(index)
            }
            _ => {}
        }
    }
    if let Some(pipe) = pipe {
        let name = text[pipe + 1..].trim();
        if name.is_empty() {
            return Err("converter name is empty".to_owned());
        }
        converter = Some(Rc::from(name));
        text = text[..pipe].trim_end();
    }

    let mut reader = Reader { text, position: 0 };
    let expr = reader.parse_conditional()?;
    reader.skip_space();
    if let Some(unexpected) = reader.peek() {
        return Err(format!("unexpected '{unexpected}'"));
    }
    let expr = match converter {
        Some(converter) => Expr::Convert {
            value: Box::new(expr),
            converter,
        },
        None => expr,
    };
    if !valid_calls(&expr, action) {
        return Err(
            "an action call is only allowed as an event handler or its selected branch".to_owned(),
        );
    }
    Ok(expr)
}

fn valid_calls(expr: &Expr, action: bool) -> bool {
    match expr {
        Expr::Call { argument, .. } => {
            action && argument.as_ref().is_none_or(|arg| valid_calls(arg, false))
        }
        Expr::Conditional(test, yes, no) => {
            valid_calls(test, false) && valid_calls(yes, action) && valid_calls(no, action)
        }
        Expr::Convert { value, .. } => valid_calls(value, action),
        Expr::Not(value) => valid_calls(value, false),
        Expr::And(a, b) | Expr::Or(a, b) | Expr::Equal(a, b) | Expr::NotEqual(a, b) => {
            valid_calls(a, false) && valid_calls(b, false)
        }
        Expr::Literal(_) | Expr::Path(_) => true,
    }
}

fn closing_brace(text: &str) -> Option<usize> {
    let mut quote = None;
    for (index, character) in text.char_indices() {
        match (quote, character) {
            (Some(open), _) if character == open => quote = None,
            (Some(_), _) => {}
            (None, '\'' | '"') => quote = Some(character),
            (None, '}') => return Some(index),
            (None, _) => {}
        }
    }
    None
}

fn split_options(body: &str) -> Vec<&str> {
    let mut pieces = Vec::new();
    let mut quote = None;
    let mut depth = 0_i32;
    let mut start = 0;
    for (index, character) in body.char_indices() {
        match (quote, character) {
            (Some(open), _) if character == open => quote = None,
            (Some(_), _) => {}
            (None, '\'' | '"') => quote = Some(character),
            (None, '(') => depth += 1,
            (None, ')') => depth -= 1,
            (None, ',') if depth == 0 => {
                pieces.push(&body[start..index]);
                start = index + 1;
            }
            (None, _) => {}
        }
    }
    pieces.push(&body[start..]);
    pieces
}

struct Reader<'text> {
    text: &'text str,
    position: usize,
}

impl Reader<'_> {
    fn peek(&self) -> Option<char> {
        self.text[self.position..].chars().next()
    }

    fn skip_space(&mut self) {
        while let Some(character) = self.peek()
            && character.is_whitespace()
        {
            self.position += character.len_utf8();
        }
    }

    fn eat(&mut self, token: &str) -> bool {
        if self.text[self.position..].starts_with(token) {
            self.position += token.len();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, token: &str, message: &str) -> Result<(), String> {
        self.skip_space();
        if self.eat(token) {
            Ok(())
        } else {
            Err(message.to_owned())
        }
    }

    fn parse_conditional(&mut self) -> Result<Expr, String> {
        let condition = self.parse_or()?;
        self.skip_space();
        if !self.eat("?") {
            return Ok(condition);
        }
        let when_true = self.parse_conditional()?;
        self.expect(":", "expected ':' in conditional")?;
        let when_false = self.parse_conditional()?;
        Ok(Expr::Conditional(
            Box::new(condition),
            Box::new(when_true),
            Box::new(when_false),
        ))
    }

    fn parse_or(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_and()?;
        loop {
            self.skip_space();
            if !self.eat("||") {
                return Ok(left);
            }
            left = Expr::Or(Box::new(left), Box::new(self.parse_and()?));
        }
    }

    fn parse_and(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_equality()?;
        loop {
            self.skip_space();
            if !self.eat("&&") {
                return Ok(left);
            }
            left = Expr::And(Box::new(left), Box::new(self.parse_equality()?));
        }
    }

    fn parse_equality(&mut self) -> Result<Expr, String> {
        let left = self.parse_unary()?;
        self.skip_space();
        if self.eat("==") {
            Ok(Expr::Equal(Box::new(left), Box::new(self.parse_unary()?)))
        } else if self.eat("!=") {
            Ok(Expr::NotEqual(
                Box::new(left),
                Box::new(self.parse_unary()?),
            ))
        } else {
            Ok(left)
        }
    }

    fn parse_unary(&mut self) -> Result<Expr, String> {
        self.skip_space();
        if self.text[self.position..].starts_with('!')
            && !self.text[self.position..].starts_with("!=")
        {
            self.position += 1;
            return Ok(Expr::Not(Box::new(self.parse_unary()?)));
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Result<Expr, String> {
        self.skip_space();
        let Some(character) = self.peek() else {
            return Err("expression is empty".to_owned());
        };
        if character == '(' {
            self.position += 1;
            let inner = self.parse_conditional()?;
            self.expect(")", "missing ')'")?;
            return Ok(inner);
        }
        if character == '\'' || character == '"' {
            return self.parse_string(character);
        }
        let negative_number = character == '-'
            && self.text[self.position + 1..]
                .chars()
                .next()
                .is_some_and(|next| next.is_ascii_digit());
        if character.is_ascii_digit() || negative_number {
            return self.parse_number();
        }
        if character.is_alphabetic() || character == '_' {
            return self.parse_path_or_keyword();
        }
        Err(format!("unexpected '{character}'"))
    }

    fn parse_string(&mut self, quote: char) -> Result<Expr, String> {
        self.position += 1;
        let start = self.position;
        let Some(length) = self.text[start..].find(quote) else {
            return Err("string is not closed".to_owned());
        };
        self.position = start + length + 1;
        Ok(Expr::Literal(Literal::Text(
            self.text[start..start + length].to_owned(),
        )))
    }

    fn parse_number(&mut self) -> Result<Expr, String> {
        let start = self.position;
        self.position += 1;
        while let Some(character) = self.peek()
            && (character.is_ascii_digit() || character == '.')
        {
            self.position += 1;
        }
        let number = &self.text[start..self.position];
        if let Ok(integer) = number.parse::<i64>() {
            return Ok(Expr::Literal(Literal::Int(integer)));
        }
        number
            .parse::<f64>()
            .map(|real| Expr::Literal(Literal::Float(real)))
            .map_err(|_| format!("'{number}' is not a number"))
    }

    fn parse_path_or_keyword(&mut self) -> Result<Expr, String> {
        let mut segments: Vec<Rc<str>> = Vec::new();
        loop {
            let start = self.position;
            while let Some(character) = self.peek()
                && (character.is_alphanumeric() || character == '_')
            {
                self.position += character.len_utf8();
            }
            segments.push(Rc::from(&self.text[start..self.position]));
            let continues = self.text[self.position..].starts_with('.')
                && self.text[self.position + 1..]
                    .chars()
                    .next()
                    .is_some_and(|next| next.is_alphabetic() || next == '_');
            if !continues {
                break;
            }
            self.position += 1;
        }

        if let [single] = segments.as_slice() {
            match &**single {
                "true" => return Ok(Expr::Literal(Literal::Bool(true))),
                "false" => return Ok(Expr::Literal(Literal::Bool(false))),
                "null" => return Ok(Expr::Literal(Literal::Null)),
                _ => {}
            }
        }

        self.skip_space();
        if !self.eat("(") {
            return Ok(Expr::Path(segments));
        }
        self.skip_space();
        let argument = if self.peek() == Some(')') {
            None
        } else {
            Some(Box::new(self.parse_conditional()?))
        };
        self.expect(")", "missing ')' after the command argument")?;
        Ok(Expr::Call {
            command: segments,
            argument,
        })
    }
}

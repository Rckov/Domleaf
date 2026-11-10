use std::rc::Rc;

/// A constant written in an expression.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Literal {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
}

/// A parsed binding expression.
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
    /// A command path with an optional argument; it is only meaningful in event attributes.
    Call {
        command: Vec<Rc<str>>,
        argument: Option<Box<Expr>>,
    },
    Convert {
        value: Box<Expr>,
        converter: Rc<str>,
    },
}

/// One `{...}` placeholder with its options.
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

/// Literal text mixed with placeholders, for example `Hello {Name}!`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Template {
    pub(crate) parts: Vec<Part>,
}

impl Template {
    /// The placeholder when the template consists of exactly one placeholder.
    pub(crate) fn single(&self) -> Option<&Placeholder> {
        match self.parts.as_slice() {
            [Part::Placeholder(placeholder)] => Some(placeholder),
            _ => None,
        }
    }
}

const TWO_WAY_OPTION: &str = "mode=twoway";

/// Parses text with placeholders.
///
/// Returns `Ok(None)` for text without `{`, and an error naming the first invalid placeholder.
/// An opening brace without a closing brace is literal text.
pub(crate) fn parse_template(text: &str) -> Result<Option<Template>, String> {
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
        let placeholder = parse_placeholder(body)
            .map_err(|reason| format!("invalid placeholder {{{body}}}: {reason}"))?;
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

/// Parses the text between the braces of a placeholder.
pub(crate) fn parse_placeholder(body: &str) -> Result<Placeholder, String> {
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

    let mut text = pieces[0];
    let mut converter = None;
    if let Some(pipe) = text.rfind('|')
        && (pipe == 0 || text.as_bytes()[pipe - 1] != b'|')
    {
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
    Ok(Placeholder { expr, two_way })
}

/// Finds the brace that closes a placeholder; quotes may contain braces.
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

/// Splits at commas outside quotes and parentheses; the first piece is the expression.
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

    /// `condition ? whenTrue : whenFalse`, right associative.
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

    /// Equality does not chain: `a == b == c` is an error.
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

#[cfg(test)]
mod tests {
    use super::*;

    fn path(segments: &[&str]) -> Expr {
        Expr::Path(segments.iter().map(|segment| Rc::from(*segment)).collect())
    }

    #[test]
    fn templates_keep_literals_around_placeholders_and_braces_inside_quotes() {
        let template = parse_template("Hi {Name}, {Mode == '}' ? 1 : -2.5}!")
            .unwrap()
            .unwrap();
        assert_eq!(template.parts.len(), 5);
        assert_eq!(template.parts[0], Part::Literal("Hi ".to_owned()));
        assert_eq!(
            template.parts[3],
            Part::Placeholder(Placeholder {
                expr: Expr::Conditional(
                    Box::new(Expr::Equal(
                        Box::new(path(&["Mode"])),
                        Box::new(Expr::Literal(Literal::Text("}".to_owned()))),
                    )),
                    Box::new(Expr::Literal(Literal::Int(1))),
                    Box::new(Expr::Literal(Literal::Float(-2.5))),
                ),
                two_way: false,
            })
        );
        assert_eq!(parse_template("plain text"), Ok(None));
        assert_eq!(parse_template("open { only"), Ok(None));
    }

    #[test]
    fn converters_options_and_calls_parse_and_errors_are_reported() {
        let placeholder = parse_placeholder("a || b | count, mode=TwoWay").unwrap();
        assert!(placeholder.two_way);
        assert_eq!(
            placeholder.expr,
            Expr::Convert {
                value: Box::new(Expr::Or(Box::new(path(&["a"])), Box::new(path(&["b"])))),
                converter: Rc::from("count"),
            }
        );
        assert_eq!(
            parse_placeholder("Select(item.Id)").unwrap().expr,
            Expr::Call {
                command: vec![Rc::from("Select")],
                argument: Some(Box::new(path(&["item", "Id"]))),
            }
        );
        for invalid in [
            "a ==",
            "(a",
            "'open",
            "a b",
            "x, mode=oneway",
            "a |",
            "a == b == c",
        ] {
            assert!(parse_placeholder(invalid).is_err(), "{invalid}");
        }
        assert!(parse_template("{a ==}").is_err());
    }
}

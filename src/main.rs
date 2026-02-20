pub mod declarations;
pub mod enums;
pub mod eval;
pub mod expression;
pub mod functions;
pub mod imports;
pub mod interface;
pub mod program;
pub mod structs;

use ariadne::{Color, Label, Report, ReportKind, sources};
use chumsky::{input::ValueInput, prelude::*};
use std::fmt;

use crate::{
    declarations::Declaration, enums::enum_declaration, functions::function_declaration,
    imports::import_statement, interface::interface_declaration, program::Program,
    structs::struct_declaration,
};
pub type Span = SimpleSpan;
pub type Spanned<T> = (T, Span);

#[derive(Clone, Debug, PartialEq)]
pub enum Token<'src> {
    Fn,
    Var,
    Ident(&'src str),
    Return,
    Ctrl(char),
    Operator(&'src str),
    If,
    Else,
    Elif,
    Bool(bool),
    Num(f64),
    Str(&'src str),
    Struct,
    Enum,
    Err,
    None,
    For,
    Break,
    Continue,
    TypeAlias,
    Map,
    Interface,
    Import,
    Match,
    In,
}

impl fmt::Display for Token<'_> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Token::Bool(x) => write!(f, "{x}"),
            Token::Num(n) => write!(f, "{n}"),
            Token::Str(s) => write!(f, "{s}"),
            Token::Operator(s) => write!(f, "{s}"),
            Token::Ctrl(c) => write!(f, "{c}"),
            Token::Ident(s) => write!(f, "{s}"),
            Token::Fn => write!(f, "fn"),
            Token::Var => write!(f, "let"),
            Token::If => write!(f, "if"),
            Token::Elif => write!(f, "elif"),
            Token::Else => write!(f, "else"),
            Token::Struct => write!(f, "struct"),
            Token::Enum => write!(f, "enum"),
            Token::Err => write!(f, "err"),
            Token::None => write!(f, "None"),
            Token::Return => write!(f, "return"),
            Token::Continue => write!(f, "continue"),
            Token::TypeAlias => write!(f, "type"),
            Token::Map => write!(f, "map"),
            Token::For => write!(f, "for"),
            Token::Break => write!(f, "break"),
            Token::Interface => write!(f, "interface"),
            Token::Import => write!(f, "import"),
            Token::Match => write!(f, "match"),
            Token::In => write!(f, "in"),
        }
    }
}
pub fn lexer<'src>()
-> impl Parser<'src, &'src str, Vec<Spanned<Token<'src>>>, extra::Err<Rich<'src, char, Span>>> {
    let fn_ = just("fn").to(Token::Fn);

    let num = text::int(10)
        .then(just('.').then(text::digits(10)).or_not())
        .to_slice()
        .from_str()
        .unwrapped()
        .map(Token::Num);

    let str_ = just('"')
        .ignore_then(none_of('"').repeated().to_slice())
        .then_ignore(just('"'))
        .map(Token::Str);

    let comment = just("//")
        .then(any().and_is(just('\n').not()).repeated())
        .padded();

    let ident = text::ident().map(|s: &str| match s {
        "fn" => Token::Fn,
        "let" => Token::Var,
        "return" => Token::Return,
        "true" => Token::Bool(true),
        "false" => Token::Bool(false),
        "if" => Token::If,
        "elif" => Token::Elif,
        "else" => Token::Else,
        "enum" => Token::Enum,
        "struct" => Token::Struct,
        "None" => Token::None,
        "for" => Token::For,
        "break" => Token::Break,
        "continue" => Token::Continue,
        "type" => Token::TypeAlias,
        "map" => Token::Map,
        "interface" => Token::Interface,
        "import" => Token::Import,
        "match" => Token::Match,
        "in" => Token::In,
        ident => Token::Ident(ident),
    });

    let ctrl = one_of("[](){},;").map(Token::Ctrl);

    let op = one_of("+*-/!=&:<>|.?")
        .repeated()
        .at_least(1)
        .to_slice()
        .map(Token::Operator);

    let token = num.or(str_).or(fn_).or(ctrl).or(op).or(ident);

    token
        .map_with(|tok, e| (tok, e.span()))
        .padded_by(comment.repeated())
        .padded()
        .recover_with(skip_then_retry_until(any().ignored(), end()))
        .repeated()
        .collect()
}

pub type ExtraFunctionState<'src> = extra::Full<Rich<'src, Token<'src>, Span>, (), ()>;

pub fn declaration_parser<'tokens, I>()
-> impl Parser<'tokens, I, Vec<Declaration>, ExtraFunctionState<'tokens>> + Clone
where
    I: ValueInput<'tokens, Token = Token<'tokens>, Span = Span>,
{
    choice((
        function_declaration(),
        struct_declaration(),
        enum_declaration(),
        interface_declaration(),
        import_statement(),
    ))
    .repeated()
    .collect::<Vec<_>>()
}

pub fn main() {
    // main22();
    // main3();
    // return;
    let filename = "main.txt";
    let src = std::fs::read_to_string(&filename).expect("Failed to read file");

    let mut program = Program::new();

    let (tokens, errs) = lexer().parse(src.as_str()).into_output_errors();
    // dbg!(&tokens);

    let parse_errs = if let Some(tokens) = &tokens {
        let (ast, mut parse_errors) = declaration_parser()
            .map_with(|ast, e| (ast, e.span()))
            .parse(
                tokens
                    .as_slice()
                    .map((src.len()..src.len()).into(), move |(t, s)| (t, s)),
            )
            .into_output_errors();
        dbg!(&ast);
        // return;
        println!("\n\n\n");
        if let Some((declarations, _file_span)) =
            ast.filter(|_| errs.len() + parse_errors.len() == 0)
        {
            if let Some(declarations) = program.add_declarations(declarations, &mut parse_errors) {
                program.vec_to_hm(declarations);
                if let Err(_) = program.eval_functions(&mut parse_errors) {}
            }
        }
        parse_errors
    } else {
        Vec::new()
    };
    parse_errs
        .clone()
        .into_iter()
        .map(|e| e.map_token(|c| c.to_string()))
        .for_each(|e| {
            Report::build(ReportKind::Error, (filename, e.span().into_range()))
                .with_config(ariadne::Config::new().with_index_type(ariadne::IndexType::Byte))
                .with_message(e.to_string())
                .with_label(
                    Label::new((filename, e.span().into_range()))
                        .with_message(e.reason().to_string())
                        .with_color(Color::Red),
                )
                .with_labels(e.contexts().map(|(label, span)| {
                    Label::new((filename, span.into_range()))
                        .with_message(format!("while parsing this {label}"))
                        .with_color(Color::Yellow)
                }))
                .finish()
                .print(sources([(filename, src.clone())]))
                .unwrap()
        });
}

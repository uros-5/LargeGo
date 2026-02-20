use arcstr::ArcStr;
use chumsky::{input::ValueInput, prelude::*};

use crate::{Token, declarations::Declaration};

pub type Span = SimpleSpan;

#[derive(Debug, Clone)]
pub struct ImportStatement {
    pub alias: Option<ArcStr>,
    pub name: ArcStr,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum ImportType {
    Library(ImportStatement),
    Libraries(Vec<ImportStatement>),
}

impl ImportType {
    pub fn span(&self) -> Span {
        match self {
            ImportType::Library(import_statement) => import_statement.span,
            ImportType::Libraries(import_statements) => {
                let first = import_statements.first().unwrap();
                let last = import_statements.last().unwrap();
                let first = first.span.start;
                let end = last.span.end;
                let span = Span {
                    start: first,
                    end,
                    context: last.span.context(),
                };
                span
            }
        }
    }
}

pub fn import_statement<'src, I>()
-> impl Parser<'src, I, Declaration, extra::Full<Rich<'src, Token<'src>, Span>, (), ()>> + Clone
where
    I: ValueInput<'src, Token = Token<'src>, Span = Span>,
{
    let library = select! {
        Token::Str(s) => s,
    }
    .map(|e| e)
    .labelled("value");
    let alias = select! {
        Token::Ident(s) => ArcStr::from(s)
    }
    .map(|e| e);

    let one_import = alias
        .or_not()
        .then(library)
        .map_with(|(alias, import_), e| ImportStatement {
            alias: alias,
            name: import_.into(),
            span: e.span(),
        })
        .boxed();

    let multiple_import = one_import
        .clone()
        .separated_by(just(Token::Ctrl(',')))
        .allow_trailing()
        .at_least(1)
        .collect::<Vec<_>>()
        .delimited_by(just(Token::Ctrl('(')), just(Token::Ctrl(')')))
        .map(|e| ImportType::Libraries(e));
    let one_import = one_import.clone().map(|e| ImportType::Library(e));
    just(Token::Import)
        .ignore_then(one_import.or(multiple_import))
        .map(|o| Declaration::Import(o))
}

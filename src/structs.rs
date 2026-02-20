use arcstr::ArcStr;
use chumsky::{input::ValueInput, prelude::*};

use crate::{
    Declaration, Token,
    declarations::type_keyword,
    functions::{Type_, my_type},
};
pub type Span = SimpleSpan;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct StructType {
    pub name: (ArcStr, Span),
    pub fields: Vec<Identifier>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Identifier {
    pub name: ArcStr,
    pub name_span: Span,
    pub type_: Type_,
}

pub fn struct_declaration<'src, I>()
-> impl Parser<'src, I, Declaration, extra::Full<Rich<'src, Token<'src>, Span>, (), ()>> + Clone
where
    I: ValueInput<'src, Token = Token<'src>, Span = Span>,
{
    let ident = select! { Token::Ident(ident) => ArcStr::from(ident)};
    let ident = ident.map_with(|s, e| (s, e.span())).boxed();
    let fields =
        identifiers(ident.clone()).delimited_by(just(Token::Ctrl('{')), just(Token::Ctrl('}')));

    let struct_ = type_keyword(ident.clone(), Token::Struct)
        .labelled("struct name")
        .then(fields.map_with(|o, _| o))
        .labelled("struct fields");

    struct_.labelled("struct").validate(|outputs, _, _| {
        let ((name, name_span), fields) = outputs;
        let type_ = StructType {
            name: (name.into(), name_span),
            fields,
        };
        Declaration::Struct(type_)
    })
}

pub fn identifiers<'src, I>(
    ident: Boxed<'src, 'src, I, (ArcStr, SimpleSpan), extra::Full<Rich<'src, Token<'src>>, (), ()>>,
) -> impl Parser<'src, I, Vec<Identifier>, extra::Full<Rich<'src, Token<'src>, Span>, (), ()>> + Clone
where
    I: ValueInput<'src, Token = Token<'src>, Span = Span>,
{
    let identifiers = (ident
        .separated_by(just(Token::Ctrl(',')))
        .allow_trailing()
        .collect::<Vec<_>>())
    .then(my_type())
    .map_with(|fields, _| fields)
    .separated_by(just(Token::Ctrl(',')))
    .allow_trailing()
    .collect::<Vec<(Vec<(ArcStr, Span)>, Type_)>>()
    .map_with(|parameters, _| {
        let mut all = vec![];
        for (parameters, type_) in parameters {
            for (name, name_span) in parameters {
                all.push(Identifier {
                    name: name.into(),
                    name_span,
                    type_: type_.clone(),
                })
            }
        }
        all
    })
    .boxed();

    identifiers
}

use arcstr::ArcStr;
use chumsky::{input::ValueInput, prelude::*};

use crate::{
    Token,
    declarations::{Declaration, type_keyword},
    functions::{Type_, my_type},
    structs::{Identifier, identifiers},
};

pub type Span = SimpleSpan;

#[derive(Debug, Clone, Default)]
pub struct InterfaceType {
    pub name: (ArcStr, Span),
    pub methods: Vec<InterfaceMethod>,
}

#[derive(Debug, Clone, Default)]
pub struct InterfaceMethod {
    pub name: ArcStr,
    pub name_span: Span,
    pub parameters: Vec<Identifier>,
    pub return_type: Option<Type_>,
}

pub fn interface_declaration<'src, I>()
-> impl Parser<'src, I, Declaration, extra::Full<Rich<'src, Token<'src>, Span>, (), ()>>
+ Clone
where
    I: ValueInput<'src, Token = Token<'src>, Span = Span>,
{
    let ident = select! { Token::Ident(ident) => ident};
    let ident = ident.map_with(|s, e| (ArcStr::from(s), e.span())).boxed();

    let parameters = identifiers(ident.clone());

    let return_type = my_type();

    let method = ident
        .clone()
        .then(parameters.delimited_by(just(Token::Ctrl('(')), just(Token::Ctrl(')'))))
        .then(return_type.clone().or_not())
        .map_with(
            |(((name, name_span), parameters), return_type), _| InterfaceMethod {
                name,
                name_span,
                parameters,
                return_type,
            },
        )
        .boxed();

    let interface = type_keyword(ident.clone(), Token::Interface)
        .then(
            method
                .separated_by(just(Token::Ctrl(',')))
                // .repeated()
                .collect::<Vec<InterfaceMethod>>()
                .delimited_by(just(Token::Ctrl('{')), just(Token::Ctrl('}')))
                .boxed(),
        )
        .map(|(name, methods)| {
            Declaration::Interface(InterfaceType {
                name: name,
                methods,
            })
        })
        .boxed();
    interface
}

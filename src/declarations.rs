use arcstr::ArcStr;
use chumsky::{input::ValueInput, prelude::*};

use chumsky::span::SimpleSpan;

use crate::{
    Token, enums::EnumType, functions::Func, imports::ImportType, interface::InterfaceType,
    structs::StructType,
};

pub type Span = SimpleSpan;
pub type Spanned<T> = (T, Span);

#[derive(Debug, Clone)]
pub enum Declaration {
    Func(Func),
    Struct(StructType),
    Enum(EnumType),
    Interface(InterfaceType),
    Import(ImportType),
}

impl<'src> Default for Declaration {
    fn default() -> Self {
        todo!()
    }
}

impl<'src> Declaration {
    pub fn name(&self) -> (ArcStr, Span) {
        match self {
            Declaration::Func(func) => func.function_name.clone(),
            Declaration::Struct(struct_type) => struct_type.name.clone(),
            Declaration::Enum(enum_type) => enum_type.name.clone(),
            Declaration::Interface(interface_type) => interface_type.name.clone(),
            Declaration::Import(_import_type) => ("".into(), Span::default()),
        }
    }
}

pub fn type_keyword<'src, I>(
    ident: Boxed<'src, 'src, I, (ArcStr, SimpleSpan), extra::Full<Rich<'src, Token<'src>>, (), ()>>,
    next_token: Token<'src>,
) -> impl Parser<'src, I, (ArcStr, SimpleSpan), extra::Full<Rich<'src, Token<'src>, Span>, (), ()>> + Clone
where
    I: ValueInput<'src, Token = Token<'src>, Span = Span>,
{
    let first_type = just(Token::TypeAlias)
        .ignore_then(ident.clone())
        .then_ignore(just(next_token.clone()))
        .boxed();
    let second_type = just(next_token).ignore_then(ident.clone()).boxed();
    first_type.or(second_type).boxed()

    //
}

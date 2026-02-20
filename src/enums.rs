use arcstr::ArcStr;
use chumsky::{input::ValueInput, prelude::*};

use crate::{
    ExtraFunctionState, Token,
    declarations::{Declaration, type_keyword},
    functions::{Type_, my_type},
    structs::{Identifier, identifiers},
};

pub type Span = SimpleSpan;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct EnumType {
    pub name: (ArcStr, Span),
    pub members: Vec<EnumMember>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum EnumMember {
    Basic {
        name: ArcStr,
        span: Span,
    },
    Unnamed {
        name: ArcStr,
        span: Span,
        type_: Type_,
    },
    Named {
        name: ArcStr,
        span: Span,
        fields: Vec<Identifier>,
    },
}

impl EnumMember {
    pub fn name(&self) -> ArcStr {
        match self {
            EnumMember::Basic { name, .. } => name.clone(),
            EnumMember::Unnamed { name, .. } => name.clone(),
            EnumMember::Named { name, .. } => name.clone(),
        }
    }
}

impl<'src> Default for EnumMember {
    fn default() -> Self {
        EnumMember::Basic {
            name: "".into(),
            span: Span::default(),
        }
    }
}

pub fn enum_declaration<'tokens, I>()
-> impl Parser<'tokens, I, Declaration, ExtraFunctionState<'tokens>> + Clone
where
    I: ValueInput<'tokens, Token = Token<'tokens>, Span = Span>,
{
    let ident = select! { Token::Ident(ident) => ident};
    let ident = ident.map_with(|s, e| (ArcStr::from(s), e.span())).boxed();

    let simple_enum_member = ident
        .clone()
        .labelled("enum member")
        .then(
            my_type()
                .delimited_by(just(Token::Ctrl('(')), just(Token::Ctrl(')')))
                .or_not(),
        )
        .map_with(|((name, _), type_), extra| {
            let name = name.into();
            if let Some(type_) = type_ {
                return EnumMember::Unnamed {
                    name,
                    span: extra.span(),
                    type_,
                };
            }
            //

            EnumMember::Basic {
                name,
                span: extra.span(),
            }
        });

    let named_enum_members =
        identifiers(ident.clone()).delimited_by(just(Token::Ctrl('{')), just(Token::Ctrl('}')));

    let member = simple_enum_member
        .then(named_enum_members.or_not())
        .separated_by(just(Token::Ctrl(',')))
        .allow_trailing();

    let enum_ = type_keyword(ident.clone(), Token::Enum).then(
        member
            .collect::<Vec<_>>()
            .delimited_by(just(Token::Ctrl('{')), just(Token::Ctrl('}'))),
    );
    enum_.validate(|((name, name_span), fields), _, _| {
        let mut members = vec![];
        for (simple_enum, named_enum) in fields {
            if let Some(fields) = named_enum {
                if let EnumMember::Basic { name, span } = simple_enum {
                    members.push(EnumMember::Named { name, span, fields })
                }
            } else {
                members.push(simple_enum);
            }
        }

        let enum_ = EnumType {
            name: (name.into(), name_span),
            members,
        };
        Declaration::Enum(enum_)
    })

    // let field = ident.then();
}

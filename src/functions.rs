use arcstr::ArcStr;
use chumsky::{input::ValueInput, prelude::*};

use crate::{
    Declaration, ExtraFunctionState, Token,
    expression::{Expr, expression_parser},
    structs::{Identifier, identifiers},
};
pub type Span = SimpleSpan;
pub type Spanned<T> = (T, Span);

// #[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[derive(Debug, Clone, Hash, Eq)]
pub enum Type_ {
    NoType,
    None,
    Ident(ArcStr),
    Array {
        inner_type: Box<Spanned<Self>>,
        size: i64,
    },
    Map {
        key: Box<Spanned<Self>>,
        value: Box<Spanned<Self>>,
    },
    SimpleType {
        name: Box<Spanned<Self>>,
        is_pointer: bool,
    },
    OptionalType {
        name: Box<Spanned<Self>>,
        is_pointer: bool,
        for_fn: bool,
    },
    ResultType {
        name: Box<Spanned<Self>>,
        error_type: Box<Spanned<Self>>,
        is_pointer: bool,
    },
    MultipleValues(Vec<Self>),
    Placeholder(Box<Type_>),
}

impl Type_ {
    pub fn to_ident(&self) -> Type_ {
        match self {
            Self::SimpleType { name, .. } => {
                if let Self::Ident(name) = &name.0 {
                    return Self::Ident(name.clone());
                }
                return self.clone();
            }
            Self::OptionalType { name, .. } => {
                return name.0.to_ident();
            }
            Self::ResultType { name, .. } => {
                return name.0.to_ident();
            }
            Self::Placeholder(t) => {
                return t.to_ident();
            }
            _ => self.clone(),
        }
    }

    pub fn is_opt(&self, value_type: &Type_) -> bool {
        match (self, value_type) {
            (Type_::OptionalType { name, .. }, type_)
            | (type_, Type_::OptionalType { name, .. }) => &name.0.to_ident() == type_,
            _ => false,
        }
    }

    pub fn opt_to_ident(&self) -> (Type_, bool) {
        match self {
            Type_::OptionalType { name, .. } => (name.0.to_ident(), true),
            _ => (self.clone(), false),
        }
    }
}

impl ToString for Type_ {
    fn to_string(&self) -> String {
        match self {
            Type_::NoType => "()".to_string(),
            Type_::Ident(arc_str) => arc_str.to_string(),
            Type_::Array {
                inner_type,
                size: _,
            } => {
                format!("[{}]", inner_type.0.to_string())
            }
            Type_::Map { key, value } => {
                format!("{{{}, {}}}", key.0.to_string(), value.0.to_string())
            }
            Type_::SimpleType { name, is_pointer } => {
                format!(
                    "{}{}",
                    if *is_pointer { "*" } else { "" },
                    name.0.to_string()
                )
            }
            Type_::OptionalType {
                name, is_pointer, ..
            } => {
                format!(
                    "{}{}?",
                    if *is_pointer { "*" } else { "" },
                    name.0.to_string()
                )
            }
            Type_::ResultType {
                name,
                error_type,
                is_pointer,
            } => {
                format!(
                    "{}{} ? {}",
                    if *is_pointer { "*" } else { "" },
                    name.0.to_string(),
                    error_type.0.to_string()
                )
            }
            Type_::MultipleValues(items) => {
                let mut string = String::new();
                string.push_str("(");
                for i in items {
                    string.push_str(&i.to_string());
                    string.push_str(",");
                }
                string.push_str(")");
                string
            }
            Type_::None => "None".to_string(),
            Type_::Placeholder(arc_str) => arc_str.to_string(),
        }
    }
}

impl Default for Type_ {
    fn default() -> Self {
        Self::NoType
    }
}

#[derive(Debug, Clone, Default)]
pub struct Func {
    pub parameters: Vec<Identifier>,
    pub function_span: Span,
    pub function_name: (ArcStr, Span),
    pub return_value: Type_,
    pub return_value_span: Span,
    pub body: Spanned<Vec<Spanned<Expr>>>,
}

impl Func {
    pub fn arguments(&self) -> Vec<Type_> {
        let mut args = vec![];
        for arg in &self.parameters {
            args.push(arg.type_.clone());
        }
        args
    }
}

pub fn function_declaration<'tokens, I>()
-> impl Parser<'tokens, I, Declaration, ExtraFunctionState<'tokens>> + Clone
where
    I: ValueInput<'tokens, Token = Token<'tokens>, Span = Span>,
{
    let ident = select! { Token::Ident(ident) => ArcStr::from(ident) };

    let ident = ident.map_with(|s, e| (s, e.span())).boxed();
    let parameters = identifiers(ident.clone());

    let return_type = my_type();

    let func_ = just(Token::Fn)
        .labelled("function")
        .ignore_then(ident.clone().labelled("function name"))
        .then(
            parameters
                .map_with(|parameters, extra| (parameters, extra.span()))
                .delimited_by(just(Token::Ctrl('(')), just(Token::Ctrl(')'))),
        )
        .then(
            return_type
                .separated_by(just(Token::Ctrl(',')))
                .collect::<Vec<_>>()
                .or_not()
                .map_with(|r, e| {
                    let return_ = r.unwrap_or(vec![]);
                    if return_.len() == 0 {
                        return (Type_::NoType, e.span());
                    } else if return_.len() == 1 {
                        return (return_[0].clone(), e.span());
                    }
                    (Type_::MultipleValues(return_), e.span())
                }),
        )
        .then(
            expression_parser()
                .repeated()
                // .separated_by(just(Token::Ctrl(';')))
                .collect::<Vec<_>>()
                .recover_with(via_parser(nested_delimiters(
                    Token::Ctrl('{'),
                    Token::Ctrl('}'),
                    [
                        (Token::Ctrl('('), Token::Ctrl(')')),
                        (Token::Ctrl('['), Token::Ctrl(']')),
                    ],
                    |span| vec![(Expr::Error, span)],
                )))
                .delimited_by(just(Token::Ctrl('{')), just(Token::Ctrl('}')))
                .map_with(|o, e| (o, e.span()))
                .boxed(),
        );

    func_.validate(|outputs, extra, _emitter| {
        let (
            (
                ((function_name, function_name_span), (parameters, _parameters_span)),
                (return_, return_span),
            ),
            body,
        ) = outputs;

        let value = Func {
            parameters: parameters,
            function_span: extra.span(),
            function_name: (function_name.into(), function_name_span),
            return_value: return_,
            body: body,
            return_value_span: return_span,
        };

        Declaration::Func(value)
    })
}

pub fn my_type<'tokens, I>() -> impl Parser<'tokens, I, Type_, ExtraFunctionState<'tokens>> + Clone
where
    I: ValueInput<'tokens, Token = Token<'tokens>, Span = Span>,
{
    let expr = recursive(|expr| {
        let inline = {
            let ident = select! { Token::Ident(ident) => Type_::Ident(ident.into())};
            let number = select! {
                Token::Num(n) => n
            };

            let array = expr
                .clone()
                .map_with(|s, e| (s, e.span()))
                .then(
                    just(Token::Ctrl(';'))
                        .ignore_then(number)
                        .or_not()
                        .map(|o| o.unwrap_or_default()),
                )
                .delimited_by(just(Token::Ctrl('[')), just(Token::Ctrl(']')))
                .map(|((inner_type, span), size)| Type_::Array {
                    inner_type: Box::new((inner_type, span)),
                    size: size as i64,
                })
                .boxed();

            let map = just(Token::Map).ignore_then(
                expr.clone()
                    .map_with(|s, e| (s, e.span()))
                    .clone()
                    .then_ignore(just(Token::Ctrl(',')))
                    .then(expr.clone().map_with(|s, e| (s, e.span())))
                    .delimited_by(just(Token::Ctrl('{')), just(Token::Ctrl('}')))
                    .map(|((key, key_span), (value, value_span))| Type_::Map {
                        key: Box::new((key, key_span)),
                        value: Box::new((value, value_span)),
                    }),
            );

            let atom = (ident).or(array).or(map);
            atom.boxed()
        };

        let my_type = just(Token::Operator("*"))
            .to(())
            .or_not()
            .then(inline.clone())
            .map_with(|(is_pointer, type_), extra| Type_::SimpleType {
                name: Box::new((type_, extra.span())),
                is_pointer: is_pointer.is_some(),
            })
            .then(just(Token::Operator("?")).to(()).or_not())
            .map_with(|(return_value, opt), _| {
                if opt.is_some() {
                    if let Type_::SimpleType { name, is_pointer } = return_value {
                        return Type_::OptionalType {
                            name,
                            is_pointer,
                            for_fn: false,
                        };
                    }
                }
                return_value
            })
            .then(inline.clone().or_not())
            .map_with(|(return_value, opt), e| {
                if let Some(error_enum) = opt {
                    if let Type_::OptionalType {
                        name, is_pointer, ..
                    } = return_value
                    {
                        let span = e.span();
                        if name.0 == error_enum {
                            e.emit(Rich::custom(span, "Err type can't be same as Ok value."));
                        }
                        return Type_::ResultType {
                            name: name,
                            error_type: Box::new((error_enum, e.span())),
                            is_pointer,
                        };
                    }
                }
                return_value
            });
        my_type
    });
    expr
}

impl PartialEq for Type_ {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Ident(l0), Self::Ident(r0)) => l0 == r0,
            (
                Self::Array {
                    inner_type: l_inner_type,
                    size: l_size,
                },
                Self::Array {
                    inner_type: r_inner_type,
                    size: r_size,
                },
            ) => l_inner_type.0 == r_inner_type.0 && l_size == r_size,
            (
                Self::Map {
                    key: l_key,
                    value: l_value,
                },
                Self::Map {
                    key: r_key,
                    value: r_value,
                },
            ) => l_key.0 == r_key.0 && l_value.0 == r_value.0,
            (
                Self::SimpleType {
                    name: l_name,
                    is_pointer: l_is_pointer,
                },
                Self::SimpleType {
                    name: r_name,
                    is_pointer: r_is_pointer,
                },
            ) => l_name.0 == r_name.0 && l_is_pointer == r_is_pointer,
            (Self::SimpleType { name: l_name, .. }, t) => &l_name.0.to_ident() == t,
            (t, Self::SimpleType { name: r_name, .. }) => &r_name.0.to_ident() == t,
            (Self::None, Self::OptionalType { .. }) => true,
            (Self::OptionalType { .. }, Self::None) => true,
            (
                Self::OptionalType {
                    name: l_name,
                    is_pointer: l_is_pointer,
                    ..
                },
                Self::OptionalType {
                    name: r_name,
                    is_pointer: r_is_pointer,
                    ..
                },
            ) => l_name.0 == r_name.0 && l_is_pointer == r_is_pointer,
            (Self::OptionalType { name: l_name, .. }, t) => l_name.0.to_ident() == t.to_ident(),
            (t, Self::OptionalType { name: r_name, .. }) => r_name.0.to_ident() == t.to_ident(),
            (
                Self::ResultType {
                    name: l_name,
                    error_type: l_error_type,
                    is_pointer: l_is_pointer,
                },
                Self::ResultType {
                    name: r_name,
                    error_type: r_error_type,
                    is_pointer: r_is_pointer,
                },
            ) => {
                l_name.0 == r_name.0
                    && l_error_type.0 == r_error_type.0
                    && l_is_pointer == r_is_pointer
            }

            (
                Self::ResultType {
                    name: l_name,
                    error_type,
                    ..
                },
                t,
            ) => l_name.0 == t.to_ident() || error_type.0 == t.to_ident(),
            (
                t,
                Self::ResultType {
                    name: r_name,
                    error_type,
                    ..
                },
            ) => r_name.0 == t.to_ident() || error_type.0 == t.to_ident(),

            (Self::MultipleValues(l0), Self::MultipleValues(r0)) => l0 == r0,
            (Self::Placeholder(l0), Self::Placeholder(r0)) => l0.to_ident() == r0.to_ident(),
            (Self::Placeholder(l0), t) => l0.to_ident() == t.to_ident(),
            (t, Self::Placeholder(r0)) => r0.to_ident() == t.to_ident(),
            (l0, r0) => {
                match (l0, r0) {
                    (Self::Ident(l0), Self::SimpleType { name: r0, .. }) => {
                        if let Self::Ident(name) = &r0.0 {
                            return l0 == name;
                        }
                    }

                    (Self::SimpleType { name: l0, .. }, Self::Ident(r0)) => {
                        if let Self::Ident(name) = &l0.0 {
                            return r0 == name;
                        }
                    }

                    _ => (),
                };
                core::mem::discriminant(&l0.to_ident()) == core::mem::discriminant(&r0.to_ident())
            }
        }
    }
}

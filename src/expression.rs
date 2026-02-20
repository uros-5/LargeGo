use arcstr::ArcStr;
use chumsky::{input::ValueInput, prelude::*};

use chumsky::span::SimpleSpan;

use crate::functions::{Type_, my_type};
use crate::program::EvalErr;
use crate::{ExtraFunctionState, Token};

pub type Span = SimpleSpan;
pub type Spanned<T> = (T, Span);

#[derive(Clone, Debug, PartialEq)]
pub enum _Value {
    Bool(bool),
    Num(f64),
    Str(ArcStr),
    List(Vec<Self>),
    ListId(Vec<u64>),
    None,
}

pub fn default_value(val: ArcStr) -> _Value {
    match val.as_str() {
        "bool" => _Value::Bool(false),
        int if int.contains("int") => _Value::Num(0.0),
        "str" => _Value::Str("".into()),
        "array" => _Value::List(vec![]),
        "array_id" => _Value::ListId(vec![]),
        "none" => _Value::None,
        _ => _Value::None,
    }
}

impl std::fmt::Display for _Value {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Self::Bool(x) => write!(f, "{x}"),
            Self::Num(x) => write!(f, "{x}"),
            Self::Str(x) => write!(f, "{x}"),
            Self::List(xs) => write!(
                f,
                "[{}]",
                xs.iter()
                    .map(|x| x.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Self::ListId(xs) => write!(
                f,
                "[{}]",
                xs.iter()
                    .map(|x| x.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Self::None => todo!(),
        }
    }
}

impl Expr {
    pub fn keyword_display<'a>(&self) -> &'a str {
        match self {
            Expr::Error => "error",
            Expr::Empty => "empty",
            Expr::Value(_value) => "value",
            Expr::List(_) => "list",
            Expr::ListItem { .. } => "list item",
            Expr::Local(_) => "local",
            Expr::Then(_, _) => "then",
            Expr::Binary(_, _, _) => "binary",
            Expr::Call { .. } => "call",
            Expr::If { .. } => "if",
            Expr::Else { .. } => "else",
            Expr::Return { .. } => "return",
            Expr::VariableAssignment { .. } => "variable",
            Expr::Not(_) => "!",
            Expr::Question { .. } => "?",
            Expr::Block(_) => "block",
            Expr::Object { .. } => "object",
            Expr::Pointer(_) => "*",
            Expr::ObjectInstance { .. } => "object",
            Expr::InitializedVariable { .. } => "",
            Expr::UninitializedVariable { .. } => "",
            Expr::EndStm => ";",
            Expr::SkipEnumFields => "..",
            Expr::PatternMatching { .. } => "",
            Expr::PatternMatchArm { .. } => "",
            Expr::Continue => "continue",
            Expr::Break => "break",
            Expr::For { .. } => "for",
            Expr::MultipleValues(_) => "",
            Expr::Elif { .. } => "elif",
            Expr::ObjectInstanceCall { .. } => "enum",
        }
    }

    pub fn variable_name(&self) -> Result<ArcStr, EvalErr> {
        match self {
            Self::Local(variable) => Ok(variable.clone()),
            Self::Object { item, .. } => Ok(item.first().unwrap().0.variable_name()?),
            _ => Err(EvalErr::NotVariable),
        }
    }

    pub fn is_object(&self) -> bool {
        match self {
            Self::Object { .. } => true,
            _ => false,
        }
    }
}

impl<'src> Default for Expr {
    fn default() -> Self {
        Self::Error
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Eq,
    NotEq,
    Bigger,
    Smaller,
    BiggerAndEqual,
    SmallerAndEqual,
    And,
    Or,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Error,
    Empty,
    Value(_Value),
    Local(ArcStr),
    Pointer(ArcStr),
    ObjectInstance {
        type_: Box<Self>,
        fields: Box<Spanned<Self>>,
    },
    ObjectInstanceCall {
        type_: Box<Self>,
        fields: Vec<Spanned<Self>>,
    },
    Not(Box<Spanned<Self>>),
    Question {
        object: Box<Spanned<Self>>,
        block: Box<Spanned<Self>>,
    },
    List(Vec<Spanned<Self>>),
    ListItem {
        index: Box<Spanned<Self>>,
    },
    Object {
        item: Vec<Spanned<Self>>,
        pointer: bool,
    },
    Block(Vec<Spanned<Self>>),
    InitializedVariable {
        idents: Spanned<Vec<Spanned<Self>>>,
        types: Option<Spanned<Vec<Spanned<Type_>>>>,
        values: Spanned<Vec<Spanned<Self>>>,
    },
    UninitializedVariable {
        idents: Spanned<Vec<Spanned<Self>>>,
        types: Spanned<Vec<Spanned<Type_>>>,
    },
    VariableAssignment {
        idents: Spanned<Vec<Spanned<Self>>>,
        values: Spanned<Vec<Spanned<Self>>>,
    },
    Then(Box<Spanned<Self>>, Box<Spanned<Self>>),
    Binary(Box<Spanned<Self>>, BinaryOp, Box<Spanned<Self>>),
    Call {
        object: Box<Spanned<Self>>,
        parameters: Spanned<Vec<Spanned<Self>>>,
        dot: bool,
        next_expr: Option<Box<Spanned<Self>>>,
    },
    PatternMatching {
        pattern: Vec<Spanned<Self>>,
        arms: Vec<Spanned<Self>>,
    },
    PatternMatchArm {
        arm: Spanned<Vec<Spanned<MatchValue>>>,
        body: Box<Spanned<Self>>,
    },
    If {
        cond: Box<Spanned<Self>>,
        block: Box<Spanned<Self>>,
    },
    Elif {
        cond: Box<Spanned<Self>>,
        block: Box<Spanned<Self>>,
    },
    Else {
        block: Box<Spanned<Self>>,
    },
    Return {
        value: Option<Box<Spanned<Self>>>,
    },
    For {
        statement: Option<ForLoop>,
        block: Box<Spanned<Self>>,
    },
    MultipleValues(Vec<Spanned<Self>>),
    EndStm,
    SkipEnumFields,
    Continue,
    Break,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ForLoop {
    variable: Box<Spanned<Expr>>,
    array: Box<Spanned<Expr>>,
}

pub enum QuestionType {
    Block(Vec<Spanned<Expr>>),
    Ident(Spanned<Expr>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum MatchValue {
    InlineExpr(Spanned<Expr>),
    Identifier((ArcStr, Span)),
    UnnamedEnum {
        ident: Box<MatchValue>,
        field: Box<MatchValue>,
    },
    Object {
        ident: Box<Spanned<MatchValue>>,
        // first item is Expr::Local, second is expected value
        fields: Vec<(Spanned<MatchValue>, Option<MatchValue>)>,
    },
    SkipStructFields(Span),
    Field((ArcStr, Span)),
}

impl MatchValue {
    pub fn span(&self) -> Span {
        match &self {
            &MatchValue::InlineExpr((_, span)) => *span,
            &MatchValue::Identifier((_, span)) => *span,
            &MatchValue::UnnamedEnum { ident, .. } => ident.span(),
            &MatchValue::Object { ident, .. } => ident.0.span(),
            &MatchValue::SkipStructFields(span) => *span,
            &MatchValue::Field((_, span)) => *span,
        }
    }
}

// pub enum PatternMatchObject<'src> {
//     Identifier(&'src str),
//     UnTagged()

// }

pub fn expression_parser<'tokens, I>()
-> impl Parser<'tokens, I, Spanned<Expr>, ExtraFunctionState<'tokens>> + Clone
where
    I: ValueInput<'tokens, Token = Token<'tokens>, Span = Span>,
{
    recursive(|expr| {
        let block = expr
            .clone()
            .map(|e: (Expr, Span)| e)
            .repeated()
            .collect::<Vec<_>>()
            .map_with(|o, e| (Expr::Block(o), e.span()))
            .delimited_by(just(Token::Ctrl('{')), just(Token::Ctrl('}')))
            // Attempt to recover anything that looks like a block but contains errors
            .recover_with(via_parser(nested_delimiters(
                Token::Ctrl('{'),
                Token::Ctrl('}'),
                [
                    (Token::Ctrl('('), Token::Ctrl(')')),
                    (Token::Ctrl('['), Token::Ctrl(']')),
                ],
                |span| (Expr::Error, span),
            )))
            .boxed();

        let inline_expr = recursive(|inline_expr| {
            let val = select! {
                Token::None => Expr::Value(_Value::None),
                Token::Bool(x) => Expr::Value(_Value::Bool(x)),
                Token::Num(n) => Expr::Value(_Value::Num(n)),
                Token::Str(s) => Expr::Value(_Value::Str(s.into())),
            }
            .labelled("value")
            .boxed();
            let end_stm = just(Token::Ctrl(';')).to(Expr::EndStm).boxed();

            let ident = select! { Token::Ident(ident) => ArcStr::from(ident) }
                .labelled("identifier")
                .boxed();

            let field_chain = recursive(|field_chain| {
                let fields = ident
                    .clone()
                    .map_with(|s, e| (Expr::Local(s.into()), e.span()))
                    .separated_by(just(Token::Operator(".")))
                    .at_least(1)
                    .collect::<Vec<_>>()
                    .then(field_chain.clone().or_not())
                    .map(|(mut fields, other_fields)| {
                        let other_fields = other_fields.unwrap_or_default();
                        fields.extend(other_fields);
                        fields
                    })
                    .boxed();

                let indexing = inline_expr
                    .clone()
                    .map_with(|o, e| (Expr::ListItem { index: Box::new(o) }, e.span()))
                    .delimited_by(just(Token::Ctrl('[')), just(Token::Ctrl(']')))
                    .repeated()
                    .at_least(1)
                    .collect::<Vec<_>>()
                    .then(
                        just(Token::Operator("."))
                            .ignore_then(field_chain.clone())
                            .or_not(),
                    )
                    .map(|(mut fields, other_fields)| {
                        let other_fields = other_fields.unwrap_or_default();
                        fields.extend(other_fields);
                        fields
                    })
                    .boxed();
                fields.or(indexing)
            })
            .boxed();

            let object = just(Token::Operator("&"))
                .or_not()
                .map(|op| op.is_some())
                .then(field_chain)
                .map(|(ref_, locals)| {
                    if locals.len() == 1 {
                        let (expr, _) = &locals[0];
                        if ref_ && let Expr::Local(s) = expr {
                            return Expr::Pointer(s.clone());
                        }
                        return expr.clone();
                    }

                    return Expr::Object {
                        item: locals,
                        pointer: ref_,
                    };
                })
                .boxed();

            let items = inline_expr
                .clone()
                .separated_by(just(Token::Ctrl(',')))
                .allow_trailing()
                .collect::<Vec<_>>()
                .boxed();

            let list = items
                .clone()
                .map(Expr::List)
                .delimited_by(just(Token::Ctrl('[')), just(Token::Ctrl(']')))
                .boxed();

            let return_ = just(Token::Return)
                .ignore_then(inline_expr.clone().or_not())
                .map_with(|return_expr, e| {
                    if let Some((return_type, span)) = return_expr {
                        match return_type {
                            Expr::Error | Expr::Then(_, _) | Expr::If { .. } => {
                                e.emit(Rich::custom(
                                    span,
                                    format!(
                                        "Syntax error: `{}` is not supported here.",
                                        return_type.keyword_display()
                                    ),
                                ));
                            }
                            Expr::Return { ref value } => {
                                e.emit(Rich::custom(
                                    span,
                                    format!(
                                        "Syntax error: `{}` is not supported here.",
                                        return_type.keyword_display()
                                    ),
                                ));
                                return Expr::Return {
                                    value: value.clone(),
                                };
                            }
                            e => {
                                return Expr::Return {
                                    value: Some(Box::new((e.clone(), span))),
                                };
                            }
                        }
                    }
                    return Expr::Empty;
                })
                .boxed();

            let not_ = just(Token::Operator("!"))
                .ignore_then(inline_expr.clone())
                .map(|expr| Expr::Not(Box::new(expr)))
                .boxed();

            let question_ = object
                .clone()
                .map_with(|expr, e| (expr, e.span()))
                .then_ignore(just(Token::Operator("?")))
                .then(choice((block.clone(), inline_expr.clone())))
                .map(|(object, block)| {
                    return Expr::Question {
                        object: Box::new(object),
                        block: Box::new(block),
                    };
                })
                .boxed();

            let uninitialized = ident
                .clone()
                .map_with(|o, e| (Expr::Local(o), e.span()))
                .clone()
                .separated_by(just(Token::Ctrl(',')))
                .collect::<Vec<_>>()
                .map_with(|o, e| (o, e.span()))
                .then_ignore(just(Token::Operator(":")))
                .then(
                    my_type()
                        .map_with(|o, e| (o, e.span()))
                        .separated_by(just(Token::Ctrl(',')))
                        .collect::<Vec<_>>()
                        .map_with(|o, e| (o, e.span())),
                )
                .boxed();

            let initialized_with_type = uninitialized
                .clone()
                .then_ignore(just(Token::Operator("=")))
                .then(
                    inline_expr
                        .clone()
                        .separated_by(just(Token::Ctrl(',')))
                        .collect::<Vec<_>>()
                        .map_with(|o, e| (o, e.span())),
                )
                .map(|((idents, types), values)| Expr::InitializedVariable {
                    idents,
                    types: Some(types),
                    values,
                })
                .then_ignore(end_stm.clone())
                .boxed();

            let initialized_without_type = ident
                .clone()
                .map_with(|o, e| (Expr::Local(o), e.span()))
                .clone()
                .separated_by(just(Token::Ctrl(',')))
                .collect::<Vec<_>>()
                .map_with(|o, e| (o, e.span()))
                .then_ignore(just(Token::Operator(":=")))
                .then(
                    inline_expr
                        .clone()
                        .separated_by(just(Token::Ctrl(',')))
                        .collect::<Vec<_>>()
                        .map_with(|o, e| (o, e.span())),
                )
                .map(|(idents, value)| Expr::InitializedVariable {
                    idents,
                    types: None,
                    values: value,
                })
                .then_ignore(end_stm.clone())
                .boxed();

            let variable_assignnment = object
                .clone()
                .map_with(|o, e| (o, e.span()))
                .clone()
                .separated_by(just(Token::Ctrl(',')))
                .collect::<Vec<_>>()
                .map_with(|o, e| (o, e.span()))
                .then_ignore(just(Token::Operator("=")))
                .then(
                    inline_expr
                        .clone()
                        .separated_by(just(Token::Ctrl(',')))
                        .collect::<Vec<_>>()
                        .map_with(|o, e| (o, e.span())),
                )
                .map(|(idents, value)| Expr::VariableAssignment {
                    idents,
                    values: value,
                })
                .then_ignore(end_stm.clone())
                .boxed();

            let uninitialized = uninitialized
                .then_ignore(end_stm.clone())
                .map(|(idents, types)| Expr::UninitializedVariable { idents, types })
                .boxed();

            let object_instance = object
                .clone()
                .then_ignore(just(Token::Operator(":")))
                .then(block.clone())
                .map(|(object, struct_fields)| Expr::ObjectInstance {
                    type_: Box::new(object),
                    fields: Box::new(struct_fields),
                });

            let object_instance2 = object
                .clone()
                .then_ignore(just(Token::Operator(":")))
                .then(
                    inline_expr
                        .clone()
                        .separated_by(just(Token::Operator(".")))
                        .collect::<Vec<_>>()
                        .delimited_by(just(Token::Ctrl('(')), just(Token::Ctrl(')'))),
                )
                .map(|(type_, fields)| Expr::ObjectInstanceCall {
                    type_: Box::new(type_),
                    fields,
                })
                .boxed();

            let continue_ = just(Token::Continue).to(Expr::Continue);

            let break_ = just(Token::Break).to(Expr::Break);

            let multiple_values = items
                .clone()
                .delimited_by(just(Token::Ctrl('(')), just(Token::Ctrl(')')));

            let atom = val
                .or(choice((
                    question_,
                    initialized_with_type,
                    initialized_without_type,
                    variable_assignnment,
                    uninitialized,
                    object_instance,
                    object_instance2,
                    object.clone(),
                )))
                .or(list)
                .or(not_)
                .or(return_)
                .or(end_stm.clone())
                .or(continue_)
                .or(break_)
                .or(multiple_values.map(|o| Expr::MultipleValues(o)))
                .map_with(|a, e| (a, e.span()))
                .or(expr
                    .clone()
                    .delimited_by(just(Token::Ctrl('(')), just(Token::Ctrl(')'))))
                // Attempt to recover anything that looks like a parenthesised expression but contains errors
                .recover_with(via_parser(nested_delimiters(
                    Token::Ctrl('('),
                    Token::Ctrl(')'),
                    [
                        (Token::Ctrl('['), Token::Ctrl(']')),
                        (Token::Ctrl('{'), Token::Ctrl('}')),
                    ],
                    |span| (Expr::Error, span),
                )))
                // Attempt to recover anything that looks like a list but contains errors
                .recover_with(via_parser(nested_delimiters(
                    Token::Ctrl('['),
                    Token::Ctrl(']'),
                    [
                        (Token::Ctrl('('), Token::Ctrl(')')),
                        (Token::Ctrl('{'), Token::Ctrl('}')),
                    ],
                    |span| (Expr::Error, span),
                )))
                .boxed();

            #[derive(Clone)]
            pub enum AfterCall {
                NoDot,
                Dot,
                NextObject(Box<Spanned<Expr>>),
            }

            impl AfterCall {
                pub fn _bool(&self) -> bool {
                    match self {
                        AfterCall::NoDot => false,
                        AfterCall::Dot => true,
                        AfterCall::NextObject(..) => true,
                    }
                }
            }

            let call = atom
                .clone()
                .foldl_with(
                    items
                        .delimited_by(just(Token::Ctrl('(')), just(Token::Ctrl(')')))
                        .map_with(|args, e| (args, e.span()))
                        .repeated(),
                    |f, args, e| {
                        (
                            Expr::Call {
                                object: Box::new(f),
                                parameters: args,
                                dot: false,
                                next_expr: None,
                            },
                            e.span(),
                        )
                    },
                )
                .then(choice((
                    just(Token::Operator("."))
                        .ignore_then(inline_expr.clone())
                        .map(|o| AfterCall::NextObject(Box::new(o))),
                    just(Token::Operator(".")).or_not().map(|o| {
                        if o.is_some() {
                            AfterCall::Dot
                        } else {
                            AfterCall::NoDot
                        }
                    }),
                )))
                // .then(just(Token::Operator(".")).or_not().map(|o| o.is_some()))
                .map(|((expr, span), dot)| {
                    if let Expr::Call {
                        object, parameters, ..
                    } = expr
                    {
                        if let AfterCall::NextObject(next_expr) = dot {
                            return (
                                Expr::Call {
                                    object,
                                    parameters,
                                    dot: true,
                                    next_expr: Some(next_expr),
                                },
                                span,
                            );
                        }

                        return (
                            Expr::Call {
                                object,
                                parameters,
                                dot: dot._bool(),
                                next_expr: None,
                            },
                            span,
                        );
                    }

                    (expr, span)
                })
                .boxed();

            let op = just(Token::Operator("*"))
                .to(BinaryOp::Mul)
                .or(just(Token::Operator("/")).to(BinaryOp::Div));
            let product = call
                .clone()
                .foldl_with(op.then(call.clone()).repeated(), |a, (op, b), e| {
                    (Expr::Binary(Box::new(a), op, Box::new(b)), e.span())
                })
                .boxed();

            // Sum ops (add and subtract) have equal precedence
            let op = just(Token::Operator("+"))
                .to(BinaryOp::Add)
                .or(just(Token::Operator("-")).to(BinaryOp::Sub));
            let sum = product
                .clone()
                .foldl_with(op.then(product).repeated(), |a, (op, b), e| {
                    (Expr::Binary(Box::new(a), op, Box::new(b)), e.span())
                })
                .boxed();

            // Comparison ops (equal, not-equal) have equal precedence
            let op = just(Token::Operator("=="))
                .to(BinaryOp::Eq)
                .or(just(Token::Operator("!=")).to(BinaryOp::NotEq))
                .or(just(Token::Operator(">")).to(BinaryOp::Bigger))
                .or(just(Token::Operator("<")).to(BinaryOp::Smaller))
                .or(just(Token::Operator(">=")).to(BinaryOp::BiggerAndEqual))
                .or(just(Token::Operator("<=")).to(BinaryOp::SmallerAndEqual))
                .or(just(Token::Operator("&&")).to(BinaryOp::And))
                .or(just(Token::Operator("||")).to(BinaryOp::Or))
                .boxed();

            let compare = sum
                .clone()
                .foldl_with(op.then(sum).repeated(), |a, (op, b), e| {
                    (Expr::Binary(Box::new(a), op, Box::new(b)), e.span())
                });
            compare
        });
        let else_ = just(Token::Else)
            .ignore_then(block.clone())
            .map_with(|s, e| (Expr::Else { block: Box::new(s) }, e.span()))
            .boxed();

        let if_ = recursive(|_if_| {
            let elif_ = recursive(|elif_expr| {
                let elif_ = just(Token::Elif)
                    .ignore_then(expr.clone().map(|e| e))
                    .then(block.clone())
                    .map_with(|(cond, block), e| {
                        (
                            Expr::Elif {
                                cond: Box::new(cond),
                                block: Box::new(block),
                            },
                            e.span(),
                        )
                    })
                    .then(elif_expr.clone().or(else_.clone()).or_not())
                    .map_with(|(if_block, else_block), e| {
                        if let Some(else_block) = else_block {
                            return (
                                Expr::Then(Box::new(if_block), Box::new(else_block)),
                                e.span(),
                            );
                        }
                        if_block
                    })
                    .boxed();
                elif_
            });

            let if_ = just(Token::If)
                .ignore_then(expr.clone().map(|e| e))
                .then(block.clone())
                .map_with(|(cond, block), e| {
                    (
                        Expr::If {
                            cond: Box::new(cond),
                            block: Box::new(block),
                        },
                        e.span(),
                    )
                })
                .then(elif_.clone().or(else_.clone()).or_not())
                .map_with(|(if_block, else_block), e| {
                    if let Some(else_block) = else_block {
                        return (
                            Expr::Then(Box::new(if_block), Box::new(else_block)),
                            e.span(),
                        );
                    }
                    if_block
                });
            if_
        })
        .boxed();

        // let pattern_match = just();
        let match_value = recursive(|match_expr| {
            let ident = select! { Token::Ident(ident) => ArcStr::from(ident )}
                .labelled("identifier")
                .boxed();

            let ident_with_span = ident.clone().map_with(|o, e| (o, e.span())).boxed();

            let inline = inline_expr
                .clone()
                .map(|o| MatchValue::InlineExpr(o))
                .boxed();

            let identifier = ident_with_span
                .clone()
                .map(|o| MatchValue::Identifier(o))
                .boxed();

            let field = ident_with_span
                .clone()
                .map(|o| MatchValue::Field(o))
                .boxed();

            // let ident = ident
            //     .clone()
            //     .map_with(|s, e| (Expr::Local(s), e.span()))
            //     .separated_by(just(Token::Operator(".")))
            //     .at_least(1)
            //     .collect::<Vec<_>>()
            //     .map(|o| Expr::Object {
            //         item: o,
            //         pointer: false,
            //     })
            //     .boxed();

            let struct_fields = field
                .map_with(|o, e| (o, e.span()))
                .clone()
                .then(
                    just(Token::Operator(":"))
                        .ignore_then(match_expr.clone())
                        .or_not(),
                )
                .separated_by(just(Token::Ctrl(',')))
                .allow_trailing()
                .collect::<Vec<_>>()
                .delimited_by(just(Token::Ctrl('{')), just(Token::Ctrl('}')))
                .boxed();

            let named_enum = identifier
                .clone()
                .then(
                    match_expr
                        .clone()
                        .delimited_by(just(Token::Ctrl('(')), just(Token::Ctrl(')'))),
                )
                .map(|(ident, field)| MatchValue::UnnamedEnum {
                    ident: Box::new(ident),
                    field: Box::new(field),
                });

            let struct_or_named_enum = identifier
                .clone()
                .map_with(|o, e| (o, e.span()))
                .clone()
                .then(struct_fields)
                .map(|(ident, fields)| MatchValue::Object {
                    ident: Box::new(ident),
                    fields,
                });

            // let basic_enum = identifier.map_with

            struct_or_named_enum
                .or(named_enum)
                .or(identifier)
                .or(inline)
        });

        let match_values = match_value
            .map_with(|o, e| (o, e.span()))
            .separated_by(just(Token::Ctrl(',')))
            .allow_trailing()
            .collect::<Vec<_>>()
            .map_with(|o, e| (o, e.span()))
            .delimited_by(
                just(Token::Ctrl('(')).labelled(" new pattern arm (type) => {}"),
                just(Token::Ctrl(')')),
            )
            .then_ignore(just(Token::Operator("=>")))
            .then(block.clone())
            .map(|(arm, body)| Expr::PatternMatchArm {
                arm,
                body: Box::new(body),
            })
            .boxed();

        let match_statement = just(Token::Match)
            .ignore_then(
                inline_expr
                    .clone()
                    .separated_by(just(Token::Ctrl(',')))
                    .allow_trailing()
                    .at_least(1)
                    .collect::<Vec<_>>()
                    .map_err(|e| Rich::custom(*e.span(), "unexpected error"))
                    .delimited_by(just(Token::Ctrl('(')), just(Token::Ctrl(')')))
                    .labelled("inline expresssion")
                    .boxed(),
            )
            .then(
                match_values
                    .map_with(|o, e| (o, e.span()))
                    .separated_by(just(Token::Ctrl(',')))
                    .allow_trailing()
                    .at_least(1)
                    .collect::<Vec<_>>()
                    .delimited_by(just(Token::Ctrl('{')), just(Token::Ctrl('}')))
                    .boxed(),
            )
            .map_with(|(pattern, arms), e| (Expr::PatternMatching { pattern, arms }, e.span()))
            .boxed();

        let for_expr = just(Token::For)
            .ignore_then(
                inline_expr
                    .clone()
                    .then_ignore(just(Token::In))
                    .then(inline_expr.clone())
                    .map(|(variable, array)| ForLoop {
                        variable: Box::new(variable),
                        array: Box::new(array),
                    })
                    .or_not(),
            )
            .then(block.clone())
            .map_with(|(statement, block), e| {
                (
                    Expr::For {
                        statement,
                        block: Box::new(block),
                    },
                    e.span(),
                )
            })
            .boxed();

        let block_expr = block.or(if_);

        let block_chain = block_expr
            .clone()
            .foldl_with(block_expr.clone().repeated(), |a, b, e| {
                (Expr::Then(Box::new(a), Box::new(b)), e.span())
            })
            .boxed();

        let block_recovery = nested_delimiters(
            Token::Ctrl('{'),
            Token::Ctrl('}'),
            [
                (Token::Ctrl('('), Token::Ctrl(')')),
                (Token::Ctrl('['), Token::Ctrl(']')),
            ],
            |span| (Expr::Error, span),
        )
        .boxed();

        for_expr
            .or(block_chain.labelled("block"))
            .or(inline_expr.clone())
            .or(match_statement)
            .recover_with(skip_then_retry_until(
                block_recovery.ignored().or(any().ignored()),
                one_of([Token::Ctrl('}'), Token::Ctrl(')'), Token::Ctrl(']')]).ignored(),
            ))
            .boxed()
    })
}

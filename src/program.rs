use std::{
    cell::RefCell,
    collections::{HashMap, HashSet, LinkedList},
    rc::Rc,
};

use arcstr::ArcStr;

use chumsky::{
    container::Seq,
    error::Rich,
    span::{SimpleSpan, Span as OtherSpan},
};
pub type Span = SimpleSpan;
pub type Spanned<T> = (T, Span);

use crate::{
    Token,
    declarations::Declaration,
    enums::{EnumMember, EnumType},
    expression::{_Value, Expr, MatchValue},
    functions::Type_,
    imports::{ImportStatement, ImportType},
    structs::{Identifier, StructType},
};

/// Program is one module
#[derive(Clone, Default)]
pub struct Program {
    pub builtin_types: Vec<ArcStr>,
    pub my_types: Vec<ArcStr>,
    pub all_blocks: Rc<RefCell<FunctionScope>>,
    pub state: Rc<RefCell<LinkedList<ExprState>>>,
    pub match_stack: Rc<RefCell<LinkedList<MatchTypeState>>>,
    pub match_meta: Rc<RefCell<LinkedList<MatchMeta>>>,
    pub pattern_variables: Rc<RefCell<Vec<Variable>>>,
    pub can_import: bool,
    pub declarations: HashMap<ArcStr, Declaration>,
    pub last_object: Rc<RefCell<String>>,
    pub changes: Rc<RefCell<VariableChanges>>,
    pub ifstms: Rc<RefCell<IfStatements>>,
    pub opts: Rc<RefCell<HashSet<ArcStr>>>,
}

impl Program {
    pub fn new() -> Self {
        let mut program: Program = Default::default();
        program.builtin_types = builtin_types();
        program
    }

    pub fn vec_to_hm(&mut self, declarations: Vec<Declaration>) {
        let mut hm = HashMap::new();
        for declaration in declarations {
            hm.insert(declaration.name().0.clone(), declaration);
        }
        self.declarations = hm;
    }

    pub fn add_declarations<'src>(
        &mut self,
        declarations: Vec<Declaration>,
        errors: &mut Vec<Rich<'src, Token<'src>>>,
    ) -> Option<Vec<Declaration>> {
        let mut unknown_types = HashMap::new();
        let mut can_import = true;
        let all_imports = Rc::new(RefCell::new(HashMap::new()));
        let error_count = errors.len();
        for declaration in &declarations {
            let (name, span) = declaration.name();
            if self.builtin_types.contains(&name) {
                errors.push(Rich::custom(
                    span,
                    format!("Can't override builtin type: {} .", name),
                ));
                continue;
            }
            if self.my_types.contains(&name) {
                errors.push(Rich::custom(
                    span,
                    format!("Same identifier `{}`. Defined multiple times.", name),
                ));
                continue;
            }
            self.my_types.push(name);
            match declaration {
                Declaration::Func(func) => {
                    let mut parameters = vec![];
                    for parameter in &func.parameters {
                        if parameters.contains(&parameter.name) {
                            errors.push(Rich::custom(
                                span.clone(),
                                format!(
                                    "Same parameter {}, is defined multiple times.",
                                    &parameter.name
                                ),
                            ));
                            continue;
                        }
                        add_unknown_types(
                            parameter.type_.clone(),
                            span.clone(),
                            &self.my_types,
                            &self.builtin_types,
                            &mut unknown_types,
                        );
                        parameters.push(parameter.name.clone());
                    }
                    add_unknown_types(
                        func.return_value.clone(),
                        func.function_span,
                        &self.my_types,
                        &self.builtin_types,
                        &mut unknown_types,
                    );
                    can_import = false;
                }
                Declaration::Struct(struct_type) => {
                    let mut fields = vec![];
                    for struct_field in &struct_type.fields {
                        if fields.contains(&struct_field.name) {
                            errors.push(Rich::custom(
                                struct_field.name_span,
                                format!(
                                    "Same field {}, is defined multiple times.",
                                    struct_field.name
                                ),
                            ));
                            continue;
                        }
                        add_unknown_types(
                            struct_field.type_.clone(),
                            struct_field.name_span.clone(),
                            &self.my_types,
                            &self.builtin_types,
                            &mut unknown_types,
                        );

                        fields.push(struct_field.name.clone());
                    }
                    can_import = false;
                }
                Declaration::Enum(enum_type) => {
                    let mut members = vec![];
                    for member in &enum_type.members {
                        let (name, span) = match member {
                            EnumMember::Basic { name, span } => (name, span),
                            EnumMember::Named { name, span, .. } => (name, span),
                            EnumMember::Unnamed { name, span, .. } => (name, span),
                        };
                        if members.contains(&name) {
                            errors.push(Rich::custom(
                                span.clone(),
                                format!("Same enum member `{}`, is defined multiple times.", name),
                            ));
                            continue;
                        }
                        if let EnumMember::Named { fields, .. } = member {
                            for field in fields {
                                add_unknown_types(
                                    field.type_.clone(),
                                    field.name_span.clone(),
                                    &self.my_types,
                                    &self.builtin_types,
                                    &mut unknown_types,
                                );
                            }
                        };
                        members.push(name);
                    }
                    can_import = false;
                }
                Declaration::Interface(interface_type) => {
                    let mut methods = vec![];
                    for method in &interface_type.methods {
                        if methods.contains(&method.name) {
                            errors.push(Rich::custom(
                                method.name_span.clone(),
                                format!("Same method is defined multiple times."),
                            ));
                            continue;
                        }
                        methods.push(method.name.clone());

                        let mut parameters = vec![];
                        for parameter in &method.parameters {
                            if parameters.contains(&parameter.name) {
                                errors.push(Rich::custom(
                                    span.clone(),
                                    format!(
                                        "Same parameter {}, is defined multiple times.",
                                        parameter.name
                                    ),
                                ));
                                continue;
                            }
                            add_unknown_types(
                                parameter.type_.clone(),
                                span.clone(),
                                &self.my_types,
                                &self.builtin_types,
                                &mut unknown_types,
                            );
                            parameters.push(parameter.name.clone());
                        }
                        if let Some(return_type) = &method.return_type {
                            add_unknown_types(
                                return_type.clone(),
                                method.name_span,
                                &self.my_types,
                                &self.builtin_types,
                                &mut unknown_types,
                            );
                        }
                    }
                    can_import = false;
                }
                Declaration::Import(import_type) => {
                    if !can_import {
                        let error_span = import_type.span();
                        errors.push(Rich::custom(
                            error_span,
                            "Imports must appear before other declarations.",
                        ));
                        break;
                    }
                    can_import = true;
                    match import_type {
                        ImportType::Library(import_statement) => {
                            detect_imports(all_imports.clone(), errors, &import_statement);
                        }
                        ImportType::Libraries(import_statements) => {
                            for import_statement in import_statements {
                                detect_imports(all_imports.clone(), errors, &import_statement);
                            }
                        }
                    }
                }
            };
        }
        for (type_, span) in unknown_types {
            if self.my_types.contains(&type_) || self.builtin_types.contains(&type_) {
                continue;
            }
            errors.push(Rich::custom(span, format!("Undefined type: {}", type_)));
        }
        if error_count == errors.len() {
            return Some(declarations);
        }
        None
    }

    pub fn eval_functions<'src>(
        &self,
        errors: &mut Vec<Rich<'src, Token<'src>>>,
    ) -> Result<(), EvalErr> {
        let _values: Rc<RefCell<HashMap<u64, _Value>>> = Rc::new(RefCell::new(Default::default()));
        for (_, declaration) in &self.declarations {
            match declaration {
                Declaration::Func(value) => {
                    let all_blocks = FunctionScope::default();
                    self.all_blocks.replace(all_blocks);
                    let mut blocks = self.all_blocks.borrow_mut();
                    blocks.add_block(value.body.1);
                    for element in &value.parameters {
                        let span = Span::new((), value.body.1.start..value.body.1.start);
                        let variable = Variable {
                            name: (element.name.clone(), span),
                            value: (Expr::Empty, span),
                            type_: Some(element.type_.clone()),
                        };
                        blocks.add_variable(variable);
                    }
                    drop(blocks);
                    let ll = LinkedList::new();
                    // let state = Rc::new(RefCell::new(ll));
                    self.state.replace(ll);
                    if let Err(err) = self.eval_expressions(value.body.clone(), errors) {
                        return Err(err);
                    }
                }
                _ => continue,
            }
        }

        Ok(())
    }

    fn eval_expressions<'src>(
        &self,
        body: (Vec<(Expr, Span)>, Span),
        errors: &mut Vec<Rich<'src, Token<'src>>>,
    ) -> Result<(), EvalErr> {
        for (expr, expr_span) in body.0 {
            match expr {
                Expr::InitializedVariable {
                    idents,
                    types,
                    values,
                } => {
                    let types = types.unwrap_or((vec![], Span::default()));
                    self.initialize_variable(idents, types, values, errors, false)?;
                }

                Expr::UninitializedVariable { idents, types } => {
                    self.initialize_variable(
                        idents,
                        types,
                        (vec![], Span::default()),
                        errors,
                        false,
                    )?;
                }

                Expr::VariableAssignment { idents, values } => {
                    let types = (vec![], Span::default());
                    let blocks = self.all_blocks.borrow();
                    let mut has_errors = false;
                    for (ident, ident_span) in &idents.0 {
                        let variable = ident.variable_name()?;
                        if blocks.in_scope(&variable, *ident_span).is_none() {
                            errors.push(Rich::custom(
                                *ident_span,
                                format!("Variable `{}` is undefined.", &variable),
                            ));
                            has_errors = true;
                        }
                    }
                    drop(blocks);
                    if has_errors {
                        return Err(EvalErr::UknownErr);
                    }

                    self.initialize_variable(idents, types, values, errors, true)?;
                }

                expr => {
                    let res = self.eval_expr(&(expr, expr_span), errors);
                    let _ = res.inspect_err(|err| {
                        let span = err.span().unwrap_or(expr_span.clone());
                        errors.push(Rich::custom(span, err.to_string()));
                    });
                }
            }
        }
        Ok(())
        //
    }

    pub fn eval_identifier<'src>(
        &self,
        (expr, expr_span): &(Expr, SimpleSpan),
        errors: &mut Vec<Rich<'src, Token<'src>, SimpleSpan<usize, ()>>>,
    ) -> Result<ExprIdentifier, EvalErr> {
        match expr {
            Expr::Local(ident) | Expr::Pointer(ident) => {
                let blocks = self.all_blocks.borrow();
                let variable = blocks.in_scope(ident, *expr_span);
                match variable {
                    None => {
                        return self.get_identifier(errors, ident.clone(), expr_span.clone(), true);
                    }
                    Some(id) => {
                        self.last_object.borrow_mut().push_str(id.name.0.as_str());

                        Ok(ExprIdentifier::Variable(
                            id.type_.clone().unwrap_or_default(),
                        ))
                    }
                }
            }
            Expr::Object { item: items, .. } => {
                let mut current_type = ExprIdentifier::Variable(Type_::NoType);
                let mut no_next_field = false;
                let mut is_variable = false;
                self.last_object.borrow_mut().clear();
                for (i, field) in items.iter().enumerate() {
                    if i == 0 {
                        current_type = self.eval_identifier(field, errors)?;
                    }
                    if no_next_field {
                        errors.push(Rich::custom(field.1.clone(), "Invalid expression."));
                        return Err(EvalErr::UknownErr);
                    }
                    match current_type {
                        ExprIdentifier::Type(ref type_) => {
                            current_type = self.get_identifier(
                                errors,
                                type_.to_string().into(),
                                field.1.clone(),
                                true,
                            )?;
                            no_next_field = true;
                        }
                        ExprIdentifier::Variable(ref type_) => {
                            current_type = self.get_identifier(
                                errors,
                                type_.to_string().into(),
                                field.1.clone(),
                                true,
                            )?;
                            is_variable = true;
                        }
                        ExprIdentifier::Struct(ref struct_) => {
                            if i == 0 {
                                errors.push(Rich::custom(
                                    field.1.clone(),
                                    "Type is not allowed here.",
                                ));
                                return Err(EvalErr::UknownErr);
                            }
                            let field_name = field.0.variable_name()?;
                            let mut s = self.last_object.borrow_mut();
                            s.push_str(".");
                            s.push_str(&field_name.as_str());
                            drop(s);
                            let struct_field = struct_.fields.iter().find(|i| i.name == field_name);
                            match struct_field {
                                Some(id) => {
                                    let (t, opt) = id.type_.opt_to_ident();
                                    current_type = self.get_identifier(
                                        errors,
                                        t.to_string().into(),
                                        field.1.clone(),
                                        opt,
                                    )?;
                                }
                                None => {
                                    errors.push(Rich::custom(
                                        field.1.clone(),
                                        format!(
                                            "Field {} doesn't exist on {}.",
                                            field_name, struct_.name.0
                                        ),
                                    ));
                                    return Err(EvalErr::UknownErr);
                                }
                            }
                        }
                        ExprIdentifier::Enum(ref enum_type) => {
                            if i == 0 {
                                continue;
                            }
                            let field_name = field.0.variable_name()?;
                            let enum_field =
                                enum_type.members.iter().find(|i| i.name() == field_name);
                            let mut s = self.last_object.borrow_mut();
                            s.push_str(".");
                            s.push_str(&field_name.as_str());
                            drop(s);

                            match enum_field {
                                Some(id) => {
                                    no_next_field = true;
                                    match id {
                                        EnumMember::Unnamed { name, span, type_ } => {
                                            let call = self
                                                .state
                                                .borrow()
                                                .front()
                                                .is_some_and(|item| item == &ExprState::Call);
                                            if !call {
                                                return Err(EvalErr::EnumError(
                                                    enum_type.name.0.clone(),
                                                    name.clone(),
                                                    None,
                                                ));
                                            }
                                            self.state.borrow_mut().push_front(ExprState::Fn(
                                                vec![Identifier {
                                                    name: name.clone(),
                                                    name_span: span.clone(),
                                                    type_: type_.clone(),
                                                }],
                                            ));
                                        }
                                        EnumMember::Named { name, fields, .. } => {
                                            let call =
                                                self.state.borrow().front().is_some_and(|item| {
                                                    item == &ExprState::InObject
                                                });
                                            if !call {
                                                return Err(EvalErr::EnumError(
                                                    enum_type.name.0.clone(),
                                                    name.clone(),
                                                    None,
                                                ));
                                            }
                                            self.state
                                                .borrow_mut()
                                                .push_front(ExprState::Object(fields.clone()));
                                        }
                                        _ => {}
                                    };
                                    current_type = ExprIdentifier::Type(Type_::Ident(
                                        enum_type.name.0.clone(),
                                    ));
                                }
                                None => {
                                    errors.push(Rich::custom(
                                        field.1.clone(),
                                        format!(
                                            "Member {} not found on enum {}.",
                                            field_name, enum_type.name.0
                                        ),
                                    ));
                                    return Err(EvalErr::UknownErr);
                                }
                            }
                        }
                        ExprIdentifier::Fn(_) => todo!(),
                    }
                }

                match current_type {
                    ExprIdentifier::Variable(_) => {
                        unreachable!()
                    }
                    ExprIdentifier::Struct(struct_type) => {
                        if is_variable {
                            return Ok(ExprIdentifier::Variable(Type_::Ident(
                                struct_type.name.0.clone(),
                            )));
                        }
                        return Ok(ExprIdentifier::Struct(struct_type));
                    }
                    ExprIdentifier::Enum(enum_type) => {
                        if is_variable {
                            return Ok(ExprIdentifier::Variable(Type_::Ident(
                                enum_type.name.0.clone(),
                            )));
                        }
                        return Ok(ExprIdentifier::Enum(enum_type));
                    }
                    ExprIdentifier::Fn(_) => todo!(),
                    ExprIdentifier::Type(t) => {
                        if is_variable {
                            return Ok(ExprIdentifier::Variable(t));
                        }
                        return Ok(ExprIdentifier::Type(t));
                    }
                }
            }
            _ => {
                errors.push(Rich::custom(*expr_span, "Expected identifier"));
                Err(EvalErr::UknownErr)
            }
        }
    }

    fn eval_expr<'src>(
        &self,
        (expr, expr_span): &(Expr, SimpleSpan),
        errors: &mut Vec<Rich<'src, Token<'src>, SimpleSpan<usize, ()>>>,
    ) -> Result<Type_, EvalErr> {
        match expr {
            Expr::Value(value) => match value {
                _Value::Bool(_) => Ok(Type_::Ident("bool".into())),
                _Value::Num(_) => Ok(Type_::Ident("int".into())),
                _Value::Str(_) => Ok(Type_::Ident("str".into())),
                _Value::List(values) => {
                    let mut first_value = None;
                    let mut size = 0;
                    for value in values {
                        size += 1;
                        let value = self
                            .eval_expr(&(Expr::Value(value.clone()), expr_span.clone()), errors)?;
                        if first_value == None {
                            first_value = Some(value);
                        }
                    }
                    Ok(Type_::Array {
                        inner_type: Box::new((
                            first_value.unwrap_or(Type_::NoType),
                            expr_span.clone(),
                        )),
                        size,
                    })
                }
                _Value::None => Ok(Type_::None),
                _ => unreachable!(),
            },
            Expr::List(items) => {
                let mut first_value = None;
                for value in items {
                    let value = self.eval_expr(&(value), errors)?;
                    if first_value == None {
                        first_value = Some(value);
                    } else if let Some(ref v) = first_value {
                        if v != &value {
                            let err = format!(
                                "Types are not same: ({}), ({})",
                                &v.to_string(),
                                &value.to_string()
                            );
                            errors.push(Rich::custom(*expr_span, err));
                        }
                    }
                }
                Ok(Type_::Array {
                    inner_type: Box::new((first_value.unwrap_or(Type_::NoType), expr_span.clone())),
                    size: 0,
                })
            }
            Expr::Local(_) | Expr::Pointer(_) => {
                let type_ = self
                    .eval_identifier(&(expr.clone(), expr_span.clone()), errors)?
                    .to_type();
                return Ok(type_);
            }
            Expr::Object { .. } => {
                let t = self
                    .eval_identifier(&(expr.clone(), expr_span.clone()), errors)?
                    .to_type();
                return Ok(t);
            }
            Expr::ObjectInstance { type_, fields } => {
                self.state.borrow_mut().push_front(ExprState::InObject);
                let type_ = self.eval_expr(&(*type_.clone(), *expr_span), errors)?;
                // type_ can be only struct or tagged enum
                let fields_scope = fields.1.clone();
                if let Type_::Ident(ref struct_name) = type_ {
                    let id = self.get_identifier(
                        errors,
                        struct_name.clone(),
                        fields_scope.clone(),
                        true,
                    )?;
                    match id {
                        ExprIdentifier::Struct(struct_type) => {
                            let types = self.add_ids_in_object_scope(
                                *expr_span,
                                fields_scope,
                                &struct_type.fields,
                            );

                            return self.eval_object(
                                fields,
                                errors,
                                *expr_span,
                                struct_name.clone(),
                                types,
                                type_,
                            );
                        }
                        ExprIdentifier::Enum(ref _en) => {
                            let state2 = self.state.borrow();
                            let Some(ExprState::Object(fields2)) = state2.front() else {
                                return Err(EvalErr::UknownErr);
                            };

                            // self.eval_object( fields_scope, fields2)?;
                            let types =
                                self.add_ids_in_object_scope(*expr_span, fields_scope, fields2);
                            drop(state2);

                            return self.eval_object(
                                fields,
                                errors,
                                *expr_span,
                                struct_name.clone(),
                                types,
                                type_,
                            );
                        }
                        _ => unreachable!(),
                    }
                }
                if let Type_::Ident(struct_name) = type_ {
                    let expr_state = self
                        .state
                        .borrow()
                        .clone()
                        .front()
                        .unwrap_or_default()
                        .clone();
                    match expr_state {
                        ExprState::Struct(struct_type) => {
                            let mut blocks = self.all_blocks.borrow_mut();
                            blocks.add_block(fields.1.clone());
                            for arg in &struct_type.fields {
                                blocks.add_variable(Variable {
                                    name: (arg.name.clone(), fields_scope.clone()),
                                    value: (Expr::Empty, fields_scope.clone()),
                                    type_: Some(arg.type_.clone()),
                                });
                            }
                            drop(blocks);
                            let _ = self.eval_expr(&*fields, errors);
                            let def = HashMap::default();
                            let blocks = self.all_blocks.borrow();
                            let all_fields = blocks
                                .get_scope(fields.1.clone())
                                .map(|item| &item.identifiers)
                                .unwrap_or(&def);
                            for (_, var) in all_fields {
                                if var.value.0 == Expr::Empty {
                                    errors.push(Rich::custom(
                                        *expr_span,
                                        format!(
                                            "Field {} for `{}` is not initialized.",
                                            var.name.0.to_string(),
                                            // var.type_.clone().unwrap_or(Type_::NoType).to_string(),
                                            struct_name
                                        ),
                                    ))
                                }
                            }
                            drop(blocks);
                            self.all_blocks.borrow_mut().exit_scope();
                            // self.state.borrow_mut().pop_front();
                            return Ok(Type_::Ident(struct_type.name.0.clone()));
                        }
                        _ => {
                            return Err(EvalErr::UknownErr);
                        }
                    }
                } else {
                    return Err(EvalErr::UknownErr);
                }
            }
            Expr::Call {
                object,
                parameters: (parameters, parameters_span),
                next_expr: _,
                ..
            } => {
                self.state.borrow_mut().push_front(ExprState::Call);
                let return_type = self.eval_expr(object, errors)?;
                let state2 = self.state.borrow();
                let Some(ExprState::Fn(args)) = state2.front() else {
                    return Err(EvalErr::UknownErr);
                };
                if args.len() > parameters.len() {
                    errors.push(Rich::custom(*parameters_span, "Not enough parameters."));
                } else if args.len() < parameters.len() {
                    errors.push(Rich::custom(*parameters_span, "Too many parameters."));
                    return Err(EvalErr::UknownErr);
                }

                for (i, parameter) in parameters.iter().enumerate() {
                    let par_type = self.eval_expr(&parameter.clone(), errors)?;
                    if &par_type != &args[i].type_ {
                        errors.push(Rich::custom(
                            *parameters_span,
                            format!(
                                "Wrong argument supplied({}). Expected ({}).",
                                par_type.to_string(),
                                args[i].type_.to_string()
                            ),
                        ));
                        return Err(EvalErr::UknownErr);
                    }
                }
                drop(state2);
                self.state.borrow_mut().pop_front();
                self.state.borrow_mut().pop_front();
                return Ok(return_type.clone());
            }
            Expr::Block(body) => {
                self.eval_expressions((body.clone(), *expr_span), errors)?;
                Ok(Type_::NoType)
            }

            Expr::Not(object) => {
                let object_type = self.eval_expr(&object, errors)?;
                Ok(object_type)
            }

            Expr::Binary(left, _, right) => {
                let span = Span::new((), left.1.start..right.1.end);
                let left = self.eval_expr(&left, errors)?;
                let right = self.eval_expr(&right, errors)?;
                if left != right {
                    errors.push(Rich::custom(
                        span,
                        format!(
                            "Types are not same: ({}), ({})",
                            left.to_string(),
                            right.to_string()
                        ),
                    ));
                    return Err(EvalErr::UknownErr);
                }
                Ok(Type_::Ident("bool".into()))
            }

            Expr::Then(block1, block2) => {
                self.eval_expr(&block1, errors)?;
                self.eval_expr(&block2, errors)?;
                Ok(Type_::NoType)
            }

            Expr::If { cond, block } => {
                let cond_span = cond.1.clone();
                let cond = self.eval_expr(cond, errors)?;
                if cond != Type_::Ident("bool".into()) {
                    errors.push(Rich::custom(
                        cond_span,
                        "If condition should have `bool` value.",
                    ));
                    return Err(EvalErr::UknownErr);
                }

                let main_scope = self.all_blocks.borrow().scope();
                let if_stm = self.all_blocks.borrow_mut().add_block(block.1.clone());
                let ifstm = IfStatement {
                    main_scope,
                    if_stm: if_stm,
                    elif_stms: vec![],
                    else_stm: None,
                };
                self.ifstms.borrow_mut().add_if(ifstm);
                let _block = self.eval_expr(block, errors);
                self.all_blocks.borrow_mut().exit_scope();
                Ok(cond)
            }
            Expr::Elif { cond, block } => {
                let cond_span = cond.1.clone();
                let cond = self.eval_expr(cond, errors)?;
                if cond != Type_::Ident("bool".into()) {
                    errors.push(Rich::custom(
                        cond_span,
                        "If condition should have `bool` value.",
                    ));
                    return Err(EvalErr::UknownErr);
                }

                let main_scope = self.all_blocks.borrow().scope();
                let elifstm = self.all_blocks.borrow_mut().add_block(block.1.clone());

                let blocks = self.all_blocks.borrow();
                drop(blocks);
                self.ifstms.borrow_mut().add_elif(elifstm, main_scope);

                let _block = self.eval_expr(block, errors);
                self.all_blocks.borrow_mut().exit_scope();
                Ok(cond)
            }

            Expr::Else { block } => {
                let main_scope = self.all_blocks.borrow().scope();
                let elsestm = self.all_blocks.borrow_mut().add_block(block.1.clone());

                let blocks = self.all_blocks.borrow();
                drop(blocks);

                self.ifstms.borrow_mut().add_else(elsestm, main_scope);
                let _block = self.eval_expr(block, errors);
                self.all_blocks.borrow_mut().exit_scope();
                Ok(Type_::NoType)
            }

            Expr::Continue => {
                let mut loop_ = false;
                for i in self.state.borrow().iter() {
                    if i == &ExprState::ForLoop {
                        loop_ = true;
                        break;
                    }
                }
                if !loop_ {
                    errors.push(Rich::custom(
                        *expr_span,
                        "Keyword `continue` not allowed here.",
                    ));
                    return Err(EvalErr::UknownErr);
                }
                Ok(Type_::NoType)
            }
            Expr::Break => {
                let mut loop_ = false;
                for i in self.state.borrow().iter() {
                    if i == &ExprState::ForLoop {
                        loop_ = true;
                        break;
                    }
                }
                if !loop_ {
                    errors.push(Rich::custom(
                        *expr_span,
                        "Keyword `break` not allowed here.",
                    ));
                    return Err(EvalErr::UknownErr);
                }
                Ok(Type_::NoType)
            }
            Expr::PatternMatching { pattern, arms } => {
                let mut types = vec![];
                let err = errors.len();
                self.pattern_variables.borrow_mut().clear();
                for value in pattern {
                    let pattern_type = self.eval_expr(&value, errors)?;
                    if &pattern_type == &Type_::NoType {
                        errors.push(Rich::custom(value.1.clone(), "Not allowed value."));
                    }
                    types.push(pattern_type);
                }
                self.match_stack.borrow_mut().clear();
                if err != errors.len() {
                    return Err(EvalErr::PatternMatchNotAllowed);
                }
                for arm in arms {
                    self.match_stack
                        .borrow_mut()
                        .push_front(MatchTypeState::Types(types.clone()));
                    let _ = self.eval_expr(arm, errors)?;
                }
                Ok(Type_::NoType)
            }
            Expr::PatternMatchArm {
                arm: (arm, arm_span),
                body,
            } => {
                let mut _types2 = None;
                if let Some(MatchTypeState::Types(types)) = self.match_stack.borrow().front() {
                    if types.len() != arm.len() {
                        return Err(EvalErr::PatternCount {
                            expected: types.len(),
                            found: arm.len(),
                            span: *arm_span,
                        });
                    }
                    _types2 = Some(types.clone());
                } else {
                    unreachable!();
                }
                let mut index = 0;
                let types = _types2.unwrap();
                self.match_stack.borrow_mut().clear();

                for (pattern, pattern_span) in arm {
                    let Some(type_) = types.get(index) else {
                        break;
                    };
                    self.match_stack
                        .borrow_mut()
                        .push_front(MatchTypeState::Type_(type_.clone()));
                    self.match_meta.borrow_mut().clear();

                    let type2 = self.eval_match_pattern(*pattern_span, pattern, errors)?;
                    if self.match_stack.borrow().len() != 0 {
                        return Err(EvalErr::UknownErr);
                    } else {
                        self.match_meta.borrow_mut().clear();
                    }
                    if type_ != &type2 {
                        return Err(EvalErr::WrongPatternType {
                            type1: type_.clone(),
                            type2: type2,
                            span: *pattern_span,
                        });
                    }
                    index += 1;
                }
                self.match_meta.borrow_mut().clear();
                self.match_stack.borrow_mut().clear();

                let mut blocks = self.all_blocks.borrow_mut();
                blocks.add_block(body.1);
                let vars = self.pattern_variables.borrow();
                vars.iter().for_each(|item| {
                    blocks.add_variable(item.clone());
                });
                drop(vars);
                drop(blocks);
                self.pattern_variables.borrow_mut().clear();
                let body = self.eval_expr(body, errors)?;
                self.all_blocks.borrow_mut().exit_scope();
                Ok(body)
            }
            Expr::EndStm => Ok(Type_::NoType),
            Expr::Question { object, block } => {
                let to_unwrap = self.eval_expr(&object, errors)?;
                if let Type_::OptionalType { name, .. } = to_unwrap {
                    match block.0 {
                        Expr::Block(_) => {
                            let main_span = block.1.clone();
                            let new_type = name.0.clone();
                            let object_str = self.last_object.borrow().clone();
                            let main_scope =
                                self.all_blocks.borrow_mut().add_block(block.1.clone());
                            let _block = self.eval_expr(block, errors)?;
                            self.all_blocks.borrow_mut().exit_scope();
                            let changes = self.changes.borrow();
                            let changes_iter = changes.history.iter();
                            let mut changes = vec![];
                            for change in changes_iter {
                                if &change.name == &object_str {
                                    if change.type_ == Type_::None
                                        && change.span.end >= main_span.start
                                        && change.span.end <= main_span.end
                                    {
                                        errors.push(Rich::custom(
                                            change.span,
                                            "Value cannot be None",
                                        ));
                                        continue;
                                    }
                                    changes.push(change);
                                }
                            }
                            let mut hm = HashMap::new();
                            if changes.len() == 0 {
                                let span = self.all_blocks.borrow().get_span(main_scope).unwrap();
                                let span = self.fix_span(span);
                                errors.push(Rich::custom(
                                    span,
                                    format!("Object {} is not updated.", object_str),
                                ));
                                return Err(EvalErr::UknownErr);
                            }
                            for change in changes {
                                self.in_if(change.scope, &mut hm);
                            }
                            let mut err = false;
                            for (_key, if_) in hm {
                                if !if_.if_ {
                                    let span =
                                        self.all_blocks.borrow().get_span(if_.scope).unwrap();
                                    errors.push(Rich::custom(
                                        self.fix_span(span),
                                        format!("Object {} is not updated.", object_str),
                                    ));
                                    err = true;
                                } else if !if_.elif_.len() == if_.expected_elif_len {
                                    let span =
                                        self.all_blocks.borrow().get_span(if_.scope).unwrap();
                                    errors.push(Rich::custom(
                                        span,
                                        "Not all elif blocks are covered",
                                    ));
                                    err = true;
                                } else if !if_.else_ {
                                    errors.push(Rich::custom(
                                        self.fix_span(block.1),
                                        "Else block not covered.",
                                    ));
                                    err = true;
                                }
                            }
                            if err {
                                return Err(EvalErr::UknownErr);
                            }
                            let fields = object_str.split(".").collect::<Vec<_>>();
                            let mut var = false;
                            let mut current_type = Type_::NoType;
                            let len = fields.len();
                            if !object_str.contains(&'.') {
                                self.all_blocks
                                    .borrow_mut()
                                    .change_type(ArcStr::from(object_str), new_type.clone());
                                return Ok(Type_::NoType);
                            }
                            self.opts.borrow_mut().insert(object_str.into());
                            // let mut structs = vec![];
                            // for (i, field) in fields.iter().enumerate() {
                            //     if !var {
                            //         let t = self
                            //             .all_blocks
                            //             .borrow()
                            //             .get_type(ArcStr::from(*field))
                            //             .unwrap();
                            //         var = true;
                            //         current_type = t;
                            //         continue;
                            //     }
                            //     let struct_ = self.get_struct_or_enum(current_type.clone())?;
                            //     let ExprIdentifier::Struct(item) = struct_ else {
                            //         return Err(EvalErr::UknownErr);
                            //     };
                            //     let mut field_exist = false;
                            //     for i in &item.fields.clone() {
                            //         if i.name == ArcStr::from(*field) {
                            //             field_exist = true;
                            //             current_type = i.type_.clone();
                            //             let struct_type = item.clone();
                            //             structs.push((struct_type, i.name.clone()));
                            //         }
                            //     }
                            //     if !field_exist {
                            //         unreachable!()
                            //     }
                            // }
                            return Ok(Type_::NoType);
                        }
                        Expr::EndStm => {
                            return Ok(Type_::NoType);
                        }
                        _ => {
                            let new_type = self.eval_expr(block, errors)?;
                            if let Type_::OptionalType { .. } = new_type {
                                errors.push(Rich::custom(
                                    block.1.clone(),
                                    format!("Expected different type({}).", name.0.to_string()),
                                ));
                                return Err(EvalErr::UknownErr);
                            }
                            if &new_type == &name.0 {
                                return Ok(new_type);
                            }

                            errors.push(Rich::custom(
                                block.1.clone(),
                                format!("Expected different type({}).", name.0.to_string()),
                            ));
                            return Err(EvalErr::UknownErr);
                        }
                    }
                } else {
                    errors.push(Rich::custom(
                        object.1,
                        format!("Expected optional type, got {}. ", to_unwrap.to_string()),
                    ));
                }
                //
                Err(EvalErr::UknownErr)
            }
            _ => Err(EvalErr::UknownErr),
        }
    }

    pub fn fix_span(&self, span: Span) -> Span {
        if span.start > span.end {
            return Span::new((), span.end..span.start);
        }
        return span;
    }

    pub fn type_exist(&self, some_type: &Type_) -> bool {
        match some_type {
            Type_::NoType => true,
            Type_::None => true,
            Type_::Ident(arc_str) => {
                self.my_types.contains(arc_str) || self.builtin_types.contains(arc_str)
            }
            Type_::SimpleType { name, .. }
            | Type_::OptionalType { name, .. }
            | Type_::Array {
                inner_type: name, ..
            } => self.type_exist(&name.0),
            Type_::Map {
                key: name1,
                value: name2,
            }
            | Type_::ResultType {
                name: name1,
                error_type: name2,
                ..
            } => self.type_exist(&name1.0) && self.type_exist(&name2.0),
            Type_::MultipleValues(items) => {
                for type_ in items {
                    if !self.type_exist(type_) {
                        return false;
                    }
                }
                return true;
            }
            Type_::Placeholder(_) => false,
        }
        // self.builtin_types.contains(some_type)
    }

    fn initialize_variable<'src>(
        &self,
        (idents, idents_span): Spanned<Vec<(Expr, SimpleSpan)>>,
        (types, types_span): Spanned<Vec<(Type_, SimpleSpan)>>,
        (values, values_span): Spanned<Vec<(Expr, SimpleSpan)>>,
        errors: &mut Vec<Rich<'src, Token<'src>, SimpleSpan<usize, ()>>>,
        is_assignment: bool,
    ) -> Result<(), EvalErr> {
        for (type_, span) in &types {
            if self.type_exist(type_) == false {
                errors.push(Rich::custom(
                    *span,
                    format!("Unknown type: {}.", type_.to_string()),
                ));
            }
        }

        match (idents.len(), values.len(), types.len()) {
            (idents, _, types) if types > 1 && types > idents => {
                errors.push(Rich::custom(
                    types_span,
                    format!("Too many types ({}).", types),
                ));
                return Err(EvalErr::UknownErr);
            }
            (idents, _, types) if types > 1 && types < idents => {
                errors.push(Rich::custom(
                    types_span,
                    format!("Not enough types ({}).", types),
                ));
                return Err(EvalErr::UknownErr);
            }
            (idents, values, _) if idents > 1 && values > idents => {
                errors.push(Rich::custom(
                    values_span,
                    format!("Too many values ({}) to unpack.", values),
                ));
                return Err(EvalErr::UknownErr);
            }
            (1, values, _) if values > 1 => {
                errors.push(Rich::custom(
                    values_span,
                    format!("Too many values ({}) to unpack.", values),
                ));
                return Err(EvalErr::UknownErr);
            }
            (idents, values, _) if idents > 1 && values > 1 && idents > values => {
                errors.push(Rich::custom(
                    idents_span,
                    format!("Too many identifiers ({}).", idents),
                ));
                return Err(EvalErr::UknownErr);
            }
            (_, 0, ts) => {
                // ts is always bigger than 0
                for (i, (ident, ident_span)) in idents.iter().enumerate() {
                    let ident = ident.variable_name()?;
                    let type_index = if ts == 1 { 0 } else { i };
                    let mut blocks = self.all_blocks.borrow_mut();
                    blocks.add_variable(Variable {
                        name: (ident.clone(), *ident_span),
                        value: (Expr::Empty, *ident_span),
                        type_: Some(types[type_index].0.clone()),
                    });
                }
                return Ok(());
            }

            (ids, vals, ts) => {
                for (i, (value, value_span)) in values.iter().enumerate() {
                    let value_type;
                    match self.eval_expr(&(value.clone(), *value_span), errors) {
                        Ok(v) => value_type = v,
                        Err(e) => {
                            errors.push(Rich::custom(*value_span, e.to_string()));
                            continue;
                        }
                    };
                    let err = self
                        .state
                        .borrow()
                        .front()
                        .is_some_and(|front| match front {
                            ExprState::Execution(_, _) => true,
                            _ => false,
                        });
                    if err {
                        errors.push(Rich::custom(*value_span, "Function is not executed."));
                        return Err(EvalErr::UknownErr);
                    }
                    self.state.borrow_mut().pop_front();
                    match value_type {
                        Type_::MultipleValues(function_type) => {
                            if i != 0 || vals != 1 {
                                errors.push(Rich::custom(
                                                *value_span,
                                                "Function that returns multiple values must be only expression in assignment." ,
                                            ));
                                return Err(EvalErr::UknownErr);
                            } else if function_type.len() != ids {
                                errors.push(Rich::custom(
                                                *value_span,
                                                format!("Number of return values({}) in function is not same as number of identifiers({}).", function_type.len(), ids),
                                            ));
                                return Err(EvalErr::UknownErr);
                            } else if function_type.len() != ids {
                                errors.push(Rich::custom(
                                                *value_span,
                                                format!("Number of return values({}) in function is not same as number of identifiers({}).", function_type.len(), ids),
                                            ));
                                return Err(EvalErr::UknownErr);
                            }

                            for (i, type_) in function_type.iter().enumerate() {
                                let Some(ident) = idents.get(i) else {
                                    continue;
                                };
                                let _ = self.assign_variable(
                                    i,
                                    type_,
                                    ident,
                                    is_assignment,
                                    *value_span,
                                    ts,
                                    &types,
                                    &values,
                                    errors,
                                );
                            }
                            return Ok(());
                        }
                        value_type => {
                            if ids != vals {
                                errors.push(Rich::custom(
                                    idents_span,
                                    &format!(
                                        "assignment mismatch: {} variables but {} value",
                                        ids, vals
                                    ),
                                ));
                            }
                            let Some(ident) = idents.get(i) else {
                                continue;
                            };
                            let _ = self.assign_variable(
                                i,
                                &value_type,
                                ident,
                                is_assignment,
                                *value_span,
                                ts,
                                &types,
                                &values,
                                errors,
                            )?;
                        }
                    }
                }
                return Ok(());
            }
        }
    }

    fn assign_variable<'src>(
        &self,
        i: usize,
        type_: &Type_,
        ident: &(Expr, SimpleSpan),
        is_assignment: bool,
        value_span: SimpleSpan,
        ts: usize,
        types: &Vec<(Type_, SimpleSpan<usize, ()>)>,
        values: &Vec<(Expr, SimpleSpan<usize, ()>)>,
        errors: &mut Vec<Rich<'src, Token<'src>, SimpleSpan<usize, ()>>>,
    ) -> Result<Type_, EvalErr> {
        let mut var_name = ident.0.variable_name()?;
        let is_object = ident.0.is_object() as bool;
        self.state.borrow_mut().push_front(ExprState::IgnoreUnknown);
        self.last_object.borrow_mut().clear();
        let mut var_type = self.eval_expr(&ident.clone(), errors).unwrap_or_default();
        let lo: ArcStr = self.last_object.borrow().clone().into();
        if self.opts.borrow().contains(&lo) {
            let Type_::OptionalType { name, .. } = var_type else {
                unreachable!()
            };
            var_type = name.0.clone();
        }
        self.state.borrow_mut().pop_front();
        let type_index = if ts == 1 || ts == 0 { 0 } else { i };
        self.state.borrow_mut().pop_front();
        if is_assignment {
            if var_type == Type_::NoType {
            } else if var_type != type_.clone() {
                if type_.is_opt(&var_type) {
                } else {
                    errors.push(Rich::custom(
                        value_span,
                        format!("Expected different type({}).", var_type.to_string()),
                    ));
                    return Err(EvalErr::UknownErr);
                }
            }
        }
        if ts >= 1 && &types[type_index].0 != type_ {
            errors.push(Rich::custom(value_span, "Expected different type."));
            return Err(EvalErr::UknownErr);
        }

        let mut block = self.all_blocks.borrow_mut();
        if is_object {
            var_name = self.last_object.borrow().to_string().into();
        }
        let mut variable = Variable {
            name: (var_name.clone(), ident.1.clone()),
            value: values[type_index].clone(),
            type_: Some(type_.clone()),
        };
        let state = VariableState {
            name: var_name.clone(),
            type_: type_.clone(),
            expected_type: var_type,
            span: value_span,
            scope: block.scope(),
        };
        if ts >= 1 {
            if type_ == &Type_::None {
                let type_ = types[type_index].0.clone();
                variable.type_ = Some(type_.clone());
            }
        }

        block.add_variable(variable);
        self.changes.borrow_mut().history.push(state);

        return Ok(type_.clone());
    }

    pub fn get_struct_or_enum(&self, ident: Type_) -> Result<ExprIdentifier, EvalErr> {
        let ident = ident.to_ident();
        let ident_str: ArcStr = ident.to_string().into();
        if let Some(declaration) = self.declarations.get(&ident_str) {
            match declaration {
                Declaration::Struct(struct_type) => Ok(ExprIdentifier::Struct(struct_type.clone())),
                Declaration::Enum(enum_type) => Ok(ExprIdentifier::Enum(enum_type.clone())),
                _ => return Err(EvalErr::UknownErr),
            }
        } else {
            match ident {
                Type_::ResultType {
                    name, error_type, ..
                } => {
                    let name = self.get_struct_or_enum(name.0.to_ident());
                    match name {
                        Ok(id) => Ok(id),
                        Err(_) => self.get_struct_or_enum(error_type.0.to_ident()),
                    }
                }
                _ => Err(EvalErr::UknownErr),
            }
        }
    }

    pub fn get_identifier<'src>(
        &self,
        errors: &mut Vec<Rich<'src, Token<'src>, SimpleSpan<usize, ()>>>,
        ident: ArcStr,
        span: Span,
        is_opt: bool,
    ) -> Result<ExprIdentifier, EvalErr> {
        if let Some(declaration) = self.declarations.get(&ident) {
            match declaration {
                Declaration::Func(func) => {
                    let mut is_call = false;
                    self.state
                        .borrow()
                        .front()
                        .inspect(|front| is_call = front == &&ExprState::Call);
                    if is_call {
                        self.state
                            .borrow_mut()
                            .push_front(ExprState::Fn(func.parameters.clone()));
                        return Ok(ExprIdentifier::Fn(func.return_value.clone()));
                    }
                    return Err(EvalErr::FunctionNotExecuted(ident.clone()));
                }
                Declaration::Struct(struct_type) => {
                    return Ok(ExprIdentifier::Struct(struct_type.clone()));
                }
                Declaration::Enum(enum_type) => {
                    return Ok(ExprIdentifier::Enum(enum_type.clone()));
                }
                _ => {
                    errors.push(Rich::custom(
                        span,
                        format!("Unknown identifier: `{}`", ident),
                    ));
                    return Err(EvalErr::IdentifierNotFound(ident.clone()));
                }
            }
        } else if let Some(type_) = self.builtin_types.iter().find(|item| item == &&ident) {
            let mut type_ = Type_::Ident(type_.clone());
            if is_opt {
                type_ = Type_::OptionalType {
                    name: Box::new((type_, Span::default())),
                    is_pointer: false,
                    for_fn: false,
                }
            }
            return Ok(ExprIdentifier::Type(type_));
        }
        self.state.borrow().front().inspect(|front| {
            if front == &&ExprState::ReportUnknown {
                errors.push(Rich::custom(
                    span,
                    format!("Unknown identifier: `{}`", ident),
                ));
            }
        });
        return Err(EvalErr::IdentifierNotFound(ident.clone()));
    }

    fn add_ids_in_object_scope(
        &self,
        main_scope: SimpleSpan,
        variable_scope: SimpleSpan,
        fields2: &[Identifier],
    ) -> HashMap<ArcStr, Option<Type_>> {
        let mut blocks = self.all_blocks.borrow_mut();
        blocks.add_block(variable_scope);
        let mut types = HashMap::new();
        for arg in fields2 {
            blocks.add_variable(Variable {
                name: (arg.name.clone(), main_scope.clone()),
                value: (Expr::Empty, main_scope.clone()),
                type_: Some(arg.type_.clone()),
            });
            types.insert(arg.name.clone(), Some(arg.type_.clone()));
        }
        types
    }

    fn eval_object<'src>(
        &self,
        fields: &(Expr, SimpleSpan<usize, ()>),
        errors: &mut Vec<Rich<'src, Token<'src>, SimpleSpan<usize, ()>>>,
        expr_span: SimpleSpan<usize, ()>,
        struct_name: ArcStr,
        types: HashMap<ArcStr, Option<Type_>>,
        type_: Type_,
    ) -> Result<Type_, EvalErr> {
        let _ = self.eval_expr(&*fields, errors);
        let def = HashMap::default();
        let blocks = self.all_blocks.borrow();
        let all_fields = blocks
            .get_scope(fields.1.clone())
            .map(|item| &item.identifiers)
            .unwrap_or(&def);
        let mut err = false;

        for (name, var) in all_fields {
            if var.value.0 == Expr::Empty {
                err = true;
                errors.push(Rich::custom(
                    expr_span,
                    format!(
                        "Field {} for `{}` is not initialized.",
                        var.name.0.to_string(),
                        // var.type_.clone().unwrap_or(Type_::NoType).to_string(),
                        struct_name
                    ),
                ))
            } else if let Some(t) = types.get(name) {
                if &var.type_ != t {
                    err = true;
                    let msg = format!(
                        "Expected different type({}).",
                        &t.clone().unwrap_or_default().to_string()
                    );
                    errors.push(Rich::custom(var.name.1.clone(), msg));
                }
            }
        }

        drop(blocks);
        self.all_blocks.borrow_mut().exit_scope();
        if err {
            return Err(EvalErr::UknownErr);
        }

        return Ok(type_);
    }

    fn eval_match_pattern<'src>(
        &self,
        expr_span: SimpleSpan<usize, ()>,
        match_value: &MatchValue,
        errors: &mut Vec<Rich<'src, Token<'src>>>,
    ) -> Result<Type_, EvalErr> {
        match match_value {
            MatchValue::Identifier((field, _field_span)) => {
                let state = self.match_stack.borrow();
                let front = state.front();
                let Some(MatchTypeState::Type_(type_)) = front else {
                    return Err(EvalErr::UknownErr);
                };
                let type_ = type_.clone();
                let variable_name = field.clone();
                return match self.get_struct_or_enum(type_.clone()) {
                    Ok(ExprIdentifier::Enum(enum_type)) => {
                        drop(state);

                        for member in &enum_type.members {
                            if &member.name() == field {
                                match member {
                                    EnumMember::Unnamed {
                                        name,
                                        span: _,
                                        type_: expected_type,
                                    } => {
                                        let isunnamed =
                                            self.match_meta.borrow().front().is_some_and(|meta| {
                                                match meta {
                                                    MatchMeta::InUnnamedEnum => true,
                                                    _ => false,
                                                }
                                            });
                                        if !isunnamed {
                                            return Err(EvalErr::EnumError(
                                                type_.to_string().into(),
                                                name.clone(),
                                                Some(expr_span),
                                            ));
                                        }

                                        let mut state = self.match_stack.borrow_mut();
                                        let expected_type = expected_type.clone();
                                        state.pop_front();
                                        state.push_front(MatchTypeState::Type_(
                                            expected_type.clone(),
                                        ));
                                        let mut meta = self.match_meta.borrow_mut();
                                        meta.pop_front();
                                        meta.push_front(MatchMeta::UnnamedEnum {
                                            enum_: type_.to_string().into(),
                                            member: name.clone(),
                                            type_: expected_type,
                                        });
                                        return Ok(type_.clone());
                                    }
                                    EnumMember::Basic { name, .. } => {
                                        self.match_stack.borrow_mut().pop_front();
                                        let err =
                                            self.match_meta.borrow().front().is_some_and(|meta| {
                                                match meta {
                                                    MatchMeta::InUnnamedEnum => true,
                                                    _ => false,
                                                }
                                            });
                                        if err {
                                            self.match_meta.borrow_mut().clear();
                                            return Err(EvalErr::EnumIsNotUnnamed {
                                                name: enum_type.name.0.clone(),
                                                member: name.clone(),
                                                span: expr_span,
                                            });
                                        }
                                        return Ok(type_.clone());
                                    }
                                    EnumMember::Named { name, fields, .. } => {
                                        let named =
                                            self.match_meta.borrow().front().is_some_and(|meta| {
                                                match meta {
                                                    MatchMeta::Named => true,
                                                    _ => false,
                                                }
                                            });
                                        if !named {
                                            return Err(EvalErr::EnumIsNotNamed {
                                                name: type_.to_string().into(),
                                                member: name.clone(),
                                                span: expr_span,
                                            });
                                        }
                                        self.match_stack.borrow_mut().pop_front();
                                        self.match_meta
                                            .borrow_mut()
                                            .push_front(MatchMeta::NamedEnumFields(fields.clone()));
                                    }
                                }
                            }
                        }
                        self.match_stack.borrow_mut().pop_front();
                        self.add_pattern_variable(variable_name, type_.clone(), expr_span, errors);
                        return Ok(Type_::Placeholder(Box::new(type_.clone())));
                    }
                    Ok(ExprIdentifier::Struct(struct_type)) => {
                        let named =
                            self.match_meta
                                .borrow()
                                .front()
                                .is_some_and(|meta| match meta {
                                    MatchMeta::Named => true,
                                    _ => false,
                                });
                        if !named {
                            return Err(EvalErr::EnumIsNotNamed {
                                name: type_.to_string().into(),
                                member: struct_type.name.0.clone(),
                                span: expr_span,
                            });
                        }

                        drop(state);
                        self.match_stack.borrow_mut().pop_front();
                        self.match_meta
                            .borrow_mut()
                            .push_front(MatchMeta::NamedEnumFields(struct_type.fields.clone()));
                        return Ok(type_);
                    }
                    _ => {
                        drop(state);
                        self.match_stack.borrow_mut().pop_front();
                        self.add_pattern_variable(variable_name, type_.clone(), expr_span, errors);

                        Ok(Type_::Placeholder(Box::new(type_)))
                    }
                };
            }
            MatchValue::InlineExpr(expr) => {
                let type_ = self.eval_expr(expr, errors)?;
                self.match_stack.borrow_mut().pop_front();
                return Ok(type_);
            }

            MatchValue::UnnamedEnum { ident, field } => {
                self.match_meta
                    .borrow_mut()
                    .push_front(MatchMeta::InUnnamedEnum);
                let ident = self.eval_match_pattern(expr_span, ident, errors)?;
                let field = self.eval_match_pattern(expr_span, field, errors)?;
                let meta = self.match_meta.borrow();
                let front = meta.front().ok_or(EvalErr::UknownErr)?;
                match front {
                    MatchMeta::UnnamedEnum {
                        enum_: _,
                        member: _,
                        type_,
                    } => {
                        if type_ != &field {
                            return Err(EvalErr::WrongPatternType {
                                type1: type_.clone(),
                                type2: field,
                                span: expr_span,
                            });
                        }
                    }
                    MatchMeta::None => {}
                    MatchMeta::InUnnamedEnum => todo!(),
                    MatchMeta::Named => todo!(),
                    MatchMeta::NamedEnumFields(_) => todo!(),
                }
                drop(meta);
                self.match_meta.borrow_mut().pop_front();
                self.match_stack.borrow_mut().pop_front();

                return Ok(ident);
            }

            MatchValue::Object { ident, fields } => {
                self.match_meta.borrow_mut().push_front(MatchMeta::Named);
                let ident = self.eval_match_pattern(ident.1.clone(), &ident.0, errors)?;
                let mut meta = self.match_meta.borrow_mut();
                let Some(MatchMeta::NamedEnumFields(expected_fields)) = meta.pop_front() else {
                    return Err(EvalErr::UknownErr);
                };
                meta.pop_front();
                drop(meta);
                let mut skip_rest = false;
                for ((field, field_span), defined_field) in fields {
                    let MatchValue::Field((name, name_span)) = field else {
                        unreachable!();
                    };
                    if name == "__" {
                        skip_rest = true;
                        continue;
                    }
                    if skip_rest {
                        return Err(EvalErr::SkipFields(*field_span));
                    }

                    let field2 = expected_fields.iter().find(|item| &item.name == name);
                    match (field2, defined_field) {
                        (Some(identifier), Some(defined_field)) => {
                            self.match_stack
                                .borrow_mut()
                                .push_front(MatchTypeState::Type_(identifier.type_.clone()));
                            let ident2 =
                                self.eval_match_pattern(*field_span, defined_field, errors)?;

                            if &identifier.type_ != &ident2 {
                                return Err(EvalErr::WrongPatternType {
                                    type1: identifier.type_.clone(),
                                    type2: ident2,
                                    span: expr_span,
                                });
                            }
                        }
                        (Some(id), None) => {
                            self.add_pattern_variable(
                                name.clone(),
                                id.type_.clone(),
                                expr_span,
                                errors,
                            );
                        }
                        (None, _) => {
                            return Err(EvalErr::FieldDoesNotExist {
                                name: name.clone(),
                                span: *name_span,
                            });
                        }
                    }
                }
                if !skip_rest && expected_fields.len() != fields.len() {
                    return Err(EvalErr::NotCoveredAllFields {
                        expected: expected_fields.len(),
                        found: fields.len(),
                        span: expr_span.clone(),
                    });
                }
                return Ok(ident);
            }

            _ => {}
        }
        // match match_value {
        //     _ => unreachable!(),
        // }
        todo!()
    }

    fn add_pattern_variable<'src>(
        &self,
        variable_name: ArcStr,
        type_: Type_,
        span: Span,
        errors: &mut Vec<Rich<'src, Token<'src>>>,
    ) {
        if variable_name == "__" {
            return;
        }
        let mut vars = self.pattern_variables.borrow_mut();
        let exist = vars
            .iter()
            .find(|item| item.name.0 == variable_name)
            .is_some();
        if exist {
            errors.push(Rich::custom(
                span,
                format!(
                    "Variable {} is already defined in same pattern",
                    variable_name
                ),
            ));
        }

        vars.push(Variable {
            name: (variable_name, span),
            value: (Expr::Value(_Value::None), span),
            type_: Some(type_),
        });
    }

    pub fn in_if(&self, scope: i32, state: &mut HashMap<i32, IfCheck>) -> Option<()> {
        let ifs_ = self.ifstms.borrow();
        for if_ in ifs_.stms.iter() {
            if if_.if_stm == scope {
                if let Some(if_) = state.get_mut(&scope) {
                    if_.if_ = true;
                } else {
                    let mut check = IfCheck::default();
                    check.if_ = true;
                    check.scope = scope;
                    check.expected_elif_len = if_.elif_stms.len();
                    state.insert(if_.if_stm, check);
                }
                return Some(());
            } else if if_.elif_stms.contains(&scope) {
                if let Some(if_) = state.get_mut(&if_.if_stm) {
                    if !if_.elif_.contains(&scope) {
                        if_.elif_.push(scope);
                    }
                } else {
                    let mut check = IfCheck::default();
                    check.scope = if_.if_stm;
                    check.elif_.push(scope);
                    check.expected_elif_len = if_.elif_stms.len();
                    state.insert(if_.if_stm, check);
                }

                return Some(());
            } else if if_.else_stm.is_some_and(|el| el == scope) {
                if let Some(if_) = state.get_mut(&if_.if_stm) {
                    if_.else_ = true;
                } else {
                    let mut check = IfCheck::default();
                    check.else_ = true;
                    check.scope = if_.if_stm;
                    check.expected_elif_len = if_.elif_stms.len();
                    state.insert(if_.if_stm, check);
                }

                return Some(());
            }
        }
        None
    }
}

fn _is_var_empty<'src>(
    variable: &Variable,
    errors: &mut Vec<Rich<'src, Token<'src>, SimpleSpan<usize, ()>>>,
    expr_span: SimpleSpan,
    ident: ArcStr,
) -> bool {
    if variable.value.0 == Expr::Empty {
        errors.push(Rich::custom(
            expr_span.clone(),
            format!("`{}` is not defined.", ident),
        ));
        true
    } else {
        false
    }
}

pub fn find_duplicates<'a>(
    declarations: Vec<Declaration>,
    declaration: Declaration,
    mut errors: Vec<Rich<'a, char>>,
) {
    let name = declaration.name();
    declarations
        .iter()
        .filter(|item| {
            let i = item.name();
            i.0 == name.0 && i.1 != name.1
        })
        .map(|item| item.name())
        .for_each(|item| {
            errors.push(Rich::custom(
                item.1,
                format!("Same identifier `{}` defined multiple times.", name.0),
            ));
        });
}

fn builtin_types<'a>() -> Vec<ArcStr> {
    let mut types = vec![
        "str".into(),
        "bool".into(),
        "array".into(),
        "map".into(),
        "optional".into(),
        "result".into(),
        "float32".into(),
        "float64".into(),
    ];
    for i in ["int", "uint"] {
        types.push(i.into());
        for j in [8, 16, 32, 64] {
            types.push(format!("{}{}", i, j).into());
        }
        types.push(format!("{}size", i).into());
    }
    types
}

fn add_unknown_types<'a>(
    local_type: Type_,
    span: Span,
    my_types: &Vec<ArcStr>,
    builtin_types: &Vec<ArcStr>,
    unknown_types: &mut HashMap<ArcStr, Span>,
) {
    match local_type {
        Type_::NoType | Type_::None => (),
        Type_::Ident(ident) => {
            if my_types.contains(&ident) || builtin_types.contains(&ident) {
                unknown_types.remove(&ident);
                return;
            }
            unknown_types.insert(ident, span);
        }
        Type_::Array { inner_type, .. } => {
            add_unknown_types(inner_type.0, span, my_types, builtin_types, unknown_types)
        }
        Type_::Map { key, value } => {
            add_unknown_types(key.0, key.1, my_types, builtin_types, unknown_types);
            add_unknown_types(value.0, value.1, my_types, builtin_types, unknown_types);
        }
        Type_::SimpleType { name, .. } => {
            add_unknown_types(name.0, name.1, my_types, builtin_types, unknown_types);
        }
        Type_::OptionalType { name, .. } => {
            add_unknown_types(name.0, name.1, my_types, builtin_types, unknown_types);
        }
        Type_::ResultType {
            name, error_type, ..
        } => {
            add_unknown_types(name.0, name.1, my_types, builtin_types, unknown_types);
            add_unknown_types(
                error_type.0,
                error_type.1,
                my_types,
                builtin_types,
                unknown_types,
            );
        }
        Type_::MultipleValues(items) => {
            for name in items {
                add_unknown_types(name, span, my_types, builtin_types, unknown_types);
            }
        }
        Type_::Placeholder(_) => unreachable!(),
    }
}

#[derive(Default, Clone)]
pub struct FunctionScope {
    pub blocks: Vec<ExpressionBlock>,
    pub current_scope: LinkedList<i32>,
}

impl FunctionScope {
    pub fn scope(&self) -> i32 {
        *self.current_scope.front().unwrap()
    }

    pub fn add_block(&mut self, span: Span) -> i32 {
        let id = self.blocks.len();
        self.blocks.push(ExpressionBlock::new(span));
        self.current_scope.push_front(id as i32);
        id as i32
    }

    pub fn add_variable(&mut self, variable: Variable) -> Option<()> {
        let scope = self.current_scope.front()?;
        let blocks = self.blocks.get_mut(*scope as usize)?;
        blocks.add_variable(variable);
        None
    }

    pub fn in_scope(&'_ self, identifier: &ArcStr, cursor: Span) -> Option<Variable> {
        let current_scope = *self.current_scope.front()?;
        let mut variable = None;
        let mut scope_id = -1;
        for scope in self.blocks.iter() {
            scope_id += 1;
            if scope_id > current_scope as i32 {
                break;
            }
            if cursor.end >= scope.span.start && cursor.end <= scope.span.end {
                if let Some(var) = scope.in_scope(identifier, cursor) {
                    variable = Some(var);
                }
            } else {
                continue;
            }
        }
        variable
    }

    pub fn get_scope(&self, span: Span) -> Option<&ExpressionBlock> {
        self.blocks.iter().find(|block| block.span == span)
    }

    pub fn exit_scope(&mut self) {
        self.current_scope.pop_front();
    }

    pub fn get_span(&self, scope: i32) -> Option<Span> {
        Some(self.blocks.get(scope as usize)?.span.clone())
    }

    pub fn get_type(&self, variable: ArcStr) -> Option<Type_> {
        let scope = self.blocks.get(self.scope() as usize)?;
        scope.get_type(variable)
    }

    pub fn change_type(&mut self, variable: ArcStr, new_type: Type_) -> Option<()> {
        let scope = self.scope() as usize;
        let mut scope = self.blocks.get_mut(scope)?;
        scope.change_type(variable, new_type);
        None
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ExprIdentifier {
    Variable(Type_),
    Struct(StructType),
    Enum(EnumType),
    Fn(Type_),
    Type(Type_),
}

impl ExprIdentifier {
    pub fn is_var(&self) -> bool {
        match self {
            ExprIdentifier::Variable(_) => true,
            _ => false,
        }
    }
    pub fn to_type(&self) -> Type_ {
        match self {
            ExprIdentifier::Variable(type_)
            | ExprIdentifier::Fn(type_)
            | ExprIdentifier::Type(type_) => type_.clone(),
            ExprIdentifier::Struct(struct_type) => Type_::Ident(struct_type.name.0.clone()),
            ExprIdentifier::Enum(enum_type) => Type_::Ident(enum_type.name.0.clone()),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Variable {
    pub name: (ArcStr, Span),
    pub value: (Expr, Span),
    pub type_: Option<Type_>,
}

#[derive(Default, Clone, Debug)]
pub struct ExpressionBlock {
    pub span: Span,
    pub identifiers: HashMap<ArcStr, Variable>,
}

impl ExpressionBlock {
    pub fn new(span: Span) -> Self {
        Self {
            span,
            identifiers: HashMap::new(),
        }
    }

    pub fn add_variable(&mut self, variable: Variable) {
        if let Some(var) = self.identifiers.get_mut(&variable.name.0) {
            *var = variable;
            return;
        }
        self.identifiers.insert(variable.name.0.clone(), variable);
    }

    pub fn in_scope(&'_ self, id: &ArcStr, cursor: Span) -> Option<Variable> {
        let variable = self.identifiers.get(id)?;
        if cursor > variable.value.1 {
            return Some(variable.clone());
        }
        return None;
    }

    pub fn get_type(&self, variable: ArcStr) -> Option<Type_> {
        let variable = self.identifiers.get(&variable)?;
        Some(variable.type_.clone().unwrap())
    }

    fn change_type(&mut self, variable: ArcStr, new_type: Type_) -> Option<()> {
        let variable = self.identifiers.get_mut(&variable)?;
        variable.type_ = Some(new_type);
        None
    }
}

pub fn detect_imports<'src>(
    all_imports: Rc<RefCell<HashMap<ArcStr, ()>>>,
    errors: &mut Vec<Rich<'src, Token<'src>>>,
    import_statement: &ImportStatement,
) {
    let all = all_imports.borrow();

    if let Some(i) = &import_statement.alias {
        if let Some(_) = all.get(i) {
            errors.push(Rich::custom(import_statement.span, "Same import found."));
            return;
        }
        drop(all);
        all_imports.borrow_mut().insert(i.clone(), ());
    }
    let all = all_imports.borrow();
    if let Some(_) = all.get(&import_statement.name) {
        errors.push(Rich::custom(import_statement.span, "Same import found."));
        return;
    }
    if import_statement.name.is_empty() {
        errors.push(Rich::custom(import_statement.span, "Empty import."));
    }
    drop(all);
    all_imports
        .borrow_mut()
        .insert(import_statement.name.clone(), ());
}

#[derive(Clone, PartialEq, Debug)]
pub enum ExprState {
    Variable(Type_),
    Object(Vec<Identifier>),
    EnumMembers(Vec<EnumMember>),
    SkipNextTypes,
    Execution(Type_, Vec<Type_>),
    Empty,
    Struct(StructType),
    ForLoop,
    NextField,
    NewVariable(ArcStr),
    IgnoreUnknown,
    Call,
    InObject,
    Fn(Vec<Identifier>),
    ReportUnknown,
}

impl Default for &ExprState {
    fn default() -> Self {
        &ExprState::Empty
    }
}

#[derive(Debug)]
pub enum EvalErr {
    IdentifierNotFound(ArcStr),
    NotVariable,
    UknownErr,
    FunctionNotExecuted(ArcStr),
    EnumError(ArcStr, ArcStr, Option<Span>),
    PatternMatchNotAllowed,
    PatternCount {
        expected: usize,
        found: usize,
        span: Span,
    },
    WrongPatternType {
        type1: Type_,
        type2: Type_,
        span: SimpleSpan,
    },
    EnumIsNotUnnamed {
        name: ArcStr,
        member: ArcStr,
        span: SimpleSpan,
    },
    EnumIsNotNamed {
        name: ArcStr,
        member: ArcStr,
        span: SimpleSpan,
    },
    FieldDoesNotExist {
        name: ArcStr,
        span: SimpleSpan,
    },
    SkipFields(SimpleSpan),
    NotCoveredAllFields {
        expected: usize,
        found: usize,
        span: SimpleSpan,
    },
}
impl EvalErr {
    fn span(&self) -> Option<Span> {
        match self {
            EvalErr::PatternCount { span, .. } => Some(*span),
            EvalErr::WrongPatternType { span, .. } => Some(*span),
            EvalErr::EnumError(_, _, span) => span.clone(),
            EvalErr::EnumIsNotUnnamed { span, .. } => Some(span.clone()),
            EvalErr::FieldDoesNotExist { span, .. } => Some(span.clone()),
            EvalErr::SkipFields(span) => Some(span.clone()),
            EvalErr::NotCoveredAllFields { span, .. } => Some(span.clone()),
            _ => None,
        }
    }
}

impl ToString for EvalErr {
    fn to_string(&self) -> String {
        match self {
            EvalErr::IdentifierNotFound(arc_str) => format!("Identifier not found(`{}`)", arc_str),
            EvalErr::NotVariable => todo!(),
            EvalErr::UknownErr => format!(""),
            EvalErr::FunctionNotExecuted(arc_str) => {
                format!("Function (`{}`) is not executed.", arc_str)
            }
            EvalErr::EnumError(enum_name, enum_member, _) => {
                format!("{enum_member} member in enum {enum_name} is not initialized.")
            }
            EvalErr::PatternMatchNotAllowed => "Pattern not allowed.".to_string(),
            EvalErr::PatternCount {
                expected, found, ..
            } => {
                format!("Expected patterns: {}, got {}.", expected, found)
            }
            EvalErr::WrongPatternType { type1, type2, .. } => format!(
                "Expected different type: {}, got {}",
                type1.to_string(),
                type2.to_string()
            ),
            EvalErr::EnumIsNotUnnamed { name, member, .. } => {
                format!(
                    "Enum member {} in enum {}, is not unnamed.",
                    member.to_string(),
                    name.to_string()
                )
            }
            EvalErr::EnumIsNotNamed { name, member, .. } => {
                format!(
                    "Enum member {} in enum {}, is not properly initialized (named enum).",
                    member.to_string(),
                    name.to_string()
                )
            }
            EvalErr::FieldDoesNotExist { name, .. } => {
                format!("Unknown field: {}.", name)
            }
            EvalErr::SkipFields(_) => {
                format!("Rest of the fields are skipped")
            }
            EvalErr::NotCoveredAllFields {
                expected, found, ..
            } => {
                format!(
                    "Not covered all fields, expected {}, found {}",
                    expected, found
                )
            }
        }
    }
}

pub struct MatchTypes {
    pub types: Vec<(Type_, Option<ExprIdentifier>)>,
    pub index: i8,
    pub state: MatchState,
}

#[derive(PartialEq)]
pub enum MatchState {
    InTypes,
    InBody,
}

#[derive(Clone, PartialEq, Debug)]
pub enum MatchTypeState {
    Types(Vec<Type_>),
    Type_(Type_),
}

#[derive(Clone, PartialEq, Debug)]
pub enum MatchMeta {
    UnnamedEnum {
        enum_: ArcStr,
        member: ArcStr,
        type_: Type_,
    },
    None,
    InUnnamedEnum,
    Named,
    NamedEnumFields(Vec<Identifier>),
}
impl Default for MatchMeta {
    fn default() -> Self {
        Self::None
    }
}

#[derive(Clone, PartialEq, Default, Debug)]
pub struct VariableChanges {
    pub history: Vec<VariableState>,
}

#[derive(Clone, PartialEq, Default, Debug)]
pub struct VariableState {
    name: ArcStr,
    expected_type: Type_,
    type_: Type_,
    span: Span,
    scope: i32,
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct IfStatement {
    pub main_scope: i32,
    pub if_stm: i32,
    pub elif_stms: Vec<i32>,
    pub else_stm: Option<i32>,
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct IfStatements {
    pub stms: Vec<IfStatement>,
}

impl IfStatements {
    pub fn add_if(&mut self, ifstm: IfStatement) {
        self.stms.push(ifstm);
    }

    pub fn add_elif(&mut self, elifstm: i32, main_scope: i32) -> Option<()> {
        let main = self
            .stms
            .iter_mut()
            .filter(|item| item.main_scope == main_scope);
        let last = main.last()?;
        last.elif_stms.push(elifstm);
        Some(())
    }

    pub fn add_else(&mut self, elsestm: i32, main_scope: i32) -> Option<()> {
        let main = self
            .stms
            .iter_mut()
            .filter(|item| item.main_scope == main_scope);
        let last = main.last()?;
        last.else_stm = Some(elsestm);
        Some(())
    }
}

#[derive(Default, Debug)]
pub struct IfCheck {
    pub scope: i32,
    pub if_: bool,
    pub elif_: Vec<i32>,
    pub else_: bool,
    expected_elif_len: usize,
}

// Licensed to the Apache Software Foundation (ASF) under one
// or more contributor license agreements.  See the NOTICE file
// distributed with this work for additional information
// regarding copyright ownership.  The ASF licenses this file
// to you under the Apache License, Version 2.0 (the
// "License"); you may not use this file except in compliance
// with the License.  You may obtain a copy of the License at
//
//   http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing,
// software distributed under the License is distributed on an
// "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY
// KIND, either express or implied.  See the License for the
// specific language governing permissions and limitations
// under the License.

//! SQL Abstract Syntax Tree (AST) types for SingleStore procedural SQL: stored
//! procedures, user-defined functions and aggregates, anonymous code blocks and `ECHO`.
//!
//! See <https://docs.singlestore.com/cloud/reference/sql-reference/procedural-sql-reference/>.

use core::fmt;

use crate::ast::{
    display_comma_separated, display_separated, DataType, Expr, GranteeName, Ident, ObjectName,
    Query, Statement, ValueWithSpan,
};

#[cfg(not(feature = "std"))]
use alloc::{boxed::Box, vec::Vec};

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

#[cfg(feature = "visitor")]
use sqlparser_derive::{Visit, VisitMut};

fn write_end_label(f: &mut fmt::Formatter, label: &Option<Ident>, end_label: bool) -> fmt::Result {
    match label {
        Some(label) if end_label => write!(f, " {label}"),
        _ => Ok(()),
    }
}

/// Writes each statement followed by `;`, separated by spaces.
fn write_statements(f: &mut fmt::Formatter, statements: &[ProceduralStatement]) -> fmt::Result {
    for statement in statements {
        write!(f, " {statement};")?;
    }
    Ok(())
}

/// A statement of the procedural SQL family.
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub enum RoutineStatement {
    /// `CREATE [OR REPLACE] [TEMPORARY] [EXTERNAL] {PROCEDURE | FUNCTION} ...`
    Create(CreateRoutine),
    /// `CREATE [OR REPLACE] AGGREGATE ...`
    CreateAggregate(CreateRoutineAggregate),
    /// `DROP AGGREGATE [IF EXISTS] <name>`
    DropAggregate {
        /// The aggregate name.
        name: ObjectName,
        /// Whether `IF EXISTS` was specified.
        if_exists: bool,
    },
    /// `DO [DECLARE ...] BEGIN ... END`
    Do(ProceduralBlock),
    /// `ECHO ...`
    Echo(EchoStatement),
}

impl fmt::Display for RoutineStatement {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Create(create) => create.fmt(f),
            Self::CreateAggregate(create) => create.fmt(f),
            Self::DropAggregate { name, if_exists } => write!(
                f,
                "DROP AGGREGATE {}{name}",
                if *if_exists { "IF EXISTS " } else { "" }
            ),
            Self::Do(block) => write!(f, "DO {block}"),
            Self::Echo(echo) => echo.fmt(f),
        }
    }
}

/// Whether a routine is a procedure or a function.
#[derive(Debug, Copy, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub enum RoutineKind {
    /// `PROCEDURE`
    Procedure,
    /// `FUNCTION`
    Function,
}

impl fmt::Display for RoutineKind {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Self::Procedure => "PROCEDURE",
            Self::Function => "FUNCTION",
        })
    }
}

/// `CREATE [OR REPLACE] [TEMPORARY] [EXTERNAL] {PROCEDURE | FUNCTION} <name> (<params>)
/// [RETURNS <type>] [AUTHORIZE AS <who>] [DEFINER = <user>] AS <body>`
///
/// See <https://docs.singlestore.com/cloud/reference/sql-reference/procedural-sql-reference/create-procedure/>.
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub struct CreateRoutine {
    /// Whether `OR REPLACE` was specified.
    pub or_replace: bool,
    /// Whether `TEMPORARY` was specified.
    pub temporary: bool,
    /// Whether `EXTERNAL` was specified.
    pub external: bool,
    /// Procedure or function.
    pub kind: RoutineKind,
    /// The routine name.
    pub name: ObjectName,
    /// The parameters.
    pub params: Vec<RoutineParam>,
    /// `RETURNS <type>`
    pub returns: Option<RoutineType>,
    /// Whether `DETERMINISTIC` follows the return type.
    pub deterministic: bool,
    /// `AUTHORIZE AS {CURRENT_USER | DEFINER}`
    pub authorize_as: Option<Ident>,
    /// `DEFINER = <user>`
    pub definer: Option<GranteeName>,
    /// The body after `AS`.
    pub body: RoutineBody,
}

impl fmt::Display for CreateRoutine {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(
            f,
            "CREATE {}{}{}{} {}({})",
            if self.or_replace { "OR REPLACE " } else { "" },
            if self.temporary { "TEMPORARY " } else { "" },
            if self.external { "EXTERNAL " } else { "" },
            self.kind,
            self.name,
            display_comma_separated(&self.params)
        )?;
        if let Some(returns) = &self.returns {
            write!(f, " RETURNS {returns}")?;
        }
        if self.deterministic {
            write!(f, " DETERMINISTIC")?;
        }
        if let Some(who) = &self.authorize_as {
            write!(f, " AUTHORIZE AS {who}")?;
        }
        if let Some(definer) = &self.definer {
            write!(f, " DEFINER = {definer}")?;
        }
        write!(f, " AS {}", self.body)
    }
}

/// The body of a [`CreateRoutine`].
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub enum RoutineBody {
    /// `[DECLARE ...] BEGIN ... END`
    Block(ProceduralBlock),
    /// `RETURN <query>`, the body of a table-valued function.
    Return(Box<Query>),
    /// `REMOTE SERVICE '<url>' FORMAT <format>`, the body of an external function.
    RemoteService {
        /// The service URL.
        url: ValueWithSpan,
        /// `JSON` or `ROWDAT_1`.
        format: Ident,
    },
}

impl fmt::Display for RoutineBody {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Block(block) => block.fmt(f),
            Self::Return(query) => write!(f, "RETURN {query}"),
            Self::RemoteService { url, format } => {
                write!(f, "REMOTE SERVICE {url} FORMAT {format}")
            }
        }
    }
}

/// A parameter of a [`CreateRoutine`]: `<name> <type> [DEFAULT <expr>]`.
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub struct RoutineParam {
    /// The parameter name.
    pub name: Ident,
    /// The parameter type.
    pub data_type: RoutineType,
    /// `DEFAULT <expr>`
    pub default: Option<Expr>,
}

impl fmt::Display for RoutineParam {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{} {}", self.name, self.data_type)?;
        if let Some(default) = &self.default {
            write!(f, " DEFAULT {default}")?;
        }
        Ok(())
    }
}

/// A type usable for parameters, variables and return values.
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub struct RoutineType {
    /// The type itself.
    pub kind: RoutineTypeKind,
    /// A trailing `NULL` (true) or `NOT NULL` (false) on a non-scalar type. Scalar
    /// types carry it in [`DataType::WithAttributes`].
    pub nullable: Option<bool>,
}

impl fmt::Display for RoutineType {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.kind)?;
        match self.nullable {
            Some(true) => write!(f, " NULL"),
            Some(false) => write!(f, " NOT NULL"),
            None => Ok(()),
        }
    }
}

/// The shape of a [`RoutineType`].
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub enum RoutineTypeKind {
    /// A column type, e.g. `INT` or `VARCHAR(10) NOT NULL`.
    Scalar(DataType),
    /// `ARRAY(<type>)`
    Array(Box<RoutineType>),
    /// `RECORD(<name> <type>, ...)`
    Record(Vec<RoutineField>),
    /// `QUERY(<name> <type>, ...)`
    Query(Vec<RoutineField>),
    /// `TABLE` or `TABLE(<name> <type>, ...)`, the return type of a table-valued function.
    Table(Option<Vec<RoutineField>>),
}

impl fmt::Display for RoutineTypeKind {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Scalar(data_type) => data_type.fmt(f),
            Self::Array(element) => write!(f, "ARRAY({element})"),
            Self::Record(fields) => write!(f, "RECORD({})", display_comma_separated(fields)),
            Self::Query(fields) => write!(f, "QUERY({})", display_comma_separated(fields)),
            Self::Table(None) => write!(f, "TABLE"),
            Self::Table(Some(fields)) => write!(f, "TABLE({})", display_comma_separated(fields)),
        }
    }
}

/// A field of a `RECORD`, `QUERY` or `TABLE` type: `<name> <type>`.
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub struct RoutineField {
    /// The field name.
    pub name: Ident,
    /// The field type.
    pub data_type: RoutineType,
}

impl fmt::Display for RoutineField {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{} {}", self.name, self.data_type)
    }
}

/// `[<<label>>] [DECLARE <declarations>] BEGIN <statements> [EXCEPTION <handlers>] END [<label>]`
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub struct ProceduralBlock {
    /// The `<<label>>` before a nested block.
    pub label: Option<Ident>,
    /// Whether the label is repeated after `END`.
    pub end_label: bool,
    /// The variables declared before `BEGIN`.
    pub declarations: Vec<VariableDeclaration>,
    /// The statements between `BEGIN` and `EXCEPTION` or `END`.
    pub statements: Vec<ProceduralStatement>,
    /// The handlers of the `EXCEPTION` section.
    pub exception_handlers: Vec<ExceptionHandler>,
}

impl fmt::Display for ProceduralBlock {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if let Some(label) = &self.label {
            write!(f, "<<{label}>> ")?;
        }
        if !self.declarations.is_empty() {
            write!(f, "DECLARE")?;
            for declaration in &self.declarations {
                write!(f, " {declaration};")?;
            }
            write!(f, " ")?;
        }
        write!(f, "BEGIN")?;
        write_statements(f, &self.statements)?;
        if !self.exception_handlers.is_empty() {
            write!(f, " EXCEPTION")?;
            for handler in &self.exception_handlers {
                write!(f, " {handler}")?;
            }
        }
        write!(f, " END")?;
        write_end_label(f, &self.label, self.end_label)
    }
}

/// `<name> <type> [{= | := | DEFAULT} <value>]` in a `DECLARE` section.
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub struct VariableDeclaration {
    /// The variable name.
    pub name: Ident,
    /// The variable type.
    pub data_type: RoutineType,
    /// The initial value.
    pub default: Option<VariableDefault>,
}

/// `{= | := | DEFAULT} <value>` in a [`VariableDeclaration`].
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub struct VariableDefault {
    /// How the value is introduced.
    pub keyword: DeclarationDefault,
    /// The value.
    pub value: ProceduralValue,
}

impl fmt::Display for VariableDeclaration {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{} {}", self.name, self.data_type)?;
        if let Some(default) = &self.default {
            write!(f, " {} {}", default.keyword, default.value)?;
        }
        Ok(())
    }
}

/// How a [`VariableDeclaration`] introduces its initial value.
#[derive(Debug, Copy, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub enum DeclarationDefault {
    /// `=`
    Eq,
    /// `:=`
    ColonEq,
    /// `DEFAULT`
    Default,
}

impl fmt::Display for DeclarationDefault {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Self::Eq => "=",
            Self::ColonEq => ":=",
            Self::Default => "DEFAULT",
        })
    }
}

/// A value assigned to a variable: an expression, or a query for `QUERY` variables.
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub enum ProceduralValue {
    /// An expression.
    Expr(Expr),
    /// A query without parentheses, e.g. `q = SELECT a FROM t`.
    Query(Box<Query>),
}

impl fmt::Display for ProceduralValue {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Expr(expr) => expr.fmt(f),
            Self::Query(query) => query.fmt(f),
        }
    }
}

/// `WHEN <condition> [OR <condition> ...] THEN <statements>` in an `EXCEPTION` section.
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub struct ExceptionHandler {
    /// The exception names, e.g. `ER_DUP_ENTRY` or `OTHERS`.
    pub conditions: Vec<Ident>,
    /// The statements run for these exceptions.
    pub statements: Vec<ProceduralStatement>,
}

impl fmt::Display for ExceptionHandler {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(
            f,
            "WHEN {} THEN",
            display_separated(&self.conditions, " OR ")
        )?;
        write_statements(f, &self.statements)
    }
}

/// A statement inside a [`ProceduralBlock`].
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub enum ProceduralStatement {
    /// Any SQL statement, including `RETURN`, `RAISE`, `CALL` and `EXECUTE IMMEDIATE`.
    Sql(Box<Statement>),
    /// `<target> {= | := | += | -= | *= | /= | %=} <value>`
    Assignment {
        /// The variable, record field or array element assigned to.
        target: Expr,
        /// The assignment operator.
        operator: ProceduralAssignmentOperator,
        /// The assigned value.
        value: ProceduralValue,
    },
    /// `IF <condition> THEN ... [{ELSIF | ELSEIF} <condition> THEN ...] [ELSE ...] END IF`
    If {
        /// The `IF` branch followed by the `ELSIF` branches.
        branches: Vec<ConditionalBranch>,
        /// The statements after `ELSE`.
        else_statements: Option<Vec<ProceduralStatement>>,
    },
    /// `CASE [<operand>] WHEN <expr> THEN ... [ELSE ...] END CASE`
    Case {
        /// The value compared with each `WHEN`, if any.
        operand: Option<Expr>,
        /// The `WHEN` branches.
        branches: Vec<ConditionalBranch>,
        /// The statements after `ELSE`.
        else_statements: Option<Vec<ProceduralStatement>>,
    },
    /// `[<<label>>] {LOOP | WHILE <condition> LOOP | FOR ... LOOP} ... END LOOP`
    Loop(ProceduralLoop),
    /// `EXIT [<label>] [WHEN <condition>]`
    Exit {
        /// The loop to leave.
        label: Option<Ident>,
        /// The condition under which to leave it.
        when: Option<Expr>,
    },
    /// `CONTINUE [<label>] [WHEN <condition>]`
    Continue {
        /// The loop to continue.
        label: Option<Ident>,
        /// The condition under which to continue it.
        when: Option<Expr>,
    },
    /// `ECHO ...`
    Echo(EchoStatement),
    /// A nested block.
    Block(ProceduralBlock),
}

impl fmt::Display for ProceduralStatement {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Sql(statement) => statement.fmt(f),
            Self::Assignment {
                target,
                operator,
                value,
            } => write!(f, "{target} {operator} {value}"),
            Self::If {
                branches,
                else_statements,
            } => {
                for (index, branch) in branches.iter().enumerate() {
                    let keyword = match (index, branch.elseif_keyword) {
                        (0, _) => "IF",
                        (_, true) => " ELSEIF",
                        (_, false) => " ELSIF",
                    };
                    write!(f, "{keyword} {} THEN", branch.condition)?;
                    write_statements(f, &branch.statements)?;
                }
                if let Some(statements) = else_statements {
                    write!(f, " ELSE")?;
                    write_statements(f, statements)?;
                }
                write!(f, " END IF")
            }
            Self::Case {
                operand,
                branches,
                else_statements,
            } => {
                write!(f, "CASE")?;
                if let Some(operand) = operand {
                    write!(f, " {operand}")?;
                }
                for branch in branches {
                    write!(f, " WHEN {} THEN", branch.condition)?;
                    write_statements(f, &branch.statements)?;
                }
                if let Some(statements) = else_statements {
                    write!(f, " ELSE")?;
                    write_statements(f, statements)?;
                }
                write!(f, " END CASE")
            }
            Self::Loop(procedural_loop) => procedural_loop.fmt(f),
            Self::Exit { label, when } => write_loop_jump(f, "EXIT", label, when),
            Self::Continue { label, when } => write_loop_jump(f, "CONTINUE", label, when),
            Self::Echo(echo) => echo.fmt(f),
            Self::Block(block) => block.fmt(f),
        }
    }
}

fn write_loop_jump(
    f: &mut fmt::Formatter,
    keyword: &str,
    label: &Option<Ident>,
    when: &Option<Expr>,
) -> fmt::Result {
    f.write_str(keyword)?;
    if let Some(label) = label {
        write!(f, " {label}")?;
    }
    if let Some(when) = when {
        write!(f, " WHEN {when}")?;
    }
    Ok(())
}

/// A condition and the statements it guards, in `IF` and `CASE` statements.
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub struct ConditionalBranch {
    /// The condition, or the value after `WHEN`.
    pub condition: Expr,
    /// The guarded statements.
    pub statements: Vec<ProceduralStatement>,
    /// Whether an `IF` branch was written `ELSEIF` instead of `ELSIF`.
    pub elseif_keyword: bool,
}

/// The operator of a [`ProceduralStatement::Assignment`].
#[derive(Debug, Copy, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub enum ProceduralAssignmentOperator {
    /// `=`
    Eq,
    /// `:=`
    ColonEq,
    /// `+=`
    PlusEq,
    /// `-=`
    MinusEq,
    /// `*=`
    MulEq,
    /// `/=`
    DivEq,
    /// `%=`
    ModEq,
}

impl fmt::Display for ProceduralAssignmentOperator {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Self::Eq => "=",
            Self::ColonEq => ":=",
            Self::PlusEq => "+=",
            Self::MinusEq => "-=",
            Self::MulEq => "*=",
            Self::DivEq => "/=",
            Self::ModEq => "%=",
        })
    }
}

/// `[<<label>>] {LOOP | WHILE <condition> LOOP | FOR ... LOOP} <statements> END LOOP [<label>]`
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub struct ProceduralLoop {
    /// The `<<label>>` before the loop.
    pub label: Option<Ident>,
    /// Whether the label is repeated after `END LOOP`.
    pub end_label: bool,
    /// What drives the loop.
    pub kind: ProceduralLoopKind,
    /// The loop body.
    pub statements: Vec<ProceduralStatement>,
}

impl fmt::Display for ProceduralLoop {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if let Some(label) = &self.label {
            write!(f, "<<{label}>> ")?;
        }
        match &self.kind {
            ProceduralLoopKind::Unconditional => {}
            ProceduralLoopKind::While(condition) => write!(f, "WHILE {condition} ")?,
            ProceduralLoopKind::ForRange {
                variable,
                reverse,
                from,
                to,
                by,
            } => {
                write!(f, "FOR {variable} IN ")?;
                if *reverse {
                    write!(f, "REVERSE ")?;
                }
                write!(f, "{from} .. {to} ")?;
                if let Some(by) = by {
                    write!(f, "BY {by} ")?;
                }
            }
            ProceduralLoopKind::ForEach { variable, source } => {
                write!(f, "FOR {variable} IN {source} ")?
            }
        }
        write!(f, "LOOP")?;
        write_statements(f, &self.statements)?;
        write!(f, " END LOOP")?;
        write_end_label(f, &self.label, self.end_label)
    }
}

/// What drives a [`ProceduralLoop`].
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub enum ProceduralLoopKind {
    /// `LOOP`
    Unconditional,
    /// `WHILE <condition> LOOP`
    While(Expr),
    /// `FOR <variable> IN [REVERSE] <from> .. <to> [BY <step>] LOOP`
    ForRange {
        /// The loop variable.
        variable: Ident,
        /// Whether `REVERSE` was specified.
        reverse: bool,
        /// The first bound.
        from: Expr,
        /// The second bound.
        to: Expr,
        /// The step after `BY`.
        by: Option<Expr>,
    },
    /// `FOR <variable> IN <array> LOOP`
    ForEach {
        /// The loop variable.
        variable: Ident,
        /// The array iterated over.
        source: Expr,
    },
}

/// `ECHO SELECT ...` or `ECHO <procedure> [(<args>)]`
///
/// See <https://docs.singlestore.com/cloud/reference/sql-reference/procedural-sql-reference/echo/>.
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub enum EchoStatement {
    /// `ECHO <query>`
    Query(Box<Query>),
    /// `ECHO <procedure> [(<args>)]`
    Procedure {
        /// The procedure name.
        name: ObjectName,
        /// The arguments, or `None` when no parentheses were written.
        args: Option<Vec<Expr>>,
    },
}

impl fmt::Display for EchoStatement {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Query(query) => write!(f, "ECHO {query}"),
            Self::Procedure { name, args } => {
                write!(f, "ECHO {name}")?;
                if let Some(args) = args {
                    write!(f, "({})", display_comma_separated(args))?;
                }
                Ok(())
            }
        }
    }
}

/// `CREATE [OR REPLACE] AGGREGATE <name> (<types>) RETURNS <type> WITH STATE <type>
/// INITIALIZE WITH <f> ITERATE WITH <f> MERGE WITH <f> [TERMINATE WITH <f>]
/// [SERIALIZE WITH <f> DESERIALIZE WITH <f>]`
///
/// See <https://docs.singlestore.com/cloud/reference/sql-reference/procedural-sql-reference/create-aggregate/>.
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub struct CreateRoutineAggregate {
    /// Whether `OR REPLACE` was specified.
    pub or_replace: bool,
    /// The aggregate name.
    pub name: ObjectName,
    /// The argument types.
    pub arg_types: Vec<RoutineType>,
    /// `RETURNS <type>`
    pub returns: RoutineType,
    /// `WITH STATE <type>`
    pub state: RoutineType,
    /// `INITIALIZE WITH <function>`
    pub initialize: ObjectName,
    /// `ITERATE WITH <function>`
    pub iterate: ObjectName,
    /// `MERGE WITH <function>`
    pub merge: ObjectName,
    /// `TERMINATE WITH <function>`
    pub terminate: Option<ObjectName>,
    /// `SERIALIZE WITH <function> DESERIALIZE WITH <function>`
    pub serialization: Option<AggregateSerialization>,
}

/// `SERIALIZE WITH <function> DESERIALIZE WITH <function>` in a [`CreateRoutineAggregate`].
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub struct AggregateSerialization {
    /// The function after `SERIALIZE WITH`.
    pub serialize: ObjectName,
    /// The function after `DESERIALIZE WITH`.
    pub deserialize: ObjectName,
}

impl fmt::Display for CreateRoutineAggregate {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(
            f,
            "CREATE {}AGGREGATE {}({}) RETURNS {} WITH STATE {} INITIALIZE WITH {} ITERATE WITH {} MERGE WITH {}",
            if self.or_replace { "OR REPLACE " } else { "" },
            self.name,
            display_comma_separated(&self.arg_types),
            self.returns,
            self.state,
            self.initialize,
            self.iterate,
            self.merge
        )?;
        if let Some(terminate) = &self.terminate {
            write!(f, " TERMINATE WITH {terminate}")?;
        }
        if let Some(serialization) = &self.serialization {
            write!(
                f,
                " SERIALIZE WITH {} DESERIALIZE WITH {}",
                serialization.serialize, serialization.deserialize
            )?;
        }
        Ok(())
    }
}

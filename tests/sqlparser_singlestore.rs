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

//! Test SQL syntax, specific to [sqlparser::dialect::SingleStoreDialect].

use sqlparser::ast::{BinaryOperator, CastKind, DataType, Expr, Value};
use sqlparser::dialect::{
    dialect_from_str, Dialect, GenericDialect, MySqlDialect, PostgreSqlDialect, SingleStoreDialect,
};
use sqlparser::parser::Parser;
use test_utils::TestedDialects;

mod test_utils;

fn singlestore() -> TestedDialects {
    TestedDialects::new(vec![Box::new(SingleStoreDialect {})])
}

#[test]
fn dialect_from_str_names() {
    for name in ["singlestore", "SingleStore", "memsql"] {
        let dialect = dialect_from_str(name).expect(name);
        assert_eq!(format!("{dialect:?}"), "SingleStoreDialect");
    }
}

#[test]
fn dialect_methods_match_mysql() {
    let d: &dyn Dialect = &SingleStoreDialect {};
    assert_eq!(d.identifier_quote_style("x"), Some('`'));
    assert!(d.is_delimited_identifier_start('`'));
    assert!(!d.is_delimited_identifier_start('"'));
    assert!(d.supports_match_against());
    assert!(d.supports_insert_set());
    assert!(d.supports_limit_comma());
    assert!(d.supports_hash_comment());
    assert!(d.supports_group_by_with_modifier());
    assert!(!d.supports_left_associative_joins_without_parens());
}

#[test]
fn dialect_methods_singlestore_only() {
    let d: &dyn Dialect = &SingleStoreDialect {};
    assert!(d.supports_colon_gt_cast());
    assert!(!MySqlDialect {}.supports_colon_gt_cast());
}

#[test]
fn reports_mysql_type_id() {
    let d: &dyn Dialect = &SingleStoreDialect {};
    assert!(d.is::<MySqlDialect>());
}

#[test]
fn parse_mysql_compatible_statements() {
    singlestore().verified_stmt("SELECT `a`, b FROM `t` WHERE c = 1 LIMIT 5");
    singlestore().verified_stmt("SELECT * FROM t LIMIT 2, 5");
    singlestore().verified_stmt("INSERT INTO t SET a = 1, b = 2");
    singlestore().verified_stmt("INSERT INTO t (a, b) VALUES (1, 2) ON DUPLICATE KEY UPDATE b = 3");
    singlestore().verified_stmt("SELECT MATCH (a, b) AGAINST ('x') FROM t");
    singlestore().verified_stmt("CREATE TABLE t (id INT PRIMARY KEY, name VARCHAR(10) NOT NULL)");
    singlestore().one_statement_parses_to("SELECT a FROM t # trailing comment", "SELECT a FROM t");
}

#[test]
fn rejects_double_quoted_identifier_as_mysql_does() {
    let sql = "SELECT 1 FROM \"t\"";
    let mysql = TestedDialects::new(vec![Box::new(MySqlDialect {})]);
    assert_eq!(
        singlestore().parse_sql_statements(sql).is_ok(),
        mysql.parse_sql_statements(sql).is_ok()
    );
}

#[test]
fn parse_colon_gt_cast() {
    singlestore().verified_stmt("SELECT 1 :> DECIMAL(18,2)");
    singlestore().verified_stmt("SELECT x :> INT FROM t");
    singlestore().one_statement_parses_to("SELECT 1:>INT", "SELECT 1 :> INT");

    match singlestore().verified_expr("'7' :> INT") {
        Expr::Cast {
            kind,
            expr,
            data_type,
            ..
        } => {
            assert_eq!(kind, CastKind::ColonGt);
            assert_eq!(*expr, Expr::value(Value::SingleQuotedString("7".into())));
            assert_eq!(data_type, DataType::Int(None));
        }
        other => panic!("expected cast, got {other:?}"),
    }
}

#[test]
fn parse_bang_colon_gt_cast() {
    singlestore().verified_stmt("SELECT '2019-01-01' !:> DATETIME");
    singlestore().one_statement_parses_to("SELECT 1!:>INT", "SELECT 1 !:> INT");

    match singlestore().verified_expr("x !:> INT") {
        Expr::Cast { kind, .. } => assert_eq!(kind, CastKind::BangColonGt),
        other => panic!("expected cast, got {other:?}"),
    }
}

#[test]
fn parse_chained_casts() {
    singlestore().verified_stmt("SELECT '1' :> INT :> BIGINT");
    singlestore().verified_stmt("SELECT '1' :> INT !:> BIGINT");
}

#[test]
fn colon_gt_binds_tighter_than_plus() {
    match singlestore().verified_expr("a + b :> INT") {
        Expr::BinaryOp { op, right, .. } => {
            assert_eq!(op, BinaryOperator::Plus);
            assert!(matches!(*right, Expr::Cast { .. }));
        }
        other => panic!("expected binary op, got {other:?}"),
    }
}

#[test]
fn neq_and_not_still_parse() {
    singlestore().one_statement_parses_to("SELECT a != b FROM t", "SELECT a <> b FROM t");
    singlestore().verified_stmt("SELECT a <=> b FROM t");
}

#[test]
fn cast_operators_without_whitespace() {
    singlestore().one_statement_parses_to(
        "SELECT 1:>INT:>CHAR(1)!:>INT, 'x'!:>INT, 1!=2",
        "SELECT 1 :> INT :> CHAR(1) !:> INT, 'x' !:> INT, 1 <> 2",
    );
}

#[test]
fn cast_to_type_with_attributes() {
    // On the engine this is 2: `NOT NULL` belongs to the target type.
    match singlestore().verified_expr("1 :> BIGINT NOT NULL + 1") {
        Expr::BinaryOp {
            left,
            op: BinaryOperator::Plus,
            ..
        } => match *left {
            Expr::Cast {
                data_type:
                    DataType::WithAttributes {
                        data_type,
                        nullable,
                        ..
                    },
                ..
            } => {
                assert_eq!(*data_type, DataType::BigInt(None));
                assert_eq!(nullable, Some(false));
            }
            other => panic!("expected cast to a NOT NULL type, got {other:?}"),
        },
        other => panic!("expected addition, got {other:?}"),
    }
    for sql in [
        "'a' :> CHAR(1) NOT NULL = 'a'",
        "1 :> BIGINT NOT NULL IS NOT NULL",
        "NULL :> INT NULL IS NULL",
        "'a' :> TEXT COLLATE utf8_bin = 'A'",
        "'{}' :> JSON COLLATE utf8mb4_bin",
        "'a' :> CHAR(10) CHARACTER SET utf8mb4 COLLATE utf8mb4_bin NOT NULL",
        "'a' !:> TEXT COLLATE utf8mb4_bin NOT NULL",
        "1 :> INT NOT NULL :> TEXT NOT NULL",
    ] {
        singlestore().verified_expr(sql);
    }
    singlestore().expr_parses_to(
        "'a' :> CHAR(10) NOT NULL COLLATE utf8mb4_bin",
        "'a' :> CHAR(10) COLLATE utf8mb4_bin NOT NULL",
    );
    singlestore().expr_parses_to(
        "'a' :> CHAR(10) CHARSET utf8mb4",
        "'a' :> CHAR(10) CHARACTER SET utf8mb4",
    );
    assert!(matches!(
        singlestore().verified_expr("a :> INT IS NOT NULL"),
        Expr::IsNotNull { .. }
    ));
}

#[test]
fn cast_type_attribute_errors() {
    for sql in [
        "SELECT 'a' :> TEXT COLLATE",
        "SELECT 'a' :> CHAR(1) CHARACTER SET",
        "SELECT 'a' :> CHAR(1) COLLATE utf8_bin CHARACTER SET utf8",
    ] {
        singlestore().parse_sql_statements(sql).unwrap_err();
    }
}

#[test]
fn bang_prefix_is_not() {
    singlestore().verified_stmt("SELECT !a, !0 :> CHAR(1) FROM s");
}

#[test]
fn insert_select_without_from_on_duplicate_key_update() {
    singlestore().verified_stmt("INSERT INTO t (id, d) SELECT 1, 2 ON DUPLICATE KEY UPDATE d = 1");
}

#[test]
fn colon_gt_cast_errors() {
    for sql in [
        "SELECT 1 :>",
        "SELECT 1 !:>",
        "SELECT :> INT",
        "SELECT 1 : > INT",
        "SELECT 1 :>> INT",
    ] {
        assert!(
            singlestore().parse_sql_statements(sql).is_err(),
            "should fail: {sql}"
        );
    }
}

#[test]
fn colon_gt_is_not_enabled_elsewhere() {
    let others: Vec<Box<dyn Dialect>> = vec![
        Box::new(MySqlDialect {}),
        Box::new(GenericDialect {}),
        Box::new(PostgreSqlDialect {}),
    ];
    for dialect in others {
        for sql in ["SELECT 1 :> INT", "SELECT 1 !:> INT"] {
            assert!(
                Parser::parse_sql(dialect.as_ref(), sql).is_err(),
                "{dialect:?} should reject: {sql}"
            );
        }
    }
}

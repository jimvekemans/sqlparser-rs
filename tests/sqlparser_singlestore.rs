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

use sqlparser::ast::{
    AlterTable, AlterTableOperation, AlterTableType, BinaryOperator, CastKind, ColumnOption,
    CreateTable, CreateTableOptions, DataType, Expr, Ident, IndexOption, IndexType,
    JsonKeyAccessKind, OnInsert, OptimizeMode, OrderBySort, SingleStoreKey, SqlOption, Statement,
    TableConstraint, Value, WarmBlobCacheTarget,
};
use sqlparser::dialect::{
    dialect_from_str, Dialect, GenericDialect, MySqlDialect, PostgreSqlDialect, SingleStoreDialect,
};
use sqlparser::parser::Parser;
use sqlparser::tokenizer::Token;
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
    assert!(d.supports_json_colon_operators());
    assert!(d.supports_vector_infix_operators());
    assert!(d.supports_match_table_against());
    assert!(d.supports_rowstore_and_reference_tables());
    assert!(d.supports_columnstore_keys());
    assert!(d.supports_columnstore_table_options());
    assert!(d.supports_vector_and_multi_value_indexes());
    assert!(!MySqlDialect {}.supports_vector_and_multi_value_indexes());
    assert!(d.supports_fulltext_version());
    assert!(d.supports_on_duplicate_key_delete());
    assert!(d.supports_alter_table_extensions());
    assert!(!MySqlDialect {}.supports_alter_table_extensions());
    assert!(d.supports_optimize_table_modes());
    assert!(!MySqlDialect {}.supports_on_duplicate_key_delete());
    assert!(!MySqlDialect {}.supports_columnstore_table_options());
    assert!(!MySqlDialect {}.supports_columnstore_keys());
    assert!(!MySqlDialect {}.supports_match_table_against());
    assert!(!MySqlDialect {}.supports_vector_infix_operators());
    assert!(!MySqlDialect {}.supports_json_colon_operators());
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

#[test]
fn parse_json_key_access() {
    singlestore().verified_stmt("SELECT j::a FROM t");
    singlestore().verified_stmt("SELECT j::$a FROM t");
    singlestore().verified_stmt("SELECT j::%a FROM t");
    singlestore().one_statement_parses_to("SELECT j ::$a", "SELECT j::$a");

    match singlestore().verified_expr("j::$a") {
        Expr::JsonKeyAccess { value, kind, key } => {
            assert_eq!(*value, Expr::Identifier(Ident::new("j")));
            assert_eq!(kind, JsonKeyAccessKind::Text);
            assert_eq!(key, Ident::new("a"));
        }
        other => panic!("expected json key access, got {other:?}"),
    }
    match singlestore().verified_expr("j::%a") {
        Expr::JsonKeyAccess { kind, .. } => assert_eq!(kind, JsonKeyAccessKind::Double),
        other => panic!("expected json key access, got {other:?}"),
    }
    match singlestore().verified_expr("j::a") {
        Expr::JsonKeyAccess { kind, .. } => assert_eq!(kind, JsonKeyAccessKind::Json),
        other => panic!("expected json key access, got {other:?}"),
    }
}

#[test]
fn parse_json_key_access_chains() {
    singlestore().verified_stmt("SELECT j::a::b::$c FROM t");
    singlestore().verified_stmt("SELECT models::`0`::$model FROM t");
    singlestore().verified_stmt("SELECT t.j::a::%b FROM t");
    singlestore().verified_stmt("SELECT j::a :> INT FROM t");
    singlestore().verified_stmt("SELECT j::$a :> DECIMAL(10,2) FROM t");

    match singlestore().verified_expr("j::a::$b") {
        Expr::JsonKeyAccess { value, kind, key } => {
            assert_eq!(kind, JsonKeyAccessKind::Text);
            assert_eq!(key, Ident::new("b"));
            assert!(matches!(*value, Expr::JsonKeyAccess { .. }));
        }
        other => panic!("expected json key access, got {other:?}"),
    }
}

#[test]
fn json_key_access_binds_tighter_than_plus() {
    match singlestore().verified_expr("a + j::%k") {
        Expr::BinaryOp { op, right, .. } => {
            assert_eq!(op, BinaryOperator::Plus);
            assert!(matches!(*right, Expr::JsonKeyAccess { .. }));
        }
        other => panic!("expected binary op, got {other:?}"),
    }
}

#[test]
fn json_key_access_in_clauses() {
    singlestore().verified_stmt("SELECT a FROM t WHERE j::$a = 'x' ORDER BY j::%b DESC");
    singlestore().verified_stmt("SELECT j::$a, COUNT(*) FROM t GROUP BY j::$a");
}

#[test]
fn json_and_cast_operators_without_whitespace() {
    singlestore().one_statement_parses_to(
        "SELECT a::b:>JSON, a::$s:>CHAR(1), a::%n!:>INT FROM j",
        "SELECT a::b :> JSON, a::$s :> CHAR(1), a::%n !:> INT FROM j",
    );
}

#[test]
fn json_double_access_versus_modulo() {
    match singlestore().expr_parses_to("a::%n%2", "a::%n % 2") {
        Expr::BinaryOp {
            left,
            op: BinaryOperator::Modulo,
            ..
        } => assert!(matches!(
            *left,
            Expr::JsonKeyAccess {
                kind: JsonKeyAccessKind::Double,
                ..
            }
        )),
        other => panic!("expected modulo, got {other:?}"),
    }
    match singlestore().expr_parses_to("a::b%c", "a::b % c") {
        Expr::BinaryOp {
            left,
            op: BinaryOperator::Modulo,
            ..
        } => assert!(matches!(
            *left,
            Expr::JsonKeyAccess {
                kind: JsonKeyAccessKind::Json,
                ..
            }
        )),
        other => panic!("expected modulo, got {other:?}"),
    }
}

#[test]
fn json_key_access_allows_whitespace_and_comments_before_the_key() {
    for sql in [
        "SELECT a :: b FROM j",
        "SELECT a::\nb FROM j",
        "SELECT a::/* c */b FROM j",
    ] {
        singlestore().one_statement_parses_to(sql, "SELECT a::b FROM j");
    }
    singlestore().one_statement_parses_to("SELECT a::$ s FROM j", "SELECT a::$s FROM j");
    singlestore().one_statement_parses_to(
        "SELECT j.a::b, j . a :: b FROM j",
        "SELECT j.a::b, j.a::b FROM j",
    );
}

#[test]
fn json_key_access_backtick_keys() {
    singlestore().verified_stmt(
        "SELECT a::arr::`0` + a::arr::`1`, a::`b`::%`c`, a::`key with space` FROM j",
    );
    singlestore()
        .parse_sql_statements("SELECT a::arr::0 FROM j")
        .unwrap_err();
}

#[test]
fn unary_minus_applies_to_the_whole_json_access() {
    match singlestore().verified_expr("-a::%n") {
        Expr::UnaryOp {
            op: sqlparser::ast::UnaryOperator::Minus,
            expr,
        } => assert!(matches!(*expr, Expr::JsonKeyAccess { .. })),
        other => panic!("expected unary minus, got {other:?}"),
    }
}

#[test]
fn update_json_key() {
    let sql = "UPDATE j SET a::$s = 'y', a::%n = 1.5, a::b::c = 8, id = 2 WHERE a::%n > 0";
    match singlestore().verified_stmt(sql) {
        sqlparser::ast::Statement::Update(update) => {
            let targets: Vec<String> = update
                .assignments
                .iter()
                .map(|assignment| assignment.target.to_string())
                .collect();
            assert_eq!(targets, ["a::$s", "a::%n", "a::b::c", "id"]);
            assert!(matches!(
                update.assignments[0].target,
                sqlparser::ast::AssignmentTarget::JsonKeyAccess(_)
            ));
            assert!(matches!(
                update.assignments[3].target,
                sqlparser::ast::AssignmentTarget::ColumnName(_)
            ));
        }
        other => panic!("expected UPDATE, got {other:?}"),
    }
    singlestore().verified_stmt("UPDATE j SET a::arr::`0` = 99");
    singlestore().verified_stmt("UPDATE t SET t.a::n = 3 WHERE id = 1");
    singlestore()
        .parse_sql_statements("UPDATE j SET a:: = 1")
        .unwrap_err();
}

#[test]
fn json_key_access_errors() {
    for sql in [
        "SELECT j::",
        "SELECT j::$",
        "SELECT j::%",
        "SELECT j::$1",
        "SELECT j::$'a'",
    ] {
        assert!(
            singlestore().parse_sql_statements(sql).is_err(),
            "should fail: {sql}"
        );
    }
}

#[test]
fn modulo_and_other_percent_unaffected() {
    singlestore().verified_stmt("SELECT a % b FROM t");
    singlestore().verified_stmt("SELECT '%' FROM t");
}

#[test]
fn parse_vector_infix_operators() {
    singlestore().verified_stmt("SELECT a <*> b FROM t");
    singlestore().verified_stmt("SELECT a <-> b FROM t");
    singlestore().one_statement_parses_to("SELECT a<*>b", "SELECT a <*> b");
    singlestore().one_statement_parses_to("SELECT a<->b", "SELECT a <-> b");
    singlestore()
        .verified_stmt("SELECT id FROM t ORDER BY v <*> '[1,2,3]' :> VECTOR(3) DESC LIMIT 5");
    singlestore().verified_stmt("SELECT id, v <-> w AS dist FROM t WHERE v <-> w < 0.5");

    match singlestore().verified_expr("a <*> b") {
        Expr::BinaryOp { op, .. } => assert_eq!(op, BinaryOperator::LtAsteriskGt),
        other => panic!("expected binary op, got {other:?}"),
    }
    match singlestore().verified_expr("a <-> b") {
        Expr::BinaryOp { op, .. } => assert_eq!(op, BinaryOperator::LtDashGt),
        other => panic!("expected binary op, got {other:?}"),
    }
}

#[test]
fn vector_operators_bind_looser_than_cast() {
    match singlestore().verified_expr("a <*> b :> BLOB") {
        Expr::BinaryOp { op, right, .. } => {
            assert_eq!(op, BinaryOperator::LtAsteriskGt);
            assert!(matches!(*right, Expr::Cast { .. }));
        }
        other => panic!("expected binary op, got {other:?}"),
    }
}

#[test]
fn comparison_with_negative_number_unaffected() {
    singlestore().one_statement_parses_to("SELECT a<-1 FROM t", "SELECT a < -1 FROM t");
}

#[test]
fn vector_infix_operator_errors() {
    for sql in [
        "SELECT a <*>",
        "SELECT a <->",
        "SELECT <*> b",
        "SELECT a <* > b",
    ] {
        assert!(
            singlestore().parse_sql_statements(sql).is_err(),
            "should fail: {sql}"
        );
    }
}

#[test]
fn vector_infix_operators_not_enabled_elsewhere() {
    let others: Vec<Box<dyn Dialect>> =
        vec![Box::new(MySqlDialect {}), Box::new(GenericDialect {})];
    for dialect in others {
        assert!(
            Parser::parse_sql(dialect.as_ref(), "SELECT a <*> b").is_err(),
            "{dialect:?} should reject <*>"
        );
    }
}

#[test]
fn parse_match_table_against() {
    singlestore().verified_stmt("SELECT * FROM t WHERE MATCH (TABLE t) AGAINST ('x')");
    singlestore().verified_stmt("SELECT * FROM t WHERE MATCH (TABLE db.t) AGAINST ('title:foo')");
    singlestore().verified_stmt("SELECT MATCH (TABLE t) AGAINST ('x') AS score FROM t");
    singlestore()
        .verified_stmt("SELECT * FROM t WHERE MATCH (TABLE t) AGAINST ('a') AND x > 1 ORDER BY id");
    singlestore().one_statement_parses_to(
        "SELECT * FROM t WHERE match(table t) against('x')",
        "SELECT * FROM t WHERE MATCH (TABLE t) AGAINST ('x')",
    );

    match singlestore().verified_expr("MATCH (TABLE db.t) AGAINST ('x')") {
        Expr::MatchTableAgainst {
            table,
            match_value,
            options,
        } => {
            assert_eq!(table.to_string(), "db.t");
            assert_eq!(match_value.to_string(), "'x'");
            assert_eq!(options, None);
        }
        other => panic!("expected MATCH TABLE, got {other:?}"),
    }
}

#[test]
fn match_against_columns_still_parses() {
    singlestore().verified_stmt("SELECT * FROM t WHERE MATCH (a, b) AGAINST ('x')");
    singlestore().verified_stmt("SELECT MATCH (a) AGAINST ('x' IN BOOLEAN MODE) FROM t");
}

#[test]
fn match_table_against_expressions_and_options() {
    singlestore().verified_stmt("SELECT * FROM t WHERE MATCH (TABLE t) AGAINST (@q)");
    singlestore()
        .verified_stmt("SELECT * FROM t WHERE MATCH (TABLE t) AGAINST (CONCAT('body:', 'hello'))");
    let sql = r#"MATCH (TABLE t) AGAINST ('body:hello' OPTIONS '{"score_mode":"max"}')"#;
    match singlestore().verified_expr(sql) {
        Expr::MatchTableAgainst { options, .. } => {
            assert_eq!(
                options.map(|options| options.to_string()),
                Some(r#"'{"score_mode":"max"}'"#.to_string())
            );
        }
        other => panic!("expected MATCH TABLE, got {other:?}"),
    }
    singlestore().verified_expr("MATCH (TABLE t) AGAINST ('body:hello' OPTIONS @o) > 0.5");
}

#[test]
fn vector_operators_without_whitespace() {
    singlestore().one_statement_parses_to(
        "SELECT v<*>w, v<->w, v<*>w>1, v<*>w<5, v<->w<-1, id<-1 FROM j",
        "SELECT v <*> w, v <-> w, v <*> w > 1, v <*> w < 5, v <-> w < -1, id < -1 FROM j",
    );
}

#[test]
fn vector_operators_bind_looser_than_arithmetic() {
    // Checked on the engine: `v <*> w + 1` is `v <*> (w + 1)`.
    match singlestore().verified_expr("v <*> w + 1") {
        Expr::BinaryOp {
            op: BinaryOperator::LtAsteriskGt,
            right,
            ..
        } => assert!(matches!(
            *right,
            Expr::BinaryOp {
                op: BinaryOperator::Plus,
                ..
            }
        )),
        other => panic!("expected dot product, got {other:?}"),
    }
    match singlestore().verified_expr("1 + v <*> w") {
        Expr::BinaryOp {
            left,
            op: BinaryOperator::LtAsteriskGt,
            ..
        } => assert!(matches!(
            *left,
            Expr::BinaryOp {
                op: BinaryOperator::Plus,
                ..
            }
        )),
        other => panic!("expected dot product, got {other:?}"),
    }
    match singlestore().verified_expr("v <-> w * 2") {
        Expr::BinaryOp {
            op: BinaryOperator::LtDashGt,
            right,
            ..
        } => assert!(matches!(
            *right,
            Expr::BinaryOp {
                op: BinaryOperator::Multiply,
                ..
            }
        )),
        other => panic!("expected distance, got {other:?}"),
    }
    match singlestore().verified_expr("-v <*> w") {
        Expr::BinaryOp {
            left,
            op: BinaryOperator::LtAsteriskGt,
            ..
        } => assert!(matches!(*left, Expr::UnaryOp { .. })),
        other => panic!("expected dot product, got {other:?}"),
    }
}

#[test]
fn vector_operators_bind_tighter_than_comparison() {
    match singlestore().verified_expr("NOT v <*> w > 5") {
        Expr::UnaryOp {
            op: sqlparser::ast::UnaryOperator::Not,
            expr,
        } => match *expr {
            Expr::BinaryOp {
                left,
                op: BinaryOperator::Gt,
                ..
            } => assert!(matches!(
                *left,
                Expr::BinaryOp {
                    op: BinaryOperator::LtAsteriskGt,
                    ..
                }
            )),
            other => panic!("expected comparison, got {other:?}"),
        },
        other => panic!("expected NOT, got {other:?}"),
    }
    match singlestore().verified_expr("v <*> w BETWEEN 10 AND 12") {
        Expr::Between { expr, .. } => assert!(matches!(
            *expr,
            Expr::BinaryOp {
                op: BinaryOperator::LtAsteriskGt,
                ..
            }
        )),
        other => panic!("expected BETWEEN, got {other:?}"),
    }
}

#[test]
fn parenthesized_vector_products_keep_their_parentheses() {
    singlestore().verified_stmt("SELECT (v <*> w) + (v <*> w), (v <-> w) * 2 FROM j");
}

#[test]
fn order_by_search_options() {
    let sql = r#"SELECT id FROM t ORDER BY v <*> '[1,2,3]' :> VECTOR(3) SEARCH_OPTIONS '{"k":10}' DESC LIMIT 3"#;
    let query = singlestore().verified_query(sql);
    match query.order_by.unwrap().kind {
        sqlparser::ast::OrderByKind::Expressions(exprs) => {
            assert_eq!(
                exprs[0].search_options.as_ref().map(|v| v.to_string()),
                Some(r#"'{"k":10}'"#.to_string())
            );
            assert_eq!(
                exprs[0].options.sort,
                Some(sqlparser::ast::OrderBySort::Desc)
            );
        }
        other => panic!("expected expressions, got {other:?}"),
    }
    singlestore().one_statement_parses_to(
        "SELECT id FROM t ORDER BY DOT_PRODUCT(v, w) SEARCH_OPTIONS = '{}'",
        "SELECT id FROM t ORDER BY DOT_PRODUCT(v, w) SEARCH_OPTIONS '{}'",
    );
    for sql in [
        "SELECT id FROM t ORDER BY v <*> w SEARCH_OPTIONS",
        "SELECT id FROM t ORDER BY v <*> w SEARCH_OPTIONS @o",
        "SELECT v <*> w SEARCH_OPTIONS '{}' FROM t",
    ] {
        singlestore().parse_sql_statements(sql).unwrap_err();
    }
    assert!(!MySqlDialect {}.supports_order_by_search_options());
}

#[test]
fn match_table_against_errors() {
    for sql in [
        "SELECT MATCH (TABLE) AGAINST ('x')",
        "SELECT MATCH (TABLE t)",
        "SELECT MATCH (TABLE t, u) AGAINST ('x')",
        "SELECT MATCH (TABLE t) AGAINST ()",
        "SELECT MATCH (TABLE t) AGAINST ('x' IN BOOLEAN MODE",
    ] {
        assert!(
            singlestore().parse_sql_statements(sql).is_err(),
            "should fail: {sql}"
        );
    }
}

#[test]
fn match_table_against_not_enabled_in_mysql() {
    Parser::parse_sql(&MySqlDialect {}, "SELECT MATCH (TABLE t) AGAINST ('x')").unwrap_err();
}

fn create_table(sql: &str) -> CreateTable {
    match singlestore().verified_stmt(sql) {
        Statement::CreateTable(create_table) => create_table,
        other => panic!("expected CREATE TABLE, got {other:?}"),
    }
}

fn first_single_store_key(sql: &str) -> SingleStoreKey {
    let create_table = create_table(sql);
    assert!(
        create_table.columns.iter().all(|c| c.name.value == "id"),
        "key must not be parsed as a column: {:?}",
        create_table.columns
    );
    match create_table.constraints.into_iter().next() {
        Some(TableConstraint::SingleStoreKey(key)) => key,
        other => panic!("expected a SingleStore key, got {other:?}"),
    }
}

#[test]
fn parse_create_table_storage_modifiers() {
    let table = create_table("CREATE ROWSTORE TABLE t (id INT)");
    assert!(table.rowstore && !table.reference && !table.temporary);

    let table = create_table("CREATE REFERENCE TABLE t (id INT)");
    assert!(!table.rowstore && table.reference);

    let table = create_table("CREATE ROWSTORE REFERENCE TABLE IF NOT EXISTS t (id INT)");
    assert!(table.rowstore && table.reference && table.if_not_exists);

    let table = create_table("CREATE ROWSTORE GLOBAL TEMPORARY TABLE t (id INT)");
    assert!(table.rowstore && table.temporary && table.global == Some(true));

    let table = create_table("CREATE ROWSTORE TEMPORARY TABLE t (id INT)");
    assert!(table.rowstore && table.temporary);

    let table = create_table("CREATE TABLE t (id INT)");
    assert!(!table.rowstore && !table.reference);
}

#[test]
fn create_table_storage_modifier_errors() {
    for sql in [
        "CREATE ROWSTORE VIEW v AS SELECT 1",
        "CREATE REFERENCE VIEW v AS SELECT 1",
        "CREATE REFERENCE ROWSTORE TABLE t (id INT)",
        "CREATE ROWSTORE INDEX i ON t (a)",
        "CREATE ROWSTORE",
        "CREATE ROWSTORE ROWSTORE TABLE t (id INT)",
    ] {
        assert!(
            singlestore().parse_sql_statements(sql).is_err(),
            "should fail: {sql}"
        );
    }
    Parser::parse_sql(&MySqlDialect {}, "CREATE ROWSTORE TABLE t (id INT)").unwrap_err();
}

#[test]
fn parse_shard_key() {
    match first_single_store_key("CREATE TABLE t (id INT, SHARD KEY (id))") {
        SingleStoreKey::Shard {
            index_type,
            columns,
            metadata_only,
            ..
        } => {
            assert_eq!(index_type, None);
            assert_eq!(columns.len(), 1);
            assert!(!metadata_only);
        }
        other => panic!("expected shard key, got {other:?}"),
    }
    match first_single_store_key("CREATE TABLE t (id INT, SHARD KEY ())") {
        SingleStoreKey::Shard { columns, .. } => assert!(columns.is_empty()),
        other => panic!("expected shard key, got {other:?}"),
    }
    match first_single_store_key("CREATE TABLE t (id INT, SHARD KEY USING HASH (id) METADATA_ONLY)")
    {
        SingleStoreKey::Shard {
            index_type,
            metadata_only,
            ..
        } => {
            assert_eq!(index_type, Some(IndexType::Hash));
            assert!(metadata_only);
        }
        other => panic!("expected shard key, got {other:?}"),
    }
    singlestore().one_statement_parses_to(
        "CREATE TABLE t (id INT, a INT, SHARD KEY(id, a))",
        "CREATE TABLE t (id INT, a INT, SHARD KEY (id, a))",
    );
}

#[test]
fn parse_sort_key() {
    match first_single_store_key("CREATE TABLE t (id INT, SORT KEY (id))") {
        SingleStoreKey::Sort { columns, .. } => assert_eq!(columns.len(), 1),
        other => panic!("expected sort key, got {other:?}"),
    }
    match first_single_store_key("CREATE TABLE t (id INT, SORT KEY (id DESC, a))") {
        SingleStoreKey::Sort { columns, .. } => {
            assert_eq!(columns.len(), 2);
            assert_eq!(columns[0].column.options.sort, Some(OrderBySort::Desc));
        }
        other => panic!("expected sort key, got {other:?}"),
    }
    match first_single_store_key("CREATE TABLE t (id INT, SORT KEY ())") {
        SingleStoreKey::Sort { columns, .. } => assert!(columns.is_empty()),
        other => panic!("expected sort key, got {other:?}"),
    }
}

#[test]
fn parse_column_group() {
    assert_eq!(
        first_single_store_key("CREATE TABLE t (id INT, COLUMN GROUP (*))"),
        SingleStoreKey::ColumnGroup { name: None }
    );
    assert_eq!(
        first_single_store_key("CREATE TABLE t (id INT, COLUMN GROUP cg (*))"),
        SingleStoreKey::ColumnGroup {
            name: Some(Ident::new("cg"))
        }
    );
}

#[test]
fn parse_clustered_columnstore_key() {
    let table = create_table("CREATE TABLE t (id INT, KEY () USING CLUSTERED COLUMNSTORE)");
    match table.constraints.as_slice() {
        [TableConstraint::Index(index)] => {
            assert!(index.columns.is_empty());
            assert_eq!(
                index.index_options,
                vec![IndexOption::Using(IndexType::ClusteredColumnstore)]
            );
        }
        other => panic!("expected index, got {other:?}"),
    }
    singlestore().verified_stmt("CREATE TABLE t (id INT, KEY (id) USING CLUSTERED COLUMNSTORE)");
    singlestore().verified_stmt("CREATE TABLE t (id INT, KEY (id) USING HASH)");
}

#[test]
fn columns_named_like_key_words_still_parse() {
    let table = create_table("CREATE TABLE t (id INT, sort INT, shard INT, `column` INT)");
    assert_eq!(table.columns.len(), 4);
    assert!(table.constraints.is_empty());
}

#[test]
fn named_shard_and_sort_keys() {
    match first_single_store_key("CREATE TABLE t (id INT, SHARD KEY sk (id))") {
        SingleStoreKey::Shard { name, .. } => assert_eq!(name, Some(Ident::new("sk"))),
        other => panic!("expected shard key, got {other:?}"),
    }
    match first_single_store_key("CREATE TABLE t (id INT, SORT KEY `id` (`id` DESC))") {
        SingleStoreKey::Sort { name, columns, .. } => {
            assert_eq!(name, Some(Ident::with_quote('`', "id")));
            assert_eq!(columns.len(), 1);
        }
        other => panic!("expected sort key, got {other:?}"),
    }
    // The names the engine prints for unnamed keys in SHOW CREATE TABLE.
    singlestore().verified_stmt(
        "CREATE TABLE t (a INT, SHARD KEY `__SHARDKEY` (a), SORT KEY `__UNORDERED` ())",
    );
    singlestore().verified_stmt("CREATE TABLE t (a INT, SHARD KEY sk USING HASH (a))");
}

#[test]
fn key_options_after_the_columns() {
    match first_single_store_key("CREATE ROWSTORE TABLE t (id INT, SHARD KEY (id) USING HASH)") {
        SingleStoreKey::Shard {
            index_type,
            index_options,
            ..
        } => {
            assert_eq!(index_type, None);
            assert_eq!(index_options, vec![IndexOption::Using(IndexType::Hash)]);
        }
        other => panic!("expected shard key, got {other:?}"),
    }
    singlestore().one_statement_parses_to(
        "CREATE ROWSTORE TABLE t (a INT, SHARD KEY sk (a) METADATA_ONLY USING HASH)",
        "CREATE ROWSTORE TABLE t (a INT, SHARD KEY sk (a) USING HASH METADATA_ONLY)",
    );
    match first_single_store_key(
        "CREATE TABLE t (id INT, SORT KEY (id) WITH (columnstore_segment_rows = 100000, columnstore_flush_bytes = 4194304))",
    ) {
        SingleStoreKey::Sort { index_options, .. } => match &index_options[..] {
            [IndexOption::With(options)] => assert_eq!(options.len(), 2),
            other => panic!("expected WITH options, got {other:?}"),
        },
        other => panic!("expected sort key, got {other:?}"),
    }
    singlestore().one_statement_parses_to(
        "CREATE TABLE t (a INT, SORT KEY `a` (`a`) WITH(COLUMNSTORE_SEGMENT_ROWS=100000))",
        "CREATE TABLE t (a INT, SORT KEY `a` (`a`) WITH (COLUMNSTORE_SEGMENT_ROWS = 100000))",
    );
    for sql in [
        "CREATE TABLE t (a INT, SORT KEY sk (a) USING CLUSTERED COLUMNSTORE)",
        "CREATE TABLE t (a INT, KEY (a) USING CLUSTERED COLUMNSTORE WITH (columnstore_segment_rows = 100000))",
        "CREATE TABLE t (a INT, UNIQUE KEY (a) UNENFORCED)",
        "CREATE TABLE t (a INT, UNIQUE KEY (a) UNENFORCED RELY)",
        "CREATE TABLE t (a INT, UNIQUE KEY (a) UNENFORCED NORELY)",
        "CREATE TABLE t (a INT, PRIMARY KEY (a) UNENFORCED RELY)",
    ] {
        singlestore().verified_stmt(sql);
    }
    for sql in [
        "CREATE TABLE t (a INT, SORT KEY (a) WITH (columnstore_segment_rows 100000 x))",
        "CREATE TABLE t (a INT, SHARD KEY USING BTREE sk (a))",
        "CREATE TABLE t (a INT, SHARD KEY sk)",
    ] {
        singlestore().parse_sql_statements(sql).unwrap_err();
    }
    for sql in [
        "CREATE TABLE t (a INT, UNIQUE KEY (a) UNENFORCED RELY)",
        "CREATE TABLE t (a INT, KEY (a) WITH (x = 1))",
    ] {
        TestedDialects::new(vec![Box::new(MySqlDialect {})])
            .parse_sql_statements(sql)
            .unwrap_err();
    }
}

#[test]
fn storage_words_as_names() {
    for sql in [
        "CREATE REFERENCE TABLE reference (a INT PRIMARY KEY)",
        "CREATE ROWSTORE TABLE rowstore (rowstore INT)",
        "CREATE TABLE t (`shard key` INT, SHARD KEY (`shard key`), SORT KEY (`shard key` DESC))",
        "SELECT rowstore.reference FROM rowstore AS reference JOIN reference AS rowstore",
    ] {
        singlestore().verified_stmt(sql);
    }
}

#[test]
fn create_table_keys_between_comments() {
    singlestore().one_statement_parses_to(
        r#"CREATE TABLE t (
  a INT, -- trailing comment
  # hash comment
  SHARD KEY(a), /* inline */ SORT KEY(a)
)"#,
        "CREATE TABLE t (a INT, SHARD KEY (a), SORT KEY (a))",
    );
}

#[test]
fn columnstore_key_errors() {
    for sql in [
        "CREATE TABLE t (id INT, SHARD KEY)",
        "CREATE TABLE t (id INT, SHARD KEY (id) METADATA)",
        "CREATE TABLE t (id INT, SORT KEY id)",
        "CREATE TABLE t (id INT, SORT KEY (id,))",
        "CREATE TABLE t (id INT, COLUMN GROUP (id))",
        "CREATE TABLE t (id INT, COLUMN GROUP cg)",
        "CREATE TABLE t (id INT, CONSTRAINT c SHARD KEY (id))",
    ] {
        assert!(
            singlestore().parse_sql_statements(sql).is_err(),
            "should fail: {sql}"
        );
    }
}

#[test]
fn columnstore_keys_not_enabled_in_mysql() {
    for sql in [
        "CREATE TABLE t (id INT, COLUMN GROUP (*))",
        "CREATE TABLE t (id INT, KEY () USING CLUSTERED COLUMNSTORE)",
    ] {
        assert!(
            Parser::parse_sql(&MySqlDialect {}, sql).is_err(),
            "MySQL should reject: {sql}"
        );
    }
}

#[test]
fn vector_and_special_column_types_round_trip() {
    singlestore().verified_stmt("CREATE TABLE t (v VECTOR(3))");
    singlestore()
        .verified_stmt("CREATE TABLE t (v VECTOR(3, F32), j JSON, g GEOGRAPHY, p GEOGRAPHYPOINT)");
    singlestore().verified_stmt("SELECT x :> VECTOR(3, I8) FROM t");
}

fn column_options(sql: &str) -> Vec<ColumnOption> {
    let table = create_table(sql);
    table
        .columns
        .into_iter()
        .last()
        .expect("a column")
        .options
        .into_iter()
        .map(|def| def.option)
        .collect()
}

fn dialect_specific(words: &[&str]) -> ColumnOption {
    ColumnOption::DialectSpecific(words.iter().map(|w| Token::make_keyword(w)).collect())
}

#[test]
fn parse_sparse_column_option() {
    assert_eq!(
        column_options("CREATE TABLE t (id INT, c INT SPARSE)"),
        vec![dialect_specific(&["SPARSE"])]
    );
    assert_eq!(
        column_options("CREATE TABLE t (c INT NULL SPARSE DEFAULT 0)")[1],
        dialect_specific(&["SPARSE"])
    );
}

#[test]
fn parse_series_timestamp_column_option() {
    assert_eq!(
        column_options("CREATE TABLE t (id INT, ts DATETIME(6) SERIES TIMESTAMP)"),
        vec![dialect_specific(&["SERIES", "TIMESTAMP"])]
    );
    singlestore().verified_stmt("CREATE TABLE t (ts DATETIME(6) NOT NULL SERIES TIMESTAMP)");
}

#[test]
fn parse_auto_increment_as_sequence() {
    assert_eq!(
        column_options("CREATE TABLE t (id BIGINT AUTO_INCREMENT AS SEQUENCE)"),
        vec![dialect_specific(&["AUTO_INCREMENT", "AS", "SEQUENCE"])]
    );
    assert_eq!(
        column_options("CREATE TABLE t (id BIGINT AUTO_INCREMENT)"),
        vec![dialect_specific(&["AUTO_INCREMENT"])]
    );
}

#[test]
fn column_option_errors() {
    for sql in [
        "CREATE TABLE t (c INT SERIES)",
        "CREATE TABLE t (c INT SERIES TIME)",
        "CREATE TABLE t (c INT AUTO_INCREMENT AS)",
    ] {
        assert!(
            singlestore().parse_sql_statements(sql).is_err(),
            "should fail: {sql}"
        );
    }
    Parser::parse_sql(&MySqlDialect {}, "CREATE TABLE t (c INT SPARSE)").unwrap_err();
}

#[test]
fn column_named_sparse_or_series_still_parses() {
    let table = create_table("CREATE TABLE t (sparse INT, series INT)");
    assert_eq!(table.columns.len(), 2);
}

fn table_options(sql: &str) -> Vec<SqlOption> {
    match create_table(sql).table_options {
        CreateTableOptions::Plain(options) => options,
        other => panic!("expected plain options, got {other:?}"),
    }
}

fn key_value(key: &str, value: Expr) -> SqlOption {
    SqlOption::KeyValue {
        key: Ident::new(key).into(),
        value,
    }
}

#[test]
fn parse_autostats_table_options() {
    assert_eq!(
        table_options("CREATE TABLE t (id INT) AUTOSTATS_ENABLED = true"),
        vec![key_value(
            "AUTOSTATS_ENABLED",
            Expr::value(Value::Boolean(true))
        )]
    );
    assert_eq!(
        table_options(
            "CREATE TABLE t (id INT) AUTOSTATS_CARDINALITY_MODE = INCREMENTAL AUTOSTATS_HISTOGRAM_MODE = CREATE AUTOSTATS_SAMPLING = ON"
        ),
        vec![
            key_value(
                "AUTOSTATS_CARDINALITY_MODE",
                Expr::Identifier(Ident::new("INCREMENTAL"))
            ),
            key_value("AUTOSTATS_HISTOGRAM_MODE", Expr::Identifier(Ident::new("CREATE"))),
            key_value("AUTOSTATS_SAMPLING", Expr::Identifier(Ident::new("ON"))),
        ]
    );
    singlestore()
        .verified_stmt("CREATE TABLE t (id INT) AUTOSTATS_ENABLED = false AUTO_INCREMENT = 5");
    singlestore().verified_stmt("CREATE ROWSTORE TABLE t (id INT) COMPRESSION = SPARSE");
}

#[test]
fn sql_mode_table_option() {
    singlestore().verified_stmt("CREATE TABLE t (a INT) SQL_MODE = 'STRICT_ALL_TABLES'");
    // The option list the engine prints in SHOW CREATE TABLE.
    singlestore().one_statement_parses_to(
        "CREATE TABLE t (a INT) AUTOSTATS_CARDINALITY_MODE=INCREMENTAL AUTOSTATS_HISTOGRAM_MODE=CREATE AUTOSTATS_SAMPLING=ON SQL_MODE='STRICT_ALL_TABLES,NO_AUTO_CREATE_USER' CHARACTER SET=`utf8mb4` COLLATE=`utf8mb4_bin`",
        "CREATE TABLE t (a INT) AUTOSTATS_CARDINALITY_MODE = INCREMENTAL AUTOSTATS_HISTOGRAM_MODE = CREATE AUTOSTATS_SAMPLING = ON SQL_MODE = 'STRICT_ALL_TABLES,NO_AUTO_CREATE_USER' CHARACTER SET = `utf8mb4` COLLATE = `utf8mb4_bin`",
    );
    TestedDialects::new(vec![Box::new(MySqlDialect {})])
        .parse_sql_statements("CREATE TABLE t (a INT) SQL_MODE = 'STRICT_ALL_TABLES'")
        .unwrap_err();
}

#[test]
fn column_options_as_emitted_by_show_create_table() {
    singlestore().one_statement_parses_to(
        "CREATE ROWSTORE TABLE `e3` (`id` bigint(20) NOT NULL AUTO_INCREMENT AS SEQUENCE, `a` int(11) DEFAULT NULL SPARSE, `ts` datetime(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6) SERIES TIMESTAMP, `b` varchar(20) CHARACTER SET utf8mb4 COLLATE utf8mb4_bin DEFAULT 'x\\'y')",
        "CREATE ROWSTORE TABLE `e3` (`id` BIGINT(20) NOT NULL AUTO_INCREMENT AS SEQUENCE, `a` INT(11) DEFAULT NULL SPARSE, `ts` DATETIME(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6) SERIES TIMESTAMP, `b` VARCHAR(20) CHARACTER SET utf8mb4 COLLATE utf8mb4_bin DEFAULT 'x''y')",
    );
    singlestore().verified_stmt(
        "CREATE ROWSTORE TABLE t (sparse INT SPARSE, series DATETIME SERIES TIMESTAMP, reference INT, rowstore INT)",
    );
}

#[test]
fn autostats_table_option_errors() {
    for sql in [
        "CREATE TABLE t (id INT) AUTOSTATS_ENABLED",
        "CREATE TABLE t (id INT) AUTOSTATS_ENABLED =",
        "CREATE TABLE t (id INT) AUTOSTATS_ENABLED = 'x' extra",
    ] {
        assert!(
            singlestore().parse_sql_statements(sql).is_err(),
            "should fail: {sql}"
        );
    }
    Parser::parse_sql(
        &MySqlDialect {},
        "CREATE TABLE t (id INT) AUTOSTATS_ENABLED = TRUE",
    )
    .unwrap_err();
}

fn only_constraint(sql: &str) -> TableConstraint {
    let mut constraints = create_table(sql).constraints;
    assert_eq!(constraints.len(), 1, "constraints of {sql}");
    constraints.remove(0)
}

fn index_options_literal(json: &str) -> Value {
    Value::SingleQuotedString(json.to_string())
}

#[test]
fn parse_vector_index() {
    match only_constraint(
        r#"CREATE TABLE t (id INT, v VECTOR(3), VECTOR INDEX ix (v) INDEX_OPTIONS '{"metric_type":"EUCLIDEAN_DISTANCE"}')"#,
    ) {
        TableConstraint::SingleStoreKey(SingleStoreKey::Vector {
            display_as_key,
            name,
            column,
            index_options,
        }) => {
            assert!(!display_as_key);
            assert_eq!(name, Some(Ident::new("ix")));
            assert_eq!(column, Ident::new("v"));
            let options = index_options.expect("index options");
            assert!(!options.equals);
            assert_eq!(
                options.value.value,
                index_options_literal(r#"{"metric_type":"EUCLIDEAN_DISTANCE"}"#)
            );
        }
        other => panic!("expected vector index, got {other:?}"),
    }
    match only_constraint("CREATE TABLE t (id INT, v VECTOR(3), VECTOR KEY (v))") {
        TableConstraint::SingleStoreKey(SingleStoreKey::Vector {
            display_as_key,
            name,
            index_options,
            ..
        }) => {
            assert!(display_as_key);
            assert_eq!(name, None);
            assert_eq!(index_options, None);
        }
        other => panic!("expected vector index, got {other:?}"),
    }
    singlestore().verified_stmt("CREATE TABLE t (id INT, v VECTOR(3), VECTOR INDEX (v))");
    singlestore().verified_stmt(
        "CREATE TABLE t (id INT, v VECTOR(3), VECTOR INDEX ix (v) INDEX_OPTIONS = '{}')",
    );
}

#[test]
fn parse_multi_value_index() {
    match only_constraint(
        "CREATE TABLE t (id INT, j JSON, MULTI VALUE INDEX (j) INDEX_OPTIONS = '{}')",
    ) {
        TableConstraint::SingleStoreKey(SingleStoreKey::MultiValue {
            display_as_key,
            name,
            column,
            index_options,
        }) => {
            assert!(!display_as_key);
            assert_eq!(name, None);
            assert_eq!(column, Ident::new("j"));
            let options = index_options.expect("index options");
            assert!(options.equals);
            assert_eq!(options.value.value, index_options_literal("{}"));
        }
        other => panic!("expected multi value index, got {other:?}"),
    }
    singlestore().verified_stmt("CREATE TABLE t (id INT, j JSON, MULTI VALUE INDEX mv (j))");
    singlestore().one_statement_parses_to(
        "CREATE TABLE t (id INT, j JSON, MULTI VALUE INDEX(j) INDEX_OPTIONS='{}')",
        "CREATE TABLE t (id INT, j JSON, MULTI VALUE INDEX (j) INDEX_OPTIONS = '{}')",
    );
    singlestore().verified_stmt(
        "CREATE TABLE t (id INT, j JSON, MULTI VALUE INDEX (j) INDEX_OPTIONS = '{\"a\":1}')",
    );
}

#[test]
fn parse_fulltext_version() {
    for (sql, version) in [
        (
            "CREATE TABLE t (a TEXT, FULLTEXT USING VERSION 2 ft (a))",
            Some(2),
        ),
        (
            "CREATE TABLE t (a TEXT, FULLTEXT USING VERSION 1 (a, b))",
            Some(1),
        ),
        ("CREATE TABLE t (a TEXT, FULLTEXT (a))", None),
        ("CREATE TABLE t (a TEXT, FULLTEXT KEY ft (a))", None),
    ] {
        match only_constraint(sql) {
            TableConstraint::FulltextOrSpatial(constraint) => {
                assert_eq!(constraint.using_version, version, "{sql}");
                assert!(constraint.fulltext);
            }
            other => panic!("expected fulltext, got {other:?}"),
        }
    }
}

#[test]
fn index_spellings_emitted_by_show_create_table() {
    match only_constraint("CREATE TABLE t (id INT, j JSON, MULTI VALUE KEY `mv` (`j`))") {
        TableConstraint::SingleStoreKey(SingleStoreKey::MultiValue { display_as_key, .. }) => {
            assert!(display_as_key)
        }
        other => panic!("expected multi value key, got {other:?}"),
    }
    singlestore().verified_stmt("CREATE TABLE t (b TEXT, FULLTEXT USING VERSION 2 KEY `ft` (`b`))");
    // The engine prints INDEX_OPTIONS as a double-quoted string with backslash escapes.
    singlestore().one_statement_parses_to(
        r#"CREATE TABLE t (v VECTOR(2), VECTOR KEY `ivf` (`v`) INDEX_OPTIONS="{\"index_type\":\"IVF_FLAT\"}")"#,
        r#"CREATE TABLE t (v VECTOR(2), VECTOR KEY `ivf` (`v`) INDEX_OPTIONS = "{""index_type"":""IVF_FLAT""}")"#,
    );
}

#[test]
fn fulltext_index_options() {
    let sql = r#"CREATE TABLE t (a TEXT, b TEXT, FULLTEXT USING VERSION 2 ft (a, b) INDEX_OPTIONS '{"analyzer":"standard"}')"#;
    match only_constraint(sql) {
        TableConstraint::FulltextOrSpatial(constraint) => {
            let options = constraint.index_options.expect("index options");
            assert!(!options.equals);
            assert_eq!(
                options.value.value,
                index_options_literal(r#"{"analyzer":"standard"}"#)
            );
        }
        other => panic!("expected fulltext, got {other:?}"),
    }
    singlestore().verified_stmt(sql);
    singlestore().verified_stmt(
        "CREATE TABLE t (a TEXT, FULLTEXT USING VERSION 2 (a) INDEX_OPTIONS = '{}')",
    );
    TestedDialects::new(vec![Box::new(MySqlDialect {})])
        .parse_sql_statements("CREATE TABLE t (a TEXT, FULLTEXT (a) INDEX_OPTIONS '{}')")
        .unwrap_err();
}

#[test]
fn vector_and_multi_as_names_next_to_their_indexes() {
    singlestore().verified_stmt(
        "CREATE TABLE t (id INT, series TIMESTAMP SERIES TIMESTAMP, sparse INT, vector VECTOR(2) NOT NULL, multi JSON, VECTOR INDEX (vector))",
    );
}

#[test]
fn vector_multi_value_and_fulltext_errors() {
    for sql in [
        "CREATE TABLE t (v VECTOR(3), VECTOR INDEX ix (v, w))",
        "CREATE TABLE t (v VECTOR(3), VECTOR INDEX ix ())",
        "CREATE TABLE t (v VECTOR(3), VECTOR INDEX ix (v) INDEX_OPTIONS)",
        "CREATE TABLE t (v VECTOR(3), VECTOR INDEX ix (v) INDEX_OPTIONS 5)",
        "CREATE TABLE t (j JSON, MULTI VALUE INDEX (j, k))",
        "CREATE TABLE t (a TEXT, FULLTEXT USING VERSION 3 (a))",
        "CREATE TABLE t (a TEXT, FULLTEXT USING VERSION (a))",
        "CREATE TABLE t (a TEXT, FULLTEXT USING VERSION two (a))",
        "CREATE TABLE t (a TEXT, FULLTEXT USING 2 (a))",
    ] {
        assert!(
            singlestore().parse_sql_statements(sql).is_err(),
            "should fail: {sql}"
        );
    }
    for sql in [
        "CREATE TABLE t (v VECTOR(3), VECTOR INDEX ix (v))",
        "CREATE TABLE t (j JSON, MULTI VALUE INDEX (j))",
        "CREATE TABLE t (a TEXT, FULLTEXT USING VERSION 2 (a))",
    ] {
        assert!(
            Parser::parse_sql(&MySqlDialect {}, sql).is_err(),
            "MySQL should reject: {sql}"
        );
    }
}

#[test]
fn columns_named_vector_or_multi_still_parse() {
    let table = create_table("CREATE TABLE t (vector INT, multi INT, `fulltext` INT)");
    assert_eq!(table.columns.len(), 3);
    assert!(table.constraints.is_empty());
}

#[test]
fn parse_on_duplicate_key_delete() {
    let sql = "INSERT INTO t (a, b) VALUES (1, 2) ON DUPLICATE KEY DELETE WHEN b + VALUES(b) <= 0 ELSE UPDATE b = b + 1, c = 2";
    match singlestore().verified_stmt(sql) {
        Statement::Insert(insert) => match insert.on {
            Some(OnInsert::DuplicateKeyDelete { when, else_update }) => {
                assert!(matches!(when, Expr::BinaryOp { .. }));
                assert_eq!(else_update.len(), 2);
            }
            other => panic!("expected DELETE WHEN, got {other:?}"),
        },
        other => panic!("expected INSERT, got {other:?}"),
    }
    singlestore().verified_stmt(
        "INSERT INTO t SELECT a, b FROM u ON DUPLICATE KEY DELETE WHEN a = 1 ELSE UPDATE b = 2",
    );
    singlestore()
        .verified_stmt("INSERT INTO t (a) VALUES (1) ON DUPLICATE KEY UPDATE a = VALUES(a)");
}

#[test]
fn on_duplicate_key_delete_when_case_with_its_own_else() {
    let sql = "INSERT INTO t (id, d) VALUES (1, 2) ON DUPLICATE KEY DELETE WHEN CASE WHEN d > 5 THEN 1 ELSE 0 END ELSE UPDATE d = 1";
    match singlestore().verified_stmt(sql) {
        Statement::Insert(insert) => match insert.on {
            Some(OnInsert::DuplicateKeyDelete { when, else_update }) => {
                assert!(matches!(when, Expr::Case { .. }));
                assert_eq!(else_update.len(), 1);
            }
            other => panic!("expected ON DUPLICATE KEY DELETE, got {other:?}"),
        },
        other => panic!("expected INSERT, got {other:?}"),
    }
    singlestore().verified_stmt(
        "INSERT INTO t (id, d) SELECT a, b FROM s ON DUPLICATE KEY DELETE WHEN d IS NULL ELSE UPDATE d = VALUES(d)",
    );
}

#[test]
fn on_duplicate_key_delete_errors() {
    for sql in [
        "INSERT INTO t (a) VALUES (1) ON DUPLICATE KEY DELETE",
        "INSERT INTO t (a) VALUES (1) ON DUPLICATE KEY DELETE WHEN a = 1",
        "INSERT INTO t (a) VALUES (1) ON DUPLICATE KEY DELETE WHEN a = 1 ELSE",
        "INSERT INTO t (a) VALUES (1) ON DUPLICATE KEY DELETE WHEN a = 1 ELSE UPDATE",
        "INSERT INTO t (a) VALUES (1) ON DUPLICATE KEY DELETE ELSE UPDATE a = 1",
    ] {
        assert!(
            singlestore().parse_sql_statements(sql).is_err(),
            "should fail: {sql}"
        );
    }
    Parser::parse_sql(
        &MySqlDialect {},
        "INSERT INTO t (a) VALUES (1) ON DUPLICATE KEY DELETE WHEN a = 1 ELSE UPDATE a = 2",
    )
    .unwrap_err();
}

fn alter_table(sql: &str) -> AlterTable {
    match singlestore().verified_stmt(sql) {
        Statement::AlterTable(alter) => alter,
        other => panic!("expected ALTER TABLE, got {other:?}"),
    }
}

#[test]
fn parse_alter_online_table() {
    let alter = alter_table("ALTER ONLINE TABLE t ADD COLUMN c INT");
    assert_eq!(alter.table_type, Some(AlterTableType::Online));
    assert_eq!(alter.timeout, None);
    assert_eq!(
        alter_table("ALTER TABLE t ADD COLUMN c INT").table_type,
        None
    );
}

#[test]
fn parse_alter_table_timeout() {
    let alter = alter_table("ALTER TABLE t ADD COLUMN c INT, DROP COLUMN d TIMEOUT 1000");
    assert_eq!(alter.operations.len(), 2);
    assert_eq!(alter.timeout, Some(1000));
    assert_eq!(
        alter_table("ALTER ONLINE TABLE t MODIFY COLUMN c BIGINT TIMEOUT 5").timeout,
        Some(5)
    );
}

#[test]
fn parse_alter_undo_population() {
    let alter = alter_table("ALTER TABLE t UNDO POPULATION");
    assert_eq!(alter.operations, vec![AlterTableOperation::UndoPopulation]);
}

#[test]
fn parse_alter_column_group() {
    let alter = alter_table("ALTER TABLE t DROP COLUMN GROUP cg");
    assert_eq!(
        alter.operations,
        vec![AlterTableOperation::DropColumnGroup {
            name: Ident::new("cg")
        }]
    );
    match alter_table("ALTER TABLE t ADD COLUMN GROUP cg (*)")
        .operations
        .as_slice()
    {
        [AlterTableOperation::AddConstraint {
            constraint: TableConstraint::SingleStoreKey(SingleStoreKey::ColumnGroup { name }),
            ..
        }] => assert_eq!(name, &Some(Ident::new("cg"))),
        other => panic!("expected ADD COLUMN GROUP, got {other:?}"),
    }
    // plain column drop and a column that is merely called "cg" keep working
    singlestore().verified_stmt("ALTER TABLE t DROP COLUMN cg");
}

#[test]
fn parse_alter_table_options() {
    for (sql, key) in [
        ("ALTER TABLE t AUTOSTATS_ENABLED = ON", "AUTOSTATS_ENABLED"),
        (
            "ALTER TABLE t AUTOSTATS_SAMPLING = OFF",
            "AUTOSTATS_SAMPLING",
        ),
        ("ALTER TABLE t BACKGROUND_MERGER = ON", "BACKGROUND_MERGER"),
        ("ALTER TABLE t COMPRESSION = SPARSE", "COMPRESSION"),
        ("ALTER TABLE t COMPRESSION = NONE", "COMPRESSION"),
    ] {
        match alter_table(sql).operations.as_slice() {
            [AlterTableOperation::TableOption(SqlOption::KeyValue { key: k, .. })] => {
                assert_eq!(k.to_string(), key, "{sql}")
            }
            other => panic!("expected table option for {sql}, got {other:?}"),
        }
    }
    singlestore().verified_stmt("ALTER TABLE t COMMENT = 'x'");
    singlestore().verified_stmt("ALTER TABLE t AUTO_INCREMENT = 5");
}

#[test]
fn alter_table_extension_errors() {
    for sql in [
        "ALTER ONLINE t ADD COLUMN c INT",
        "ALTER ONLINE TABLE",
        "ALTER TABLE t ADD COLUMN c INT TIMEOUT",
        "ALTER TABLE t ADD COLUMN c INT TIMEOUT abc",
        "ALTER TABLE t UNDO",
        "ALTER TABLE t UNDO POPULATION extra",
        "ALTER TABLE t DROP COLUMN GROUP",
        "ALTER TABLE t AUTOSTATS_ENABLED",
        "ALTER TABLE t BACKGROUND_MERGER",
    ] {
        assert!(
            singlestore().parse_sql_statements(sql).is_err(),
            "should fail: {sql}"
        );
    }
    for sql in [
        "ALTER ONLINE TABLE t ADD COLUMN c INT",
        "ALTER TABLE t UNDO POPULATION",
        "ALTER TABLE t ADD COLUMN c INT TIMEOUT 5",
        "ALTER TABLE t AUTOSTATS_ENABLED = ON",
    ] {
        assert!(
            Parser::parse_sql(&MySqlDialect {}, sql).is_err(),
            "MySQL should reject: {sql}"
        );
    }
}

fn optimize_mode(sql: &str) -> Option<OptimizeMode> {
    match singlestore().verified_stmt(sql) {
        Statement::OptimizeTable { mode, .. } => mode,
        other => panic!("expected OPTIMIZE, got {other:?}"),
    }
}

#[test]
fn parse_optimize_table_modes() {
    assert_eq!(optimize_mode("OPTIMIZE TABLE t"), None);
    assert_eq!(
        optimize_mode("OPTIMIZE TABLE t FULL"),
        Some(OptimizeMode::Full)
    );
    assert_eq!(
        optimize_mode("OPTIMIZE TABLE t FLUSH"),
        Some(OptimizeMode::Flush)
    );
    assert_eq!(
        optimize_mode("OPTIMIZE TABLE t FIX_ALTER"),
        Some(OptimizeMode::FixAlter)
    );
    assert_eq!(
        optimize_mode("OPTIMIZE TABLE t INDEX"),
        Some(OptimizeMode::Index)
    );
    assert_eq!(
        optimize_mode("OPTIMIZE TABLE t FIX_FULLTEXT"),
        Some(OptimizeMode::FixFulltext)
    );
    assert_eq!(
        optimize_mode("OPTIMIZE TABLE t VECTOR_INDEX ix"),
        Some(OptimizeMode::VectorIndex(Ident::new("ix")))
    );
    assert_eq!(
        optimize_mode("OPTIMIZE TABLE db.t FLUSH"),
        Some(OptimizeMode::Flush)
    );
}

#[test]
fn parse_optimize_warm_blob_cache() {
    assert_eq!(
        optimize_mode("OPTIMIZE TABLE t WARM BLOB CACHE FOR INDEX ix"),
        Some(OptimizeMode::WarmBlobCache(WarmBlobCacheTarget::Index(
            Ident::new("ix")
        )))
    );
    assert_eq!(
        optimize_mode("OPTIMIZE TABLE t WARM BLOB CACHE FOR COLUMN a, b"),
        Some(OptimizeMode::WarmBlobCache(WarmBlobCacheTarget::Columns(
            vec![Ident::new("a"), Ident::new("b")]
        )))
    );
    assert_eq!(
        optimize_mode("OPTIMIZE TABLE t WARM BLOB CACHE FOR COLUMN *"),
        Some(OptimizeMode::WarmBlobCache(WarmBlobCacheTarget::AllColumns))
    );
}

#[test]
fn timeout_as_column_name_and_as_clause() {
    for (sql, expected) in [
        ("ALTER TABLE s ADD COLUMN timeout INT", None),
        ("ALTER TABLE s DROP COLUMN timeout", None),
        ("ALTER TABLE s DROP timeout TIMEOUT 5", Some(5)),
        (
            "ALTER TABLE s ADD COLUMN x1 INT DEFAULT 0 TIMEOUT 5000",
            Some(5000),
        ),
        (
            "ALTER TABLE s DROP COLUMN c, DROP COLUMN d TIMEOUT 1000",
            Some(1000),
        ),
    ] {
        match singlestore().verified_stmt(sql) {
            Statement::AlterTable(AlterTable { timeout, .. }) => {
                assert_eq!(timeout, expected, "{sql}")
            }
            other => panic!("expected ALTER TABLE, got {other:?}"),
        }
    }
}

#[test]
fn alter_and_optimize_words_as_table_names() {
    for sql in [
        "OPTIMIZE TABLE flush FLUSH",
        "OPTIMIZE TABLE `full` FULL",
        "ALTER ONLINE TABLE online ADD COLUMN a INT",
    ] {
        singlestore().verified_stmt(sql);
    }
}

#[test]
fn optimize_table_errors() {
    for sql in [
        "OPTIMIZE TABLE",
        "OPTIMIZE TABLE t VECTOR_INDEX",
        "OPTIMIZE TABLE t WARM BLOB CACHE",
        "OPTIMIZE TABLE t WARM BLOB CACHE FOR",
        "OPTIMIZE TABLE t WARM BLOB CACHE FOR COLUMN",
        "OPTIMIZE TABLE t WARM BLOB CACHE FOR INDEX",
        "OPTIMIZE TABLE t WARM CACHE FOR COLUMN a",
        "OPTIMIZE TABLE t FULL FLUSH",
        "OPTIMIZE TABLE t, u",
    ] {
        assert!(
            singlestore().parse_sql_statements(sql).is_err(),
            "should fail: {sql}"
        );
    }
    Parser::parse_sql(&MySqlDialect {}, "OPTIMIZE TABLE t FLUSH").unwrap_err();
}

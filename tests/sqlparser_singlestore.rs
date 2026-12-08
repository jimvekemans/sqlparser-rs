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
    AlterPipelineOperation, AlterTable, AlterTableOperation, AlterTableType, AnalyzeHistograms,
    ArrayElemTypeDef, BinaryOperator, CastKind, ColumnOption, CreatePipeline, CreateTable,
    CreateTableOptions, DataType, DescribeAlias, Expr, Ident, IndexOption, IndexType, JoinOperator,
    JsonKeyAccessKind, LoadDataColumn, LoadDataCompression, LoadDataErrorMode, LoadDataFormat,
    LoadDataPath, LoadDataSource, LoadDataSourceKind, LoadDataTarget, LockType, OnInsert,
    OptimizeMode, OrderBySort, PipelineOption, PipelineSetting, PipelineStatement, PipelineTarget,
    QueryInto, RenameTableNameKind, SelectItem, SetExpr, Setting, ShowCreateObject, SingleStoreKey,
    SingleStoreLoadData, SkipErrorKind, SqlOption, Statement, TableConstraint, TableFactor,
    UpdateTableFromKind, Value, WarmBlobCacheTarget,
};
use sqlparser::dialect::HiveDialect;
use sqlparser::dialect::{
    dialect_from_str, Dialect, GenericDialect, MySqlDialect, PostgreSqlDialect, SingleStoreDialect,
    SnowflakeDialect,
};
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, Tokenizer};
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

fn load_data(sql: &str) -> SingleStoreLoadData {
    match singlestore().verified_stmt(sql) {
        Statement::SingleStoreLoadData(load) => load,
        other => panic!("expected LOAD DATA, got {other:?}"),
    }
}

fn pipeline(sql: &str) -> CreatePipeline {
    match singlestore().verified_stmt(sql) {
        Statement::CreatePipeline(create) => create,
        other => panic!("expected CREATE PIPELINE, got {other:?}"),
    }
}

fn pipeline_statement(sql: &str) -> PipelineStatement {
    match singlestore().verified_stmt(sql) {
        Statement::Pipeline(statement) => statement,
        other => panic!("expected a pipeline statement, got {other:?}"),
    }
}

#[test]
fn parse_load_data_csv() {
    let load = load_data(
        "LOAD DATA LOCAL INFILE 'orders.csv' SKIP DUPLICATE KEY ERRORS INTO TABLE orders FIELDS TERMINATED BY ',' ERRORS HANDLE 'orders_errors'",
    );
    assert_eq!(
        load.source,
        LoadDataSource::Infile {
            local: true,
            path: "orders.csv".into()
        }
    );
    assert_eq!(
        load.error_mode,
        Some(LoadDataErrorMode::Skip(SkipErrorKind::DuplicateKey))
    );
    assert_eq!(load.errors_handle.as_deref(), Some("orders_errors"));
    match &load.target {
        LoadDataTarget::Table(name) => assert_eq!(name.to_string(), "orders"),
        other => panic!("expected table, got {other:?}"),
    }
    match load.format {
        LoadDataFormat::Csv(options) => {
            let fields = options.fields.expect("fields");
            assert_eq!(fields.terminated_by.as_deref(), Some(","));
            assert!(!fields.columns_keyword);
        }
        other => panic!("expected CSV, got {other:?}"),
    }
}

#[test]
fn parse_load_data_csv_options() {
    let load = load_data(
        r#"LOAD DATA LOCAL INFILE 'sales.csv' INTO TABLE sales CHARACTER SET utf8 FIELDS TERMINATED BY ',' OPTIONALLY ENCLOSED BY '"' ESCAPED BY '\\' LINES STARTING BY 'x' TERMINATED BY '\n' TRAILING NULLCOLS NULL DEFINED BY 'NULL' OPTIONALLY ENCLOSED IGNORE 1 LINES (@id, amount) SET sale_id = @id WHERE amount > 0 MAX_ERRORS 50"#,
    );
    assert_eq!(load.character_set, Some(Ident::new("utf8")));
    assert_eq!(load.columns.len(), 2);
    assert_eq!(load.columns[0].target, Ident::new("@id"));
    assert_eq!(load.set.len(), 1);
    assert!(load.selection.is_some());
    assert_eq!(load.max_errors, Some(50));
    match load.format {
        LoadDataFormat::Csv(options) => {
            let fields = options.fields.expect("fields");
            assert!(fields.optionally_enclosed);
            assert_eq!(fields.enclosed_by.as_deref(), Some("\""));
            assert_eq!(fields.escaped_by.as_deref(), Some("\\"));
            let lines = options.lines.expect("lines");
            assert_eq!(lines.terminated_by.as_deref(), Some("\n"));
            assert_eq!(lines.starting_by.as_deref(), Some("x"));
            assert!(options.trailing_nullcols);
            let null = options.null_defined_by.expect("null defined by");
            assert!(null.optionally_enclosed);
            assert_eq!(options.ignore_lines, Some(1));
        }
        other => panic!("expected CSV, got {other:?}"),
    }
    singlestore().verified_stmt("LOAD DATA INFILE 'f' INTO TABLE t COLUMNS TERMINATED BY ';'");
    singlestore().verified_stmt("LOAD DATA INFILE 'f' INTO TABLE t");
    singlestore().verified_stmt("LOAD DATA INFILE 'f' INTO TABLE t (a, b)");
}

#[test]
fn parse_load_data_set_with_functions() {
    singlestore().verified_stmt(
        "LOAD DATA LOCAL INFILE '/tmp/products.csv' INTO TABLE products FIELDS TERMINATED BY ',' (@id, @name, @cat) SET product_id = @id, product_name = UPPER(TRIM(@name)), category = LOWER(TRIM(@cat))",
    );
}

#[test]
fn parse_load_data_error_modes() {
    for (sql, mode) in [
        (
            "LOAD DATA INFILE 'f' REPLACE INTO TABLE t",
            LoadDataErrorMode::Replace,
        ),
        (
            "LOAD DATA INFILE 'f' IGNORE INTO TABLE t",
            LoadDataErrorMode::Ignore,
        ),
        (
            "LOAD DATA INFILE 'f' SKIP ALL ERRORS INTO TABLE t",
            LoadDataErrorMode::Skip(SkipErrorKind::All),
        ),
        (
            "LOAD DATA INFILE 'f' SKIP CONSTRAINT ERRORS INTO TABLE t",
            LoadDataErrorMode::Skip(SkipErrorKind::Constraint),
        ),
        (
            "LOAD DATA INFILE 'f' SKIP PARSER ERRORS INTO TABLE t",
            LoadDataErrorMode::Skip(SkipErrorKind::Parser),
        ),
    ] {
        assert_eq!(load_data(sql).error_mode, Some(mode), "{sql}");
    }
}

#[test]
fn parse_load_data_json_mapping() {
    let load = load_data(
        "LOAD DATA LOCAL INFILE 'events.json' INTO TABLE events FORMAT JSON (event_type <- event_type, user_id <- user_id, page <- details::page, rest <- % DEFAULT NULL)",
    );
    assert_eq!(load.format, LoadDataFormat::Json { bson: false });
    assert!(!load.columns_before_format);
    assert_eq!(load.columns.len(), 4);
    assert_eq!(
        load.columns[2],
        LoadDataColumn {
            target: Ident::new("page"),
            source: Some(LoadDataPath {
                percent: false,
                keys: vec![Ident::new("details"), Ident::new("page")],
            }),
            default: None,
        }
    );
    assert_eq!(
        load.columns[3].source,
        Some(LoadDataPath {
            percent: true,
            keys: vec![]
        })
    );
    assert!(load.columns[3].default.is_some());
    singlestore().verified_stmt("LOAD DATA INFILE 'f' INTO TABLE t FORMAT BSON (a <- b)");
    singlestore().verified_stmt("LOAD DATA INFILE 'f' INTO TABLE t FORMAT JSON (a <- %::x::y)");
    singlestore().verified_stmt("LOAD DATA INFILE 'f' INTO TABLE t FORMAT JSON (`a` <- `k`::`v`)");
}

#[test]
fn parse_load_data_parquet_and_cloud_sources() {
    let load = load_data(
        r#"LOAD DATA S3 'my-bucket/orders/' CONFIG '{"region":"us-east-1"}' CREDENTIALS '{"aws_access_key_id":"<id>"}' INTO TABLE orders (`id` <- %::id, `amount` <- % DEFAULT NULL) FORMAT PARQUET"#,
    );
    assert!(load.columns_before_format);
    assert_eq!(load.format, LoadDataFormat::Parquet { timezone: None });
    match &load.source {
        LoadDataSource::Cloud {
            kind,
            location,
            config,
            credentials,
        } => {
            assert_eq!(*kind, LoadDataSourceKind::S3);
            assert_eq!(location, "my-bucket/orders/");
            assert_eq!(config.as_deref(), Some(r#"{"region":"us-east-1"}"#));
            assert!(credentials.is_some());
        }
        other => panic!("expected cloud source, got {other:?}"),
    }
    singlestore().one_statement_parses_to(
        "LOAD DATA S3 'b' CREDENTIALS '{}' CONFIG '{}' INTO TABLE t FORMAT PARQUET",
        "LOAD DATA S3 'b' CONFIG '{}' CREDENTIALS '{}' INTO TABLE t FORMAT PARQUET",
    );
    singlestore()
        .verified_stmt("LOAD DATA LINK my_link 'bucket/path' INTO TABLE t (a <- %) FORMAT PARQUET");
    singlestore().verified_stmt(
        "LOAD DATA GCS 'b' CREDENTIALS '{}' INTO TABLE t FORMAT PARQUET (a <- %) TIMEZONE 'UTC'",
    );
    singlestore().verified_stmt("LOAD DATA AZURE 'c' INTO TABLE t FORMAT ICEBERG (a <- %)");
    singlestore().verified_stmt("LOAD DATA HDFS 'hdfs://h:9000/d' INTO TABLE t");
}

#[test]
fn parse_load_data_compression_and_avro() {
    let load = load_data("LOAD DATA LOCAL INFILE 'f.gz' COMPRESSION GZIP INTO TABLE t");
    assert_eq!(load.compression, Some(LoadDataCompression::Gzip));
    for algo in ["AUTO", "NONE", "LZ4"] {
        singlestore().verified_stmt(&format!(
            "LOAD DATA INFILE 'f' COMPRESSION {algo} INTO TABLE t"
        ));
    }
    let load = load_data(
        "LOAD DATA INFILE 'f' INTO TABLE t FORMAT AVRO SCHEMA REGISTRY 'host:8081' (a <- b) SCHEMA '{}'",
    );
    assert_eq!(
        load.format,
        LoadDataFormat::Avro {
            schema_registry: Some("host:8081".into()),
            schema: Some("{}".into())
        }
    );
}

#[test]
fn load_data_errors() {
    for sql in [
        "LOAD DATA INFILE 'f'",
        "LOAD DATA INFILE 'f' INTO t",
        "LOAD DATA INFILE INTO TABLE t",
        "LOAD DATA LOCAL 'f' INTO TABLE t",
        "LOAD DATA INFILE 'f' SKIP ERRORS INTO TABLE t",
        "LOAD DATA INFILE 'f' SKIP DUPLICATE ERRORS INTO TABLE t",
        "LOAD DATA INFILE 'f' COMPRESSION ZIP INTO TABLE t",
        "LOAD DATA INFILE 'f' INTO TABLE t FORMAT XML",
        "LOAD DATA INFILE 'f' INTO TABLE t FORMAT JSON (a <-)",
        "LOAD DATA INFILE 'f' INTO TABLE t FORMAT JSON (a < b)",
        "LOAD DATA INFILE 'f' INTO TABLE t (a,)",
        "LOAD DATA INFILE 'f' INTO TABLE t IGNORE LINES",
        "LOAD DATA INFILE 'f' INTO TABLE t MAX_ERRORS",
        "LOAD DATA INFILE 'f' INTO TABLE t ERRORS HANDLE",
        "LOAD DATA INFILE 'f' INTO PROCEDURE p",
        "LOAD DATA S3 INTO TABLE t",
        "LOAD DATA INFILE 'f' INTO TABLE t FIELDS TERMINATED BY",
        "LOAD DATA INFILE 'f' INTO TABLE t extra",
        "LOAD DATA INFILE 'f' BATCH_INTERVAL 5 INTO TABLE t",
    ] {
        assert!(
            singlestore().parse_sql_statements(sql).is_err(),
            "should fail: {sql}"
        );
    }
}

#[test]
fn load_data_not_enabled_elsewhere() {
    Parser::parse_sql(&MySqlDialect {}, "LOAD DATA INFILE 'f' INTO TABLE t").unwrap_err();
    Parser::parse_sql(&GenericDialect {}, "LOAD DATA S3 'b' INTO TABLE t").unwrap_err();
    // Hive's LOAD DATA INPATH keeps working in Hive, and is untouched here.
    Parser::parse_sql(
        &HiveDialect {},
        "LOAD DATA LOCAL INPATH '/tmp/x' INTO TABLE t",
    )
    .expect("Hive LOAD DATA");
}

#[test]
fn parse_create_pipeline_kafka() {
    let create = pipeline("CREATE PIPELINE pipeline_name AS LOAD DATA KAFKA 'host.example.com/my-topic' INTO TABLE table_name");
    assert!(!create.or_replace && !create.aggregator && !create.if_not_exists);
    assert_eq!(create.name.to_string(), "pipeline_name");
    match &create.load_data.source {
        LoadDataSource::Cloud { kind, location, .. } => {
            assert_eq!(*kind, LoadDataSourceKind::Kafka);
            assert_eq!(location, "host.example.com/my-topic");
        }
        other => panic!("expected kafka source, got {other:?}"),
    }
    let create = pipeline(
        "CREATE PIPELINE p AS LOAD DATA KAFKA 'h/t' INTO TABLE t FORMAT JSON (col_a <- json_a) KAFKA KEY (col_b <- json_b)",
    );
    assert_eq!(create.load_data.columns.len(), 1);
    assert_eq!(create.load_data.kafka_key.len(), 1);
    singlestore().verified_stmt(
        r#"CREATE PIPELINE p AS LOAD DATA KAFKA 'h/test' CONFIG '{"sasl.username":"K"}' CREDENTIALS '{"sasl.password":"S"}' INTO TABLE t"#,
    );
}

#[test]
fn parse_create_pipeline_s3_json() {
    singlestore().verified_stmt(
        r#"CREATE PIPELINE jtest AS LOAD DATA S3 's3://bucket/f.json' CONFIG '{"region":"us-west-2"}' CREDENTIALS '{"aws_access_key_id":"i","aws_secret_access_key":"s"}' INTO TABLE keypairs FORMAT JSON (`key` <- keypairs::`key`, `value` <- keypairs::`value`)"#,
    );
}

#[test]
fn parse_create_pipeline_fs_csv() {
    singlestore().verified_stmt(
        "CREATE PIPELINE order_load AS LOAD DATA FS '/pipeline_test_infile/' INTO TABLE orders FIELDS TERMINATED BY ',' (ID, @del_t1, @del_t2) SET del_t1 = IF(@del_t1 = 'NULL', NULL, @del_t1), del_t2 = IF(@del_t2 = 'NULL', NULL, @del_t2)",
    );
}

#[test]
fn parse_create_pipeline_modifiers_and_options() {
    let create = pipeline(
        "CREATE OR REPLACE AGGREGATOR PIPELINE p AS LOAD DATA S3 'b' CREDENTIALS '{}' BATCH_INTERVAL 500 MAX_PARTITIONS_PER_BATCH 4 MAX_RETRIES_PER_BATCH_PARTITION 2 MAX_OFFSETS_PER_BATCH_PARTITION 100 RESOURCE POOL rp DISABLE OUT_OF_ORDER OPTIMIZATION WITH TRANSFORM ('http://x/t.tar.gz', 'run.py', '') SKIP PARSER ERRORS STOP_ON_ERROR ON INTO TABLE t",
    );
    assert!(create.or_replace && create.aggregator);
    assert_eq!(
        create.load_data.pipeline_options,
        vec![
            PipelineOption::BatchInterval(500),
            PipelineOption::MaxPartitionsPerBatch(4),
            PipelineOption::MaxRetriesPerBatchPartition(2),
            PipelineOption::MaxOffsetsPerBatchPartition(100),
            PipelineOption::ResourcePool(Ident::new("rp")),
            PipelineOption::OutOfOrderOptimization(false),
            PipelineOption::WithTransform(vec![
                "http://x/t.tar.gz".into(),
                "run.py".into(),
                String::new()
            ]),
        ]
    );
    assert_eq!(
        create.load_data.error_mode,
        Some(LoadDataErrorMode::Skip(SkipErrorKind::Parser))
    );
    assert_eq!(create.load_data.stop_on_error, Some(true));
    let create = pipeline("CREATE PIPELINE IF NOT EXISTS p AS LOAD DATA KAFKA 't' ENABLE OUT_OF_ORDER OPTIMIZATION INTO TABLE t");
    assert!(create.if_not_exists);
    assert_eq!(
        create.load_data.pipeline_options,
        vec![PipelineOption::OutOfOrderOptimization(true)]
    );
}

#[test]
fn parse_create_pipeline_into_procedure_and_upsert() {
    let create =
        pipeline("CREATE PIPELINE p AS LOAD DATA KAFKA 't' INTO PROCEDURE sp FORMAT JSON (a <- b)");
    match create.load_data.target {
        LoadDataTarget::Procedure(name) => assert_eq!(name.to_string(), "sp"),
        other => panic!("expected procedure, got {other:?}"),
    }
    singlestore().verified_stmt(
        "CREATE PIPELINE p AS LOAD DATA KAFKA 't' INTO TABLE t FORMAT JSON (a <- a, b <- b) ON DUPLICATE KEY UPDATE b = VALUES(b)",
    );
    singlestore().verified_stmt(
        "CREATE PIPELINE p AS LOAD DATA KAFKA 't' INTO TABLE t FORMAT JSON (a <- a) SET c = pipeline_batch_id() ON DUPLICATE KEY DELETE WHEN a = 1 ELSE UPDATE c = 2",
    );
}

#[test]
fn create_pipeline_errors() {
    for sql in [
        "CREATE PIPELINE AS LOAD DATA KAFKA 't' INTO TABLE t",
        "CREATE PIPELINE p LOAD DATA KAFKA 't' INTO TABLE t",
        "CREATE PIPELINE p AS KAFKA 't' INTO TABLE t",
        "CREATE PIPELINE p AS LOAD DATA INTO TABLE t",
        "CREATE PIPELINE p AS LOAD DATA KAFKA 't'",
        "CREATE PIPELINE p AS LOAD DATA KAFKA 't' INTO TABLE",
        "CREATE OR REPLACE PIPELINE IF NOT EXISTS p AS LOAD DATA KAFKA 't' INTO TABLE t",
        "CREATE PIPELINE p AS LOAD DATA KAFKA 't' BATCH_INTERVAL INTO TABLE t",
        "CREATE PIPELINE p AS LOAD DATA KAFKA 't' BATCH_INTERVAL abc INTO TABLE t",
        "CREATE PIPELINE p AS LOAD DATA KAFKA 't' RESOURCE INTO TABLE t",
        "CREATE PIPELINE p AS LOAD DATA KAFKA 't' WITH TRANSFORM INTO TABLE t",
        "CREATE PIPELINE p AS LOAD DATA KAFKA 't' STOP_ON_ERROR MAYBE INTO TABLE t",
        "CREATE PIPELINE p AS LOAD DATA KAFKA 't' INTO TABLE t ON DUPLICATE KEY",
        "CREATE AGGREGATOR p AS LOAD DATA KAFKA 't' INTO TABLE t",
    ] {
        assert!(
            singlestore().parse_sql_statements(sql).is_err(),
            "should fail: {sql}"
        );
    }
    Parser::parse_sql(
        &MySqlDialect {},
        "CREATE PIPELINE p AS LOAD DATA KAFKA 't' INTO TABLE t",
    )
    .unwrap_err();
}

#[test]
fn parse_start_stop_pipeline() {
    assert_eq!(
        pipeline_statement("START PIPELINE p"),
        PipelineStatement::Start {
            target: PipelineTarget::Named(Ident::new("p").into()),
            if_not_running: false,
            foreground: false,
            limit_batches: None
        }
    );
    assert_eq!(
        pipeline_statement("START PIPELINE IF NOT RUNNING db.p FOREGROUND LIMIT 5 BATCHES"),
        PipelineStatement::Start {
            target: PipelineTarget::Named(vec![Ident::new("db"), Ident::new("p")].into()),
            if_not_running: true,
            foreground: true,
            limit_batches: Some(5)
        }
    );
    assert!(matches!(
        pipeline_statement("START ALL PIPELINES"),
        PipelineStatement::Start {
            target: PipelineTarget::All,
            ..
        }
    ));
    assert!(matches!(
        pipeline_statement("START FAILED PIPELINES"),
        PipelineStatement::Start {
            target: PipelineTarget::Failed,
            ..
        }
    ));
    assert_eq!(
        pipeline_statement("STOP PIPELINE IF RUNNING p DETACH"),
        PipelineStatement::Stop {
            target: PipelineTarget::Named(Ident::new("p").into()),
            if_running: true,
            detach: true
        }
    );
    singlestore().verified_stmt("STOP PIPELINE p");
    singlestore().verified_stmt("STOP ALL PIPELINES");
    // START TRANSACTION still reaches the regular parser
    singlestore().verified_stmt("START TRANSACTION");
}

#[test]
fn parse_drop_and_test_pipeline() {
    assert_eq!(
        pipeline_statement("DROP PIPELINE IF EXISTS p"),
        PipelineStatement::Drop {
            name: Ident::new("p").into(),
            if_exists: true
        }
    );
    singlestore().verified_stmt("DROP PIPELINE p");
    assert_eq!(
        pipeline_statement("TEST PIPELINE p LIMIT 10"),
        PipelineStatement::Test {
            name: Ident::new("p").into(),
            limit: Some(10)
        }
    );
    singlestore().verified_stmt("TEST PIPELINE p");
    // regular DROP is untouched
    singlestore().verified_stmt("DROP TABLE t");
}

#[test]
fn parse_alter_pipeline() {
    for (sql, op) in [
        (
            "ALTER PIPELINE p SET BATCH_INTERVAL 0",
            AlterPipelineOperation::Set(PipelineSetting::Option(PipelineOption::BatchInterval(0))),
        ),
        (
            "ALTER PIPELINE p SET OFFSETS EARLIEST",
            AlterPipelineOperation::Set(PipelineSetting::OffsetsEarliest),
        ),
        (
            "ALTER PIPELINE p SET OFFSETS LATEST",
            AlterPipelineOperation::Set(PipelineSetting::OffsetsLatest),
        ),
        (
            "ALTER PIPELINE p SET OFFSETS '{\"0\":5}'",
            AlterPipelineOperation::Set(PipelineSetting::Offsets("{\"0\":5}".into())),
        ),
        (
            "ALTER PIPELINE p SET CONFIG '{}'",
            AlterPipelineOperation::Set(PipelineSetting::Config("{}".into())),
        ),
        (
            "ALTER PIPELINE p SET CREDENTIALS '{}'",
            AlterPipelineOperation::Set(PipelineSetting::Credentials("{}".into())),
        ),
        (
            "ALTER PIPELINE p SET RESOURCE POOL rp",
            AlterPipelineOperation::Set(PipelineSetting::Option(PipelineOption::ResourcePool(
                Ident::new("rp"),
            ))),
        ),
        (
            "ALTER PIPELINE p DROP FILE 'my_file'",
            AlterPipelineOperation::DropFile("my_file".into()),
        ),
        (
            "ALTER PIPELINE p DROP PARTITION '3'",
            AlterPipelineOperation::DropPartition("3".into()),
        ),
        (
            "ALTER PIPELINE p DROP ORPHAN FILES",
            AlterPipelineOperation::DropOrphanFiles,
        ),
        (
            "ALTER PIPELINE p DROP ORPHAN PARTITIONS",
            AlterPipelineOperation::DropOrphanPartitions,
        ),
        (
            "ALTER PIPELINE p DISABLE OUT_OF_ORDER OPTIMIZATION",
            AlterPipelineOperation::OutOfOrderOptimization(false),
        ),
        (
            "ALTER PIPELINE p ENABLE OUT_OF_ORDER OPTIMIZATION",
            AlterPipelineOperation::OutOfOrderOptimization(true),
        ),
    ] {
        match pipeline_statement(sql) {
            PipelineStatement::Alter { name, operations } => {
                assert_eq!(name.to_string(), "p");
                assert_eq!(operations, vec![op], "{sql}");
            }
            other => panic!("expected ALTER PIPELINE, got {other:?}"),
        }
    }
}

#[test]
fn load_data_arrows_and_string_escapes() {
    singlestore().one_statement_parses_to(
        "LOAD DATA INFILE '/x.json' INTO TABLE t (a<-a, b<-b::c) FORMAT JSON",
        "LOAD DATA INFILE '/x.json' INTO TABLE t (a <- a, b <- b::c) FORMAT JSON",
    );
    singlestore().one_statement_parses_to(
        r#"LOAD DATA INFILE '/x.csv' INTO TABLE t FIELDS TERMINATED BY "," ENCLOSED BY "'" LINES TERMINATED BY "\n""#,
        r#"LOAD DATA INFILE '/x.csv' INTO TABLE t FIELDS TERMINATED BY ',' ENCLOSED BY '''' LINES TERMINATED BY '\n'"#,
    );
    singlestore().one_statement_parses_to(
        r#"LOAD DATA INFILE '/x.csv' REPLACE INTO TABLE t FIELDS TERMINATED BY '\t' OPTIONALLY ENCLOSED BY '"' ESCAPED BY '\\' LINES TERMINATED BY '\r\n' STARTING BY '>' IGNORE 1 LINES"#,
        r#"LOAD DATA INFILE '/x.csv' REPLACE INTO TABLE t FIELDS TERMINATED BY '\t' OPTIONALLY ENCLOSED BY '"' ESCAPED BY '\\' LINES STARTING BY '>' TERMINATED BY '\r\n' IGNORE 1 LINES"#,
    );
    singlestore().verified_stmt(
        "LOAD DATA INFILE '/it''s.csv' INTO TABLE t FIELDS TERMINATED BY ',' ENCLOSED BY '''' ESCAPED BY ''",
    );
}

#[test]
fn load_data_hex_terminators() {
    singlestore().one_statement_parses_to(
        "LOAD DATA INFILE '/x.csv' INTO TABLE t FIELDS TERMINATED BY 0x09 ENCLOSED BY 0x22 ESCAPED BY 0x5c LINES TERMINATED BY 0x0a STARTING BY 0x3e",
        r#"LOAD DATA INFILE '/x.csv' INTO TABLE t FIELDS TERMINATED BY '\t' ENCLOSED BY '"' ESCAPED BY '\\' LINES STARTING BY '>' TERMINATED BY '\n'"#,
    );
    singlestore().one_statement_parses_to(
        "LOAD DATA INFILE '/x.csv' INTO TABLE t NULL DEFINED BY 0x00",
        r#"LOAD DATA INFILE '/x.csv' INTO TABLE t NULL DEFINED BY '\0'"#,
    );
    singlestore()
        .parse_sql_statements("LOAD DATA INFILE '/x.csv' INTO TABLE t FIELDS TERMINATED BY 0xff")
        .unwrap_err();
}

#[test]
fn load_data_format_csv() {
    for sql in [
        "LOAD DATA INFILE '/x' INTO TABLE t FORMAT CSV",
        "LOAD DATA INFILE '/x' INTO TABLE t FORMAT CSV FIELDS TERMINATED BY ','",
        "LOAD DATA INFILE '/x' INTO TABLE t FORMAT CSV (a, b)",
        "LOAD DATA INFILE '/x' INTO TABLE t (a, b) FORMAT CSV FIELDS TERMINATED BY ','",
        "CREATE PIPELINE p AS LOAD DATA FS '/x' INTO TABLE t FORMAT CSV FIELDS TERMINATED BY ','",
    ] {
        match singlestore().verified_stmt(sql) {
            Statement::SingleStoreLoadData(SingleStoreLoadData {
                format: LoadDataFormat::Csv(options),
                ..
            })
            | Statement::CreatePipeline(CreatePipeline {
                load_data:
                    SingleStoreLoadData {
                        format: LoadDataFormat::Csv(options),
                        ..
                    },
                ..
            }) => assert!(options.format_keyword, "{sql}"),
            other => panic!("expected CSV LOAD DATA, got {other:?}"),
        }
    }
}

#[test]
fn alter_pipeline_with_several_clauses() {
    match pipeline_statement("ALTER PIPELINE p SET OFFSETS LATEST DROP ORPHAN FILES") {
        PipelineStatement::Alter { operations, .. } => assert_eq!(
            operations,
            vec![
                AlterPipelineOperation::Set(PipelineSetting::OffsetsLatest),
                AlterPipelineOperation::DropOrphanFiles,
            ]
        ),
        other => panic!("expected ALTER PIPELINE, got {other:?}"),
    }
    for sql in [
        "ALTER PIPELINE p FIELDS TERMINATED BY ';'",
        "ALTER PIPELINE p LINES TERMINATED BY '\\n'",
        r#"ALTER PIPELINE p FIELDS TERMINATED BY ',' ENCLOSED BY '"' LINES TERMINATED BY '\n'"#,
        "ALTER PIPELINE p SET BATCH_INTERVAL 5 FIELDS TERMINATED BY ','",
    ] {
        singlestore().verified_stmt(sql);
    }
    singlestore()
        .parse_sql_statements("ALTER PIPELINE p SET MAX_PARTITIONS_PER_BATCH 4 BATCH_INTERVAL 5")
        .unwrap_err();
}

#[test]
fn detach_optimize_and_show_create_pipeline() {
    assert_eq!(
        pipeline_statement("DETACH PIPELINE IF EXISTS p"),
        PipelineStatement::Detach {
            name: sqlparser::ast::ObjectName::from(vec![Ident::new("p")]),
            if_exists: true,
        }
    );
    for sql in [
        "DETACH PIPELINE p",
        "OPTIMIZE PIPELINE p",
        "SHOW CREATE PIPELINE p",
        "SHOW CREATE PIPELINE db.p EXTENDED",
        // still the generic statements
        "SHOW CREATE TABLE t",
        "OPTIMIZE TABLE t",
    ] {
        singlestore().verified_stmt(sql);
    }
    singlestore()
        .parse_sql_statements("DETACH PIPELINE p FORCE")
        .unwrap_err();
}

#[test]
fn pipeline_statements_separated_by_semicolons() {
    let sql = "CREATE PIPELINE p AS LOAD DATA FS '/x' INTO TABLE t FIELDS TERMINATED BY ','; START PIPELINE p; STOP PIPELINE p";
    assert_eq!(singlestore().statements_parse_to(sql, sql).len(), 3);
}

#[test]
fn pipeline_words_as_names() {
    for sql in [
        "CREATE TABLE pipelines (start INT, stop INT, test INT)",
        "SELECT sparse, series, reference, rowstore FROM t AS pipeline JOIN t AS online ON pipeline.sparse = online.series",
        "CREATE PIPELINE pipeline AS LOAD DATA FS '/x' INTO TABLE t",
        "START PIPELINE `start`",
        "STOP PIPELINE stop",
    ] {
        singlestore().verified_stmt(sql);
    }
}

#[test]
fn pipeline_statement_errors() {
    for sql in [
        "START PIPELINE",
        "START PIPELINE p LIMIT 5 BATCHES",
        "START PIPELINE p FOREGROUND LIMIT BATCHES",
        "START PIPELINE p FOREGROUND LIMIT 5",
        "START ALL",
        "STOP FAILED PIPELINES",
        "STOP PIPELINE",
        "DROP PIPELINE",
        "DROP PIPELINE IF EXISTS",
        "TEST PIPELINE",
        "TEST PIPELINE p LIMIT",
        "ALTER PIPELINE p",
        "ALTER PIPELINE p SET",
        "ALTER PIPELINE p SET OFFSETS",
        "ALTER PIPELINE p SET BATCH_INTERVAL",
        "ALTER PIPELINE p DROP",
        "ALTER PIPELINE p DROP ORPHAN",
        "ALTER PIPELINE p DROP FILE",
        "ALTER PIPELINE p ENABLE",
        "ALTER PIPELINE p DISABLE OUT_OF_ORDER",
    ] {
        assert!(
            singlestore().parse_sql_statements(sql).is_err(),
            "should fail: {sql}"
        );
    }
    for sql in ["START PIPELINE p", "DROP PIPELINE p", "TEST PIPELINE p"] {
        Parser::parse_sql(&MySqlDialect {}, sql).unwrap_err();
    }
}

#[test]
fn truncated_singlestore_statements_never_panic() {
    let statements = [
        r#"LOAD DATA LOCAL INFILE 'f' REPLACE INTO TABLE t CHARACTER SET utf8 FIELDS TERMINATED BY ',' OPTIONALLY ENCLOSED BY '"' LINES TERMINATED BY '\n' IGNORE 1 LINES (@a, b) SET c = @a WHERE b > 1 MAX_ERRORS 5 ERRORS HANDLE 'h'"#,
        "LOAD DATA S3 'b' CONFIG '{}' CREDENTIALS '{}' INTO TABLE t (a <- %::x DEFAULT NULL) FORMAT PARQUET TIMEZONE 'UTC'",
        "CREATE OR REPLACE AGGREGATOR PIPELINE p AS LOAD DATA KAFKA 't' BATCH_INTERVAL 5 RESOURCE POOL r WITH TRANSFORM ('a', 'b', 'c') SKIP ALL ERRORS STOP_ON_ERROR OFF INTO TABLE t FORMAT JSON (a <- b::c) KAFKA KEY (k <- j) ON DUPLICATE KEY DELETE WHEN a = 1 ELSE UPDATE b = 2",
        "START PIPELINE IF NOT RUNNING p FOREGROUND LIMIT 3 BATCHES",
        "ALTER PIPELINE p SET OFFSETS '{}'",
        "CREATE ROWSTORE REFERENCE TABLE t (id INT, SHARD KEY USING HASH (id) METADATA_ONLY, SORT KEY (id DESC), COLUMN GROUP g (*), VECTOR INDEX i (v) INDEX_OPTIONS = '{}', MULTI VALUE INDEX (j), FULLTEXT USING VERSION 2 f (a)) AUTOSTATS_ENABLED = true",
        "ALTER ONLINE TABLE t ADD COLUMN c INT, DROP COLUMN GROUP g TIMEOUT 5",
        "OPTIMIZE TABLE t WARM BLOB CACHE FOR COLUMN a, b",
        "SELECT j::a::$b, v <*> w, x :> INT, y !:> DECIMAL(10, 2), MATCH (TABLE t) AGAINST ('q') FROM t",
        "INSERT INTO t (a) VALUES (1) ON DUPLICATE KEY DELETE WHEN a = 1 ELSE UPDATE a = 2",
    ];
    for statement in statements {
        let chars: Vec<char> = statement.chars().collect();
        for end in 0..=chars.len() {
            let prefix: String = chars[..end].iter().collect();
            let _ = Parser::parse_sql(&SingleStoreDialect {}, &prefix);
        }
        // dropping any single token-ish character must not panic either
        for skip in 0..chars.len() {
            let mut shorter = chars.clone();
            shorter.remove(skip);
            let shorter: String = shorter.into_iter().collect();
            let _ = Parser::parse_sql(&SingleStoreDialect {}, &shorter);
        }
    }
}

#[test]
fn persisted_computed_columns() {
    let table =
        create_table("CREATE TABLE t (a INT, b AS a + 1 PERSISTED INT NOT NULL COMMENT 'c')");
    assert_eq!(table.columns[1].data_type, DataType::Unspecified);
    match &table.columns[1].options[0].option {
        ColumnOption::Persisted { expr, data_type } => {
            assert_eq!(expr.to_string(), "a + 1");
            assert_eq!(*data_type, Some(DataType::Int(None)));
        }
        other => panic!("expected a computed column, got {other:?}"),
    }
    assert_eq!(table.columns[1].options.len(), 3);

    let table = create_table("CREATE TABLE t (a INT, b AS a * 2 PERSISTED AUTO NOT NULL, KEY (b))");
    assert!(matches!(
        table.columns[1].options[0].option,
        ColumnOption::Persisted {
            data_type: None,
            ..
        }
    ));
    assert_eq!(table.constraints.len(), 1);

    for sql in [
        "CREATE TABLE t (a JSON, b AS a::$name PERSISTED TEXT, c AS (a::%n) PERSISTED DOUBLE)",
        "CREATE TABLE t (a JSON NOT NULL, b AS JSON_EXTRACT_STRING(a, 'x') PERSISTED TEXT, KEY (b))",
        "CREATE TABLE t (a INT, b AS a > 1 AND a < 5 PERSISTED TINYINT, c AS IF(a > 1, 'x', 'y') PERSISTED VARCHAR(10) CHARACTER SET utf8mb4 COLLATE utf8mb4_bin)",
        "CREATE TABLE t (a INT AUTO_INCREMENT PRIMARY KEY, b AS a + 1 PERSISTED INT)",
        "ALTER TABLE s ADD COLUMN z AS a + 1 PERSISTED INT",
    ] {
        singlestore().verified_stmt(sql);
    }
    for sql in [
        "CREATE TABLE t (a INT, b AS a + 1)",
        "CREATE TABLE t (a INT, b AS (a + 1) PERSISTED)",
        "CREATE TABLE t (a INT, b AS a + 1 STORED INT)",
    ] {
        singlestore().parse_sql_statements(sql).unwrap_err();
    }
    TestedDialects::new(vec![Box::new(MySqlDialect {})])
        .parse_sql_statements("CREATE TABLE t (a INT, b AS a + 1 PERSISTED INT)")
        .unwrap_err();
    // MySQL's own generated columns keep their shape.
    singlestore().verified_stmt("CREATE TABLE t (a INT, b INT AS (a + 1) STORED)");
}

#[test]
fn show_create_table_output() {
    for sql in [
        r#"CREATE TABLE `e1` (
  `id` bigint(20) NOT NULL AUTO_INCREMENT AS SEQUENCE,
  `doc` JSON COLLATE utf8mb4_bin NOT NULL,
  `name` as doc::$name PERSISTED text CHARACTER SET utf8mb4 COLLATE utf8mb4_bin,
  `score` as (doc::%score) PERSISTED double,
  `ts` datetime(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6) SERIES TIMESTAMP,
  PRIMARY KEY (`id`),
  SORT KEY `ts` (`ts` DESC),
  KEY `name` (`name`) USING HASH,
  SHARD KEY `__SHARDKEY` (`id`)
) AUTOSTATS_CARDINALITY_MODE=INCREMENTAL AUTOSTATS_HISTOGRAM_MODE=CREATE AUTOSTATS_SAMPLING=ON SQL_MODE='STRICT_ALL_TABLES,NO_AUTO_CREATE_USER' CHARACTER SET=`utf8mb4` COLLATE=`utf8mb4_bin`"#,
        r#"CREATE TABLE `e2` (
  `id` int(11) DEFAULT NULL,
  `v` vector(3, F32) NOT NULL,
  `body` text CHARACTER SET utf8mb4 COLLATE utf8mb4_bin,
  `tags` JSON COLLATE utf8mb4_bin,
  SHARD KEY `__SHARDKEY` (`id`),
  VECTOR KEY `ivf` (`v`) INDEX_OPTIONS="{\"index_type\":\"IVF_FLAT\",\"nlist\":16}",
  FULLTEXT USING VERSION 2 KEY `ft` (`body`),
  MULTI VALUE KEY `mv` (`tags`) INDEX_OPTIONS="{\"TOKENIZER\":\"MATCH ANY\",\"PATH\":[\"a\"]}",
  SORT KEY `__UNORDERED` ()
) AUTOSTATS_CARDINALITY_MODE=INCREMENTAL AUTOSTATS_HISTOGRAM_MODE=CREATE AUTOSTATS_SAMPLING=ON SQL_MODE='STRICT_ALL_TABLES,NO_AUTO_CREATE_USER' CHARACTER SET=`utf8mb4` COLLATE=`utf8mb4_bin`"#,
        r#"CREATE ROWSTORE TABLE `e3` (
  `id` int(11) NOT NULL,
  `a` int(11) DEFAULT NULL SPARSE,
  `b` varchar(20) CHARACTER SET utf8mb4 COLLATE utf8mb4_bin DEFAULT 'x\'y',
  `g` geographypoint DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `uk` (`id`,`b`) USING HASH,
  KEY `g` (`g`),
  SHARD KEY `id` (`id`) METADATA_ONLY
) AUTOSTATS_CARDINALITY_MODE=OFF AUTOSTATS_HISTOGRAM_MODE=OFF SQL_MODE='STRICT_ALL_TABLES,NO_AUTO_CREATE_USER' CHARACTER SET=`utf8mb4` COLLATE=`utf8mb4_bin`"#,
        r#"CREATE ROWSTORE REFERENCE TABLE `e4` (
  `id` int(11) NOT NULL,
  `e` enum('a','b') CHARACTER SET utf8mb4 COLLATE utf8mb4_bin NOT NULL DEFAULT 'a',
  `d` decimal(18,4) DEFAULT NULL,
  `u` bigint(20) unsigned DEFAULT NULL,
  `t` timestamp NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
  PRIMARY KEY (`id`)
) COMMENT 'ref' AUTOSTATS_CARDINALITY_MODE=PERIODIC AUTOSTATS_HISTOGRAM_MODE=CREATE SQL_MODE='STRICT_ALL_TABLES,NO_AUTO_CREATE_USER' CHARACTER SET=`utf8mb4` COLLATE=`utf8mb4_bin`"#,
        r#"CREATE TABLE `e5` (
  `a` int(11) DEFAULT NULL,
  `b` int(11) DEFAULT NULL,
  SORT KEY `__UNORDERED` (),
  COLUMN GROUP `cg` (*)
  , SHARD KEY () 
) AUTOSTATS_CARDINALITY_MODE=INCREMENTAL AUTOSTATS_HISTOGRAM_MODE=CREATE AUTOSTATS_SAMPLING=ON SQL_MODE='STRICT_ALL_TABLES,NO_AUTO_CREATE_USER' CHARACTER SET=`utf8mb4` COLLATE=`utf8mb4_bin`"#,
        r#"CREATE TABLE `e6` (
  `a` int(11) DEFAULT NULL,
  `b` int(11) DEFAULT NULL,
  UNIQUE KEY `a` (`a`) UNENFORCED RELY,
  SHARD KEY `sk` (`a`),
  SORT KEY `b` (`b`) WITH(COLUMNSTORE_SEGMENT_ROWS=100000)
) AUTOSTATS_CARDINALITY_MODE=PERIODIC AUTOSTATS_HISTOGRAM_MODE=CREATE AUTOSTATS_SAMPLING=ON SQL_MODE='STRICT_ALL_TABLES,NO_AUTO_CREATE_USER' CHARACTER SET=`utf8mb4` COLLATE=`utf8mb4_bin`"#,
        r#"CREATE ROWSTORE GLOBAL TEMPORARY TABLE `e7` (
  `a` int(11) DEFAULT NULL,
  `b` blob,
  `c` longtext CHARACTER SET utf8mb4 COLLATE utf8mb4_bin,
  KEY `a` (`a`)
  , SHARD KEY () 
) SQL_MODE='STRICT_ALL_TABLES,NO_AUTO_CREATE_USER' CHARACTER SET=`utf8mb4` COLLATE=`utf8mb4_bin`"#,
    ] {
        let statements = singlestore().parse_sql_statements(sql).expect(sql);
        assert_eq!(statements.len(), 1, "{sql}");
        let printed = statements[0].to_string();
        assert_eq!(
            singlestore()
                .parse_sql_statements(&printed)
                .expect(&printed),
            statements,
            "{printed}"
        );
    }
}

#[test]
fn procedure_and_function_statements() {
    for sql in [
        "CALL p1(1, 'a')",
        "CALL db.p1(1, 'a')",
        "CALL p2()",
        "DROP PROCEDURE IF EXISTS p1",
        "SHOW CREATE PROCEDURE p1",
        "SHOW PROCEDURES",
        "SELECT f1(2), f2(1, 'a') FROM s",
        "SELECT * FROM f3(1)",
        "DROP FUNCTION IF EXISTS f4",
        "SHOW FUNCTIONS",
        "SHOW FUNCTIONS LIKE 'f%'",
        "SHOW CREATE FUNCTION f1",
        "SHOW AGGREGATES",
    ] {
        singlestore().verified_stmt(sql);
    }
}

#[test]
fn procedural_sql_definitions() {
    for sql in [
        "CREATE PROCEDURE p1() AS BEGIN ECHO SELECT 1; END",
        "CREATE OR REPLACE PROCEDURE p1(a INT, b VARCHAR(10) NOT NULL DEFAULT 'x') AS BEGIN INSERT INTO s VALUES (a, 1); END",
        "CREATE OR REPLACE PROCEDURE p2() RETURNS INT AS BEGIN RETURN 1; END",
        "CREATE OR REPLACE PROCEDURE p3() AS DECLARE x INT = 1; y TEXT; BEGIN x = x + 1; x += 1; y = 'a'; END",
        "CREATE OR REPLACE PROCEDURE p4(x INT) AS BEGIN IF x > 1 THEN ECHO SELECT 'big'; ELSIF x = 1 THEN ECHO SELECT 'one'; ELSE ECHO SELECT 'small'; END IF; END",
        "CREATE OR REPLACE PROCEDURE p5() AS DECLARE x INT = 0; BEGIN WHILE x < 10 LOOP x += 1; END LOOP; FOR i IN 1 .. 10 LOOP x += i; END LOOP; LOOP EXIT WHEN x > 100; x += 1; CONTINUE; END LOOP; END",
        "CREATE OR REPLACE PROCEDURE p7() AS BEGIN START TRANSACTION; INSERT INTO s VALUES (1, 1); COMMIT; EXCEPTION WHEN ER_DUP_ENTRY THEN ROLLBACK; WHEN OTHERS THEN ROLLBACK; RAISE; END",
        "CREATE OR REPLACE PROCEDURE p8(t TEXT) AS BEGIN EXECUTE IMMEDIATE CONCAT('TRUNCATE TABLE ', t); RAISE user_exception('boom'); END",
        "CREATE OR REPLACE PROCEDURE p9() AS DECLARE arr ARRAY(INT) = CREATE_ARRAY(3); rec RECORD(a INT, b TEXT) = ROW(1, 'x'); BEGIN arr[0] = rec.a; ECHO SELECT arr[0] AS v, LENGTH(arr) AS n; END",
        "CREATE OR REPLACE PROCEDURE p10() AUTHORIZE AS CURRENT_USER AS BEGIN CALL p1(1, 'a'); END",
        "CREATE OR REPLACE TEMPORARY PROCEDURE p12() AS BEGIN ECHO SELECT 1; END",
        "CREATE OR REPLACE PROCEDURE p13(x INT) RETURNS QUERY(a INT) AS DECLARE q QUERY(a INT) = SELECT a FROM s WHERE a > x; BEGIN RETURN q; END",
        "CREATE OR REPLACE PROCEDURE p14() AS DECLARE x INT = 1; BEGIN DECLARE y INT = 2; BEGIN x = y; END; END",
        "CREATE OR REPLACE PROCEDURE p15() AS BEGIN RETURN; END",
        "ECHO p2()",
        "CREATE OR REPLACE FUNCTION f1(a INT) RETURNS INT AS BEGIN RETURN a + 1; END",
        "CREATE OR REPLACE FUNCTION f2(a INT NOT NULL, b TEXT) RETURNS TEXT NOT NULL AS DECLARE r TEXT = b; BEGIN IF a > 1 THEN r = CONCAT(r, 'x'); END IF; RETURN r; END",
        "CREATE OR REPLACE FUNCTION f3(x INT) RETURNS TABLE AS RETURN SELECT a, b FROM s WHERE a = x",
        "CREATE OR REPLACE EXTERNAL FUNCTION ef1(a INT) RETURNS INT AS REMOTE SERVICE 'http://localhost:1/x' FORMAT JSON",
        "CREATE OR REPLACE AGGREGATE agg1(INT) RETURNS INT WITH STATE INT INITIALIZE WITH f4 ITERATE WITH f1 MERGE WITH f1 TERMINATE WITH f1",
        "DROP AGGREGATE IF EXISTS agg1",
        "DO DECLARE x INT = 1; BEGIN ECHO SELECT x; END",
        "DO BEGIN ECHO SELECT 1; END",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE x INT = 5; BEGIN x -= 1; x *= 2; x /= 2; END",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE x INT = 5; BEGIN x := 1; END",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE x INT = 5; BEGIN x %= 2; END",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE x INT = 0; BEGIN LOOP x += 1; EXIT; END LOOP; END",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE x INT = 0; BEGIN WHILE x < 3 LOOP x += 1; CONTINUE WHEN x = 1; EXIT WHEN x = 2; END LOOP; END",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE x INT = 0; BEGIN <<outer>> LOOP EXIT outer; END LOOP; END",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE x INT = 0; BEGIN FOR i IN REVERSE 1 .. 10 LOOP x += i; END LOOP; END",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE x INT = 0; BEGIN FOR i IN 1 .. 10 BY 2 LOOP x += i; END LOOP; END",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE x INT = 0; a ARRAY(INT) = CREATE_ARRAY(2); BEGIN FOR e IN a LOOP x += e; END LOOP; END",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE x INT = 0; BEGIN FOR i IN x .. x + 3 LOOP x += 1; END LOOP; END",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE x INT = 0; BEGIN IF x = 0 THEN x = 1; ELSEIF x = 1 THEN x = 2; END IF; END",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE x INT = 0; BEGIN IF x = 0 THEN x = 1; ELSE IF x = 1 THEN x = 2; END IF; END IF; END",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE x INT = 0; BEGIN CASE x WHEN 0 THEN x = 1; ELSE x = 2; END CASE; END",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE x INT DEFAULT 1; y INT NOT NULL = 2; z TEXT NULL; BEGIN x = y; END",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE x INT := 1; BEGIN x = 2; END",
        "CREATE OR REPLACE PROCEDURE pp() AS BEGIN INSERT INTO s VALUES (1, 1); EXCEPTION WHEN ER_DUP_ENTRY OR ER_BAD_NULL_ERROR THEN ROLLBACK; WHEN OTHERS THEN RAISE; END",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE x INT; BEGIN SELECT a INTO x FROM s LIMIT 1; END",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE x INT; y INT; BEGIN SELECT a, b INTO x, y FROM s LIMIT 1; END",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE q QUERY(a INT) = SELECT a FROM s; x INT; BEGIN x = SCALAR(q); END",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE x INT; BEGIN EXECUTE IMMEDIATE 'SELECT 1' INTO x; END",
        "CREATE OR REPLACE PROCEDURE pp() AS BEGIN ECHO p2(); END",
        "CREATE OR REPLACE PROCEDURE pp() AS BEGIN END",
        "CREATE OR REPLACE PROCEDURE pp() AS BEGIN BEGIN END; END",
        "CREATE OR REPLACE PROCEDURE pp() AS BEGIN DECLARE x INT; BEGIN x = 1; EXCEPTION WHEN OTHERS THEN x = 2; END; END",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE r RECORD(a INT, b TEXT) = ROW(1, 'x'); m ARRAY(ARRAY(INT)) = CREATE_ARRAY(2); BEGIN r.a = 2; m[0] = CREATE_ARRAY(1); m[0][0] = r.a; END",
        "CREATE OR REPLACE PROCEDURE pp() AS BEGIN COMMIT; ROLLBACK; START TRANSACTION; SET @v = 1; TRUNCATE TABLE s; CREATE TABLE IF NOT EXISTS zz (a INT); DROP TABLE IF EXISTS zz; END",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE x INT = 1; BEGIN UPDATE s SET b = x WHERE a = x; DELETE FROM s WHERE a = x; INSERT INTO s SELECT a, b FROM s WHERE a = x; END",
        "CREATE OR REPLACE PROCEDURE pp(a INT DEFAULT 1, b TEXT NOT NULL, c ARRAY(INT), d QUERY(x INT), e RECORD(x INT) NULL) AS BEGIN END",
        "CREATE OR REPLACE PROCEDURE pp() RETURNS INT NOT NULL AS BEGIN RETURN 1; END",
        "CREATE OR REPLACE PROCEDURE pp() RETURNS ARRAY(INT) AS BEGIN RETURN CREATE_ARRAY(1); END",
        "CREATE OR REPLACE PROCEDURE pp() RETURNS INT AUTHORIZE AS CURRENT_USER AS BEGIN RETURN 1; END",
        "CREATE OR REPLACE PROCEDURE pp() DEFINER = CURRENT_USER AS BEGIN END",
        "CREATE OR REPLACE PROCEDURE sqlparser_probe.pp() AS BEGIN END",
        "CREATE OR REPLACE FUNCTION ff(a INT DEFAULT 1) RETURNS INT DEFINER = CURRENT_USER AS BEGIN RETURN a; END",
        "CREATE OR REPLACE FUNCTION ff(a INT) RETURNS TABLE AS RETURN SELECT a AS x",
        "CREATE OR REPLACE TEMPORARY FUNCTION ff(a INT) RETURNS INT AS BEGIN RETURN a; END",
        "CREATE OR REPLACE EXTERNAL FUNCTION ef2(a INT, b TEXT) RETURNS TEXT AS REMOTE SERVICE 'http://localhost:1/x' FORMAT ROWDAT_1",
        "CREATE OR REPLACE EXTERNAL FUNCTION ef3(a INT) RETURNS TABLE(x INT) AS REMOTE SERVICE 'http://localhost:1/x' FORMAT JSON",
        "CREATE OR REPLACE AGGREGATE ag2(INT, TEXT) RETURNS INT WITH STATE RECORD(a INT) INITIALIZE WITH f1 ITERATE WITH f1 MERGE WITH f1 TERMINATE WITH f1 SERIALIZE WITH f1 DESERIALIZE WITH f1",
        "DO DECLARE x INT = 1; BEGIN x = 2; END",
        "ECHO p2",
        "ECHO sqlparser_probe.p2()",
        "ECHO SELECT 1",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE count INT = 0; status TEXT; value INT; key INT; end_date DATE; result INT; BEGIN count = count + 1; status = 'x'; value = 1; key = 2; result = count; END",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE loop_count INT = 0; exit_code INT; echo_on INT; state INT; record INT; BEGIN loop_count += 1; exit_code = 0; echo_on = 1; state = 1; record = 2; END",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE x INT = 0; BEGIN <<outer>> LOOP <<inner>> WHILE x < 5 LOOP x += 1; EXIT outer WHEN x > 3; CONTINUE inner WHEN x = 1; END LOOP; END LOOP; END",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE x INT = 0; BEGIN <<o>> LOOP EXIT o; END LOOP o; END",
        "CREATE OR REPLACE PROCEDURE pp() AS BEGIN <<blk>> BEGIN ECHO SELECT 1; END; END",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE q QUERY(a INT, b INT); BEGIN q = SELECT a, b FROM s; ECHO SELECT * FROM q; END",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE q QUERY(a INT) = SELECT a FROM s WHERE a > 1 ORDER BY a LIMIT 3; BEGIN ECHO SELECT COUNT(*) FROM q; END",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE a ARRAY(INT) = CREATE_ARRAY(4); m ARRAY(ARRAY(INT)) = CREATE_ARRAY(2); r RECORD(a INT, b TEXT) = ROW(1, 'x'); i INT = 0; BEGIN a[i + 1] = a[i]; r.b = CONCAT(r.b, 'x'); m[0] = a; m[0][i] += 1; END",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE x INT = 0; BEGIN IF x = 0 THEN x = 1; ELSEIF x = 1 THEN x = 2; ELSIF x = 2 THEN x = 3; ELSE IF x > 5 THEN x = 0; ELSE x = 9; END IF; END IF; END",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE x INT = 0; y INT; BEGIN CASE WHEN x = 1 THEN y = 2; WHEN x = 2 THEN y = 3; END CASE; CASE x WHEN 1 THEN y = 2; ELSE y = CASE x WHEN 2 THEN 3 ELSE 4 END; END CASE; END",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE a VARCHAR(10) CHARACTER SET utf8mb4 COLLATE utf8mb4_bin NOT NULL DEFAULT 'x'; b DECIMAL(10,2) = 1.5; c JSON = '{}'; d DATETIME(6) = NOW(6); e ARRAY(ARRAY(INT)); f RECORD(a INT, b ARRAY(TEXT)); g QUERY(a INT NOT NULL); BEGIN a = 'y'; END",
        "CREATE OR REPLACE PROCEDURE pp() AS BEGIN BEGIN INSERT INTO s VALUES (1, 1); EXCEPTION WHEN ER_DUP_ENTRY THEN BEGIN ROLLBACK; EXCEPTION WHEN OTHERS THEN RAISE; END; WHEN OTHERS THEN RAISE user_exception(CONCAT('x', 'y')); END; END",
        "CREATE OR REPLACE PROCEDURE pp() AS BEGIN ECHO WITH c AS (SELECT 1 AS a) SELECT * FROM c; ECHO (SELECT 1); END",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE x INT; BEGIN EXECUTE IMMEDIATE 'SELECT 1' INTO x; EXECUTE IMMEDIATE CONCAT('SELECT ', x); SELECT a INTO x FROM s LIMIT 1; INSERT INTO s SELECT a, b FROM s LIMIT 0; END",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE x INT = 1; BEGIN SET x = 2; END",
        "CREATE OR REPLACE PROCEDURE pp() AS BEGIN RETURN; END",
        "CREATE OR REPLACE FUNCTION ff2(a INT) RETURNS INT AS DECLARE x INT = a; BEGIN WHILE x > 10 LOOP x = x - 10; END LOOP; RETURN x; END",
        "CREATE OR REPLACE FUNCTION ff3(a ARRAY(INT) NOT NULL) RETURNS RECORD(n INT, s INT) NULL AS BEGIN RETURN ROW(LENGTH(a), 0); END",
        "CREATE OR REPLACE FUNCTION tv2(lo INT, hi INT DEFAULT 10) RETURNS TABLE AS RETURN SELECT a, b FROM s WHERE a BETWEEN lo AND hi ORDER BY a",
        "DO BEGIN INSERT INTO s VALUES (1, 1); EXCEPTION WHEN OTHERS THEN ROLLBACK; END",
        "ECHO SELECT 1 AS a",
        "CREATE OR REPLACE PROCEDURE pp() AS BEGIN <<blk>> DECLARE y INT = 1; BEGIN EXIT blk WHEN y = 1; y = 2; END blk; END",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE x INT = 0; BEGIN <<o>> WHILE x < 1 LOOP x += 1; END LOOP o; <<f>> FOR i IN 1 .. 2 LOOP CONTINUE f; END LOOP f; END",
    ] {
        singlestore().verified_stmt(sql);
    }
}

#[test]
fn procedural_sql_errors() {
    for sql in [
        "CREATE OR REPLACE PROCEDURE pp() AS BEGIN x = 1 END",
        "CREATE OR REPLACE PROCEDURE pp() AS BEGIN outer: LOOP EXIT; END LOOP; END",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE x INT = 1, y INT = 2; BEGIN x = y; END",
        "CREATE OR REPLACE PROCEDURE pp() AS BEGIN p2(); END",
        "CREATE OR REPLACE PROCEDURE pp() AS BEGIN <<a>> IF TRUE THEN ECHO SELECT 1; END IF; END",
        "CREATE OR REPLACE PROCEDURE pp() AS BEGIN <<o>> LOOP EXIT o; END LOOP wrong; END",
        "CREATE OR REPLACE PROCEDURE pp() AS BEGIN IF TRUE THEN ECHO SELECT 1; END; END",
        "CREATE OR REPLACE PROCEDURE pp() AS BEGIN LOOP EXIT; END; END",
        "CREATE OR REPLACE PROCEDURE pp() AS BEGIN CASE WHEN TRUE THEN ECHO SELECT 1; END; END",
        "CREATE OR REPLACE PROCEDURE pp() AS BEGIN FOR i IN 1 .. LOOP EXIT; END LOOP; END",
        "CREATE OR REPLACE PROCEDURE pp() AS BEGIN FOR i IN .. 2 LOOP EXIT; END LOOP; END",
        "CREATE OR REPLACE PROCEDURE pp() AS BEGIN FOR i IN 1 .. 2 EXIT; END LOOP; END",
        "CREATE OR REPLACE PROCEDURE pp() AS BEGIN ECHO SELECT 1; EXCEPTION END",
        "CREATE OR REPLACE PROCEDURE pp() AS BEGIN ECHO SELECT 1; EXCEPTION WHEN THEN ROLLBACK; END",
        "CREATE OR REPLACE PROCEDURE pp(a INT = 1) AS BEGIN END",
        "CREATE OR REPLACE PROCEDURE pp() AUTHORIZE AS CURRENT_USER RETURNS INT AS BEGIN RETURN 1; END",
        "CREATE PROCEDURE IF NOT EXISTS pp() AS BEGIN END",
        "CREATE OR REPLACE PROCEDURE pp() AS BEGIN END END",
        "CREATE OR REPLACE FUNCTION ff() RETURNS AS BEGIN RETURN 1; END",
        "DO ECHO SELECT 1",
        "ECHO",
    ] {
        singlestore().parse_sql_statements(sql).unwrap_err();
    }
}

fn create_routine(sql: &str) -> sqlparser::ast::CreateRoutine {
    match singlestore().verified_stmt(sql) {
        Statement::Routine(sqlparser::ast::RoutineStatement::Create(routine)) => routine,
        other => panic!("expected CREATE PROCEDURE or FUNCTION, got {other:?}"),
    }
}

fn routine_block(sql: &str) -> sqlparser::ast::ProceduralBlock {
    match create_routine(sql).body {
        sqlparser::ast::RoutineBody::Block(block) => block,
        other => panic!("expected a block, got {other:?}"),
    }
}

#[test]
fn create_procedure_header() {
    use sqlparser::ast::{ProceduralStatement, RoutineKind};
    let routine = create_routine(
        "CREATE OR REPLACE PROCEDURE db.p(a INT, b VARCHAR(10) NOT NULL DEFAULT 'x') RETURNS INT NOT NULL AUTHORIZE AS CURRENT_USER AS BEGIN RETURN 1; END",
    );
    assert!(routine.or_replace);
    assert!(!routine.temporary && !routine.external);
    assert_eq!(routine.kind, RoutineKind::Procedure);
    assert_eq!(routine.name.to_string(), "db.p");
    assert_eq!(routine.params.len(), 2);
    assert_eq!(routine.params[0].default, None);
    assert_eq!(
        routine.params[1].data_type.to_string(),
        "VARCHAR(10) NOT NULL"
    );
    assert_eq!(
        routine.params[1].default.as_ref().map(|d| d.to_string()),
        Some("'x'".to_string())
    );
    assert_eq!(
        routine.returns.map(|r| r.to_string()),
        Some("INT NOT NULL".to_string())
    );
    assert_eq!(routine.authorize_as, Some(Ident::new("CURRENT_USER")));
    assert_eq!(routine.definer, None);
    match routine.body {
        sqlparser::ast::RoutineBody::Block(block) => match &block.statements[..] {
            [ProceduralStatement::Sql(statement)] => {
                assert!(matches!(**statement, Statement::Return(_)))
            }
            other => panic!("expected RETURN, got {other:?}"),
        },
        other => panic!("expected a block, got {other:?}"),
    }
}

#[test]
fn procedural_assignments() {
    use sqlparser::ast::{
        ProceduralAssignmentOperator as Op, ProceduralStatement, ProceduralValue,
    };
    let block = routine_block(
        "CREATE OR REPLACE PROCEDURE p() AS DECLARE x INT = 0; a ARRAY(INT) = CREATE_ARRAY(3); r RECORD(b INT) = ROW(1); m ARRAY(ARRAY(INT)) = CREATE_ARRAY(1); q QUERY(a INT); BEGIN x += 1; x := 2; a[x + 1] = a[x]; r.b = 1; m[0][1] %= 2; q = SELECT a FROM s; END",
    );
    let expected = [
        ("x", Op::PlusEq),
        ("x", Op::ColonEq),
        ("a[x + 1]", Op::Eq),
        ("r.b", Op::Eq),
        ("m[0][1]", Op::ModEq),
        ("q", Op::Eq),
    ];
    assert_eq!(block.statements.len(), expected.len());
    for (statement, (target, operator)) in block.statements.iter().zip(expected) {
        match statement {
            ProceduralStatement::Assignment {
                target: actual,
                operator: actual_operator,
                ..
            } => {
                assert_eq!(actual.to_string(), target);
                assert_eq!(*actual_operator, operator);
            }
            other => panic!("expected an assignment, got {other:?}"),
        }
    }
    assert!(matches!(
        block.statements[5],
        ProceduralStatement::Assignment {
            value: ProceduralValue::Query(_),
            ..
        }
    ));
}

#[test]
fn variables_named_like_keywords_are_assigned_not_parsed_as_statements() {
    use sqlparser::ast::ProceduralStatement;
    let block = routine_block(
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE loop_count INT = 0; exit_code INT; echo_on INT; state INT; record INT; BEGIN loop_count += 1; exit_code = 0; echo_on = 1; state = 1; record = 2; END",
    );
    assert_eq!(block.declarations.len(), 5);
    assert!(block
        .statements
        .iter()
        .all(|statement| matches!(statement, ProceduralStatement::Assignment { .. })));
    let block = routine_block(
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE count INT = 0; status TEXT; value INT; key INT; end_date DATE; result INT; BEGIN count = count + 1; status = 'x'; value = 1; key = 2; result = count; END",
    );
    assert_eq!(block.statements.len(), 5);
}

#[test]
fn procedural_if_and_case() {
    use sqlparser::ast::{ProceduralStatement, ProceduralValue};
    let block = routine_block(
        "CREATE OR REPLACE PROCEDURE p(x INT) AS BEGIN IF x > 1 THEN ECHO SELECT 'big'; ELSIF x = 1 THEN ECHO SELECT 'one'; ELSEIF x = 0 THEN ECHO SELECT 'zero'; ELSE ECHO SELECT 'small'; END IF; END",
    );
    match &block.statements[..] {
        [ProceduralStatement::If {
            branches,
            else_statements,
        }] => {
            let keywords: Vec<bool> = branches.iter().map(|b| b.elseif_keyword).collect();
            assert_eq!(keywords, [false, false, true]);
            assert_eq!(else_statements.as_ref().map(Vec::len), Some(1));
        }
        other => panic!("expected IF, got {other:?}"),
    }

    // A CASE statement ends with END CASE; a CASE expression inside it ends with END.
    let block = routine_block(
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE x INT = 0; y INT; BEGIN CASE WHEN x = 1 THEN y = 2; WHEN x = 2 THEN y = 3; END CASE; CASE x WHEN 1 THEN y = 2; ELSE y = CASE x WHEN 2 THEN 3 ELSE 4 END; END CASE; END",
    );
    match &block.statements[..] {
        [ProceduralStatement::Case {
            operand: None,
            branches: searched,
            else_statements: None,
        }, ProceduralStatement::Case {
            operand: Some(_),
            branches: simple,
            else_statements: Some(else_statements),
        }] => {
            assert_eq!(searched.len(), 2);
            assert_eq!(simple.len(), 1);
            assert!(matches!(
                else_statements[0],
                ProceduralStatement::Assignment {
                    value: ProceduralValue::Expr(Expr::Case { .. }),
                    ..
                }
            ));
        }
        other => panic!("expected two CASE statements, got {other:?}"),
    }
}

#[test]
fn procedural_loops_and_labels() {
    use sqlparser::ast::{ProceduralLoopKind, ProceduralStatement};
    let block = routine_block(
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE x INT = 0; BEGIN <<outer>> LOOP <<inner>> WHILE x < 5 LOOP x += 1; EXIT outer WHEN x > 3; CONTINUE inner WHEN x = 1; END LOOP inner; END LOOP; END",
    );
    let ProceduralStatement::Loop(outer) = &block.statements[0] else {
        panic!("expected a loop, got {:?}", block.statements[0]);
    };
    assert_eq!(outer.label, Some(Ident::new("outer")));
    assert!(!outer.end_label);
    assert_eq!(outer.kind, ProceduralLoopKind::Unconditional);
    let ProceduralStatement::Loop(inner) = &outer.statements[0] else {
        panic!("expected a loop, got {:?}", outer.statements[0]);
    };
    assert!(inner.end_label);
    assert!(matches!(inner.kind, ProceduralLoopKind::While(_)));
    match &inner.statements[1..] {
        [ProceduralStatement::Exit {
            label: Some(exit_label),
            when: Some(_),
        }, ProceduralStatement::Continue {
            label: Some(continue_label),
            when: Some(_),
        }] => {
            assert_eq!(exit_label.value, "outer");
            assert_eq!(continue_label.value, "inner");
        }
        other => panic!("expected EXIT and CONTINUE, got {other:?}"),
    }
    singlestore().verified_stmt(
        "CREATE OR REPLACE PROCEDURE pp() AS BEGIN <<blk>> DECLARE y INT = 1; BEGIN EXIT blk WHEN y = 1; y = 2; END blk; END",
    );
}

#[test]
fn procedural_for_ranges() {
    use sqlparser::ast::{ProceduralLoopKind, ProceduralStatement};
    let sql = "CREATE OR REPLACE PROCEDURE pp() AS DECLARE n INT = 3; a ARRAY(INT) = CREATE_ARRAY(4); x INT = 0; BEGIN FOR i IN 1..n LOOP x += i; END LOOP; FOR i IN 0..n-1 LOOP x += i; END LOOP; FOR i IN a[0] .. LENGTH(a) - 1 LOOP x += 1; END LOOP; FOR i IN (1 + 2)..n LOOP x += 1; END LOOP; FOR i IN 0 .. LENGTH(a) - 1 BY 2 LOOP x += 1; END LOOP; FOR i IN REVERSE 10 .. 1 LOOP x += 1; END LOOP; FOR e IN a LOOP x += e; END LOOP; END";
    let canonical = "CREATE OR REPLACE PROCEDURE pp() AS DECLARE n INT = 3; a ARRAY(INT) = CREATE_ARRAY(4); x INT = 0; BEGIN FOR i IN 1 .. n LOOP x += i; END LOOP; FOR i IN 0 .. n - 1 LOOP x += i; END LOOP; FOR i IN a[0] .. LENGTH(a) - 1 LOOP x += 1; END LOOP; FOR i IN (1 + 2) .. n LOOP x += 1; END LOOP; FOR i IN 0 .. LENGTH(a) - 1 BY 2 LOOP x += 1; END LOOP; FOR i IN REVERSE 10 .. 1 LOOP x += 1; END LOOP; FOR e IN a LOOP x += e; END LOOP; END";
    let statement = singlestore().one_statement_parses_to(sql, canonical);
    let Statement::Routine(sqlparser::ast::RoutineStatement::Create(routine)) = statement else {
        panic!("expected a routine");
    };
    let sqlparser::ast::RoutineBody::Block(block) = routine.body else {
        panic!("expected a block");
    };
    let ranges: Vec<String> = block
        .statements
        .iter()
        .map(|statement| match statement {
            ProceduralStatement::Loop(l) => match &l.kind {
                ProceduralLoopKind::ForRange {
                    reverse,
                    from,
                    to,
                    by,
                    ..
                } => format!(
                    "{}{from}|{to}|{}",
                    if *reverse { "reverse " } else { "" },
                    by.as_ref().map(|by| by.to_string()).unwrap_or_default()
                ),
                ProceduralLoopKind::ForEach { source, .. } => format!("each {source}"),
                other => panic!("expected FOR, got {other:?}"),
            },
            other => panic!("expected a loop, got {other:?}"),
        })
        .collect();
    assert_eq!(
        ranges,
        [
            "1|n|",
            "0|n - 1|",
            "a[0]|LENGTH(a) - 1|",
            "(1 + 2)|n|",
            "0|LENGTH(a) - 1|2",
            "reverse 10|1|",
            "each a",
        ]
    );
}

#[test]
fn end_inside_strings_and_comments_does_not_close_a_block() {
    singlestore().one_statement_parses_to(
        r#"CREATE OR REPLACE PROCEDURE pp() AS DECLARE x INT; s TEXT = 'END; BEGIN'; BEGIN x = 1; -- comment; END
 /* END */ # END
 x = 2; END"#,
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE x INT; s TEXT = 'END; BEGIN'; BEGIN x = 1; x = 2; END",
    );
}

#[test]
fn nested_blocks_and_exception_handlers() {
    use sqlparser::ast::ProceduralStatement;
    let block = routine_block(
        "CREATE OR REPLACE PROCEDURE pp() AS BEGIN BEGIN INSERT INTO s VALUES (1, 1); EXCEPTION WHEN ER_DUP_ENTRY THEN BEGIN ROLLBACK; EXCEPTION WHEN OTHERS THEN RAISE; END; WHEN OTHERS THEN RAISE user_exception(CONCAT('x', 'y')); END; END",
    );
    let ProceduralStatement::Block(inner) = &block.statements[0] else {
        panic!("expected a block, got {:?}", block.statements[0]);
    };
    assert_eq!(inner.exception_handlers.len(), 2);
    assert_eq!(
        inner.exception_handlers[0].conditions,
        [Ident::new("ER_DUP_ENTRY")]
    );
    assert!(matches!(
        inner.exception_handlers[0].statements[0],
        ProceduralStatement::Block(_)
    ));
    let block = routine_block(
        "CREATE OR REPLACE PROCEDURE pp() AS BEGIN INSERT INTO s VALUES (1, 1); EXCEPTION WHEN ER_DUP_ENTRY OR ER_BAD_NULL_ERROR THEN ROLLBACK; WHEN OTHERS THEN RAISE; END",
    );
    assert_eq!(block.exception_handlers[0].conditions.len(), 2);
}

#[test]
fn routine_types() {
    use sqlparser::ast::RoutineTypeKind;
    let routine = create_routine(
        "CREATE OR REPLACE FUNCTION ff3(a ARRAY(INT) NOT NULL) RETURNS RECORD(n INT, s INT) NULL AS BEGIN RETURN ROW(LENGTH(a), 0); END",
    );
    assert!(matches!(
        routine.params[0].data_type.kind,
        RoutineTypeKind::Array(_)
    ));
    assert_eq!(routine.params[0].data_type.nullable, Some(false));
    let returns = routine.returns.expect("return type");
    assert!(matches!(&returns.kind, RoutineTypeKind::Record(fields) if fields.len() == 2));
    assert_eq!(returns.nullable, Some(true));
    let block = routine_block(
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE a VARCHAR(10) CHARACTER SET utf8mb4 COLLATE utf8mb4_bin NOT NULL DEFAULT 'x'; b DECIMAL(10,2) = 1.5; c JSON = '{}'; d DATETIME(6) = NOW(6); e ARRAY(ARRAY(INT)); f RECORD(a INT, b ARRAY(TEXT)); g QUERY(a INT NOT NULL); BEGIN a = 'y'; END",
    );
    let kinds: Vec<&str> = block
        .declarations
        .iter()
        .map(|declaration| match declaration.data_type.kind {
            RoutineTypeKind::Scalar(_) => "scalar",
            RoutineTypeKind::Array(_) => "array",
            RoutineTypeKind::Record(_) => "record",
            RoutineTypeKind::Query(_) => "query",
            RoutineTypeKind::Table(_) => "table",
        })
        .collect();
    assert_eq!(
        kinds,
        ["scalar", "scalar", "scalar", "scalar", "array", "record", "query"]
    );
}

#[test]
fn function_bodies() {
    use sqlparser::ast::{RoutineBody, RoutineKind, RoutineTypeKind};
    let routine = create_routine(
        "CREATE OR REPLACE FUNCTION tv2(lo INT, hi INT DEFAULT 10) RETURNS TABLE AS RETURN SELECT a, b FROM s WHERE a BETWEEN lo AND hi ORDER BY a",
    );
    assert_eq!(routine.kind, RoutineKind::Function);
    assert!(matches!(
        routine.returns.map(|r| r.kind),
        Some(RoutineTypeKind::Table(None))
    ));
    assert!(matches!(routine.body, RoutineBody::Return(_)));

    let routine = create_routine(
        "CREATE OR REPLACE EXTERNAL FUNCTION ef2(a INT, b TEXT) RETURNS TEXT AS REMOTE SERVICE 'http://localhost:1/x' FORMAT ROWDAT_1",
    );
    assert!(routine.external);
    match routine.body {
        RoutineBody::RemoteService { url, format } => {
            assert_eq!(url.to_string(), "'http://localhost:1/x'");
            assert_eq!(format, Ident::new("ROWDAT_1"));
        }
        other => panic!("expected a remote service, got {other:?}"),
    }
}

#[test]
fn aggregates_anonymous_blocks_and_echo() {
    use sqlparser::ast::{EchoStatement, RoutineStatement};
    let routine_statement = |sql: &str| match singlestore().verified_stmt(sql) {
        Statement::Routine(statement) => statement,
        other => panic!("expected procedural SQL, got {other:?}"),
    };
    match routine_statement(
        "CREATE OR REPLACE AGGREGATE ag2(INT, TEXT) RETURNS INT WITH STATE RECORD(a INT) INITIALIZE WITH f1 ITERATE WITH f1 MERGE WITH f1 TERMINATE WITH f1 SERIALIZE WITH f1 DESERIALIZE WITH f1",
    ) {
        RoutineStatement::CreateAggregate(aggregate) => {
            assert_eq!(aggregate.arg_types.len(), 2);
            assert!(aggregate.terminate.is_some());
            assert!(aggregate.serialization.is_some());
        }
        other => panic!("expected CREATE AGGREGATE, got {other:?}"),
    }
    routine_statement(
        "CREATE OR REPLACE AGGREGATE ag(INT) RETURNS INT WITH STATE INT INITIALIZE WITH f1 ITERATE WITH f1 MERGE WITH f1",
    );
    assert!(matches!(
        routine_statement("DROP AGGREGATE IF EXISTS agg1"),
        RoutineStatement::DropAggregate {
            if_exists: true,
            ..
        }
    ));
    assert!(matches!(
        routine_statement("DO DECLARE x INT = 1; BEGIN x = 2; END"),
        RoutineStatement::Do(_)
    ));
    assert!(matches!(
        routine_statement("ECHO SELECT 1 AS a"),
        RoutineStatement::Echo(EchoStatement::Query(_))
    ));
    assert!(matches!(
        routine_statement("ECHO p2"),
        RoutineStatement::Echo(EchoStatement::Procedure { args: None, .. })
    ));
    match routine_statement("ECHO db.p2(1, 'a')") {
        RoutineStatement::Echo(EchoStatement::Procedure { name, args }) => {
            assert_eq!(name.to_string(), "db.p2");
            assert_eq!(args.map(|args| args.len()), Some(2));
        }
        other => panic!("expected ECHO, got {other:?}"),
    }
}

#[test]
fn procedural_sql_next_to_other_statements() {
    let sql =
        "CREATE OR REPLACE PROCEDURE p() AS BEGIN ECHO SELECT 1; END; CALL p(); DROP PROCEDURE p";
    let statements = singlestore().statements_parse_to(sql, sql);
    assert_eq!(statements.len(), 3);
    assert!(matches!(statements[0], Statement::Routine(_)));
    assert!(matches!(statements[1], Statement::Call(_)));

    // Forms shared with other dialects keep the shared statement.
    assert!(matches!(
        singlestore()
            .verified_stmt("CREATE PROCEDURE p () LANGUAGE sql BEGIN ATOMIC SELECT 1; END"),
        Statement::CreateProcedure { .. }
    ));
    // The words procedural SQL needs stay usable as names.
    singlestore().verified_stmt(
        "SELECT REVERSE('abc'), state, record FROM (SELECT 1 AS state, 2 AS record) AS x",
    );
}

#[test]
fn procedural_sql_not_enabled_in_mysql() {
    for sql in [
        "CREATE OR REPLACE PROCEDURE p() AS BEGIN ECHO SELECT 1; END",
        "CREATE PROCEDURE p() AS DECLARE x INT = 1; BEGIN x += 1; END",
        "DO BEGIN ECHO SELECT 1; END",
        "ECHO SELECT 1",
        "DROP AGGREGATE agg1",
    ] {
        TestedDialects::new(vec![Box::new(MySqlDialect {})])
            .parse_sql_statements(sql)
            .unwrap_err();
    }
}

#[test]
fn truncated_procedures_never_panic() {
    let sql = "CREATE OR REPLACE PROCEDURE p(a INT, b ARRAY(RECORD(x INT)) NULL) RETURNS QUERY(a INT) AUTHORIZE AS CURRENT_USER AS DECLARE x INT = 0; m ARRAY(ARRAY(INT)) = CREATE_ARRAY(1); q QUERY(a INT) = SELECT a FROM s; BEGIN <<o>> FOR i IN 1..a LOOP IF x > 1 THEN x += i; ELSIF x = 1 THEN EXIT o WHEN TRUE; ELSE CASE x WHEN 0 THEN m[0][i] = 1; END CASE; END IF; END LOOP o; RETURN q; EXCEPTION WHEN ER_DUP_ENTRY OR OTHERS THEN RAISE; END";
    singlestore().verified_stmt(
        "CREATE OR REPLACE PROCEDURE p(a INT, b ARRAY(RECORD(x INT)) NULL) RETURNS QUERY(a INT) AUTHORIZE AS CURRENT_USER AS DECLARE x INT = 0; m ARRAY(ARRAY(INT)) = CREATE_ARRAY(1); q QUERY(a INT) = SELECT a FROM s; BEGIN <<o>> FOR i IN 1 .. a LOOP IF x > 1 THEN x += i; ELSIF x = 1 THEN EXIT o WHEN true; ELSE CASE x WHEN 0 THEN m[0][i] = 1; END CASE; END IF; END LOOP o; RETURN q; EXCEPTION WHEN ER_DUP_ENTRY OR OTHERS THEN RAISE; END",
    );
    let chars: Vec<char> = sql.chars().collect();
    for end in 0..=chars.len() {
        let prefix: String = chars[..end].iter().collect();
        let _ = Parser::parse_sql(&SingleStoreDialect {}, &prefix);
    }
    for skip in 0..chars.len() {
        let mut shorter = chars.clone();
        shorter.remove(skip);
        let shorter: String = shorter.into_iter().collect();
        let _ = Parser::parse_sql(&SingleStoreDialect {}, &shorter);
    }
}

#[test]
#[ignore = "syntax errors on SingleStore that the parser accepts"]
fn engine_syntax_errors_the_parser_accepts() {
    for sql in [
        "SELECT v <*> w <*> w FROM j",
        "SELECT v <-> w <-> w FROM j",
        "SELECT v <*> w + v <*> w FROM j",
        "SELECT a::$b::c",
        "SELECT (a)::b FROM j",
        "SELECT '{\"a\":1}'::a",
        "SELECT a :> JSON::b",
        "SELECT x::INT",
        "SELECT -1 :> UNSIGNED",
        "SELECT a :> INT NOT IN (1), a :> INT NOT BETWEEN 1 AND 2, a :> TEXT NOT LIKE 'x' FROM s",
        "SELECT a NOT NULL FROM s",
        "CREATE TABLE t (shard INT)",
        "CREATE OR REPLACE ROWSTORE TABLE t (a INT)",
        "CREATE TABLE t (a INT) AUTOSTATS_ENABLED TRUE",
        "STOP PIPELINE IF RUNNING p DETACH",
        "CREATE PIPELINE p AS LOAD DATA FS '/x' INTO TABLE t MAX_ERRORS 5",
        "CALL p2",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE e EXCEPTION; BEGIN RAISE e; END",
        "SELECT CAST(a AS ARRAY(TEXT)) FROM s",
    ] {
        singlestore().parse_sql_statements(sql).unwrap_err();
    }
}

fn hint(key: &str, value: Expr) -> Setting {
    Setting {
        key: Ident::new(key),
        value,
    }
}

#[test]
fn select_with_hints() {
    for sql in [
        "SELECT WITH (materialize = off) * FROM t",
        "SELECT WITH (MATERIALIZE = OFF) a, b FROM t",
        "SELECT WITH (materialize = 'off') * FROM t",
        r#"SELECT WITH (materialize = "off") * FROM t"#,
        "SELECT WITH (`materialize` = `off`) * FROM t",
        "SELECT WITH (a = 1, b = NULL, c = true, d = (x, y.z)) * FROM t",
        "SELECT WITH (materialize = off) DISTINCT STRAIGHT_JOIN a FROM t",
        "SELECT WITH (materialize = off) 1",
        "SELECT /*+ x */ WITH (materialize = off) a FROM t",
        "SELECT * FROM (SELECT WITH (materialize = off) a FROM t) AS s",
        "WITH c AS (SELECT WITH (materialize = off) a FROM t) SELECT * FROM c",
        "SELECT a FROM t UNION SELECT WITH (materialize = off) a FROM u",
        "INSERT INTO u SELECT WITH (materialize = off) * FROM t",
    ] {
        singlestore().verified_stmt(sql);
    }

    let select = singlestore().verified_only_select_with_canonical(
        "select with(materialize=off) a from t",
        "SELECT WITH (materialize = off) a FROM t",
    );
    assert_eq!(
        select.with_hints,
        vec![hint("materialize", Expr::Identifier(Ident::new("off")))]
    );
    assert_eq!(
        select.projection,
        vec![SelectItem::UnnamedExpr(Expr::Identifier(Ident::new("a")))]
    );

    let select = singlestore().verified_only_select("SELECT WITH (d = (x, y.z), e = 'v') * FROM t");
    assert_eq!(
        select.with_hints,
        vec![
            hint(
                "d",
                Expr::Tuple(vec![
                    Expr::Identifier(Ident::new("x")),
                    Expr::CompoundIdentifier(vec![Ident::new("y"), Ident::new("z")]),
                ])
            ),
            hint(
                "e",
                Expr::Value(Value::SingleQuotedString("v".to_string()).with_empty_span())
            ),
        ]
    );

    for sql in [
        "SELECT WITH (materialize off) * FROM t",
        "SELECT WITH () * FROM t",
        "SELECT WITH (materialize = off,) * FROM t",
        "SELECT WITH (materialize = 1 + 2) * FROM t",
        "SELECT WITH (materialize = -1) * FROM t",
        "SELECT WITH ('materialize' = off) * FROM t",
        "SELECT WITH (materialize = a.b) * FROM t",
        "SELECT WITH (materialize = off()) * FROM t",
        "SELECT WITH (materialize = x'01') * FROM t",
        "SELECT WITH (materialize = ('off')) * FROM t",
        "SELECT WITH (materialize = off) FROM t",
        "SELECT WITH (materialize = off) WITH (materialize = auto) a FROM t",
        "SELECT DISTINCT WITH (materialize = off) a FROM t",
        "SELECT STRAIGHT_JOIN WITH (materialize = off) a FROM t",
    ] {
        assert!(singlestore().parse_sql_statements(sql).is_err(), "{sql}");
    }

    let mysql = TestedDialects::new(vec![Box::new(MySqlDialect {})]);
    let select = mysql.verified_only_select("SELECT with(materialize = off) AS a FROM t");
    assert!(select.with_hints.is_empty());
}

#[test]
#[ignore = "syntax errors on SingleStore that the parser accepts"]
fn select_with_hint_errors_the_parser_accepts() {
    singlestore()
        .parse_sql_statements("SELECT WITH (materialize = on) * FROM t")
        .unwrap_err();
}

#[test]
fn truncated_select_with_hints_never_panic() {
    let sql = "SELECT WITH (materialize = off, d = (x, y.z)) * FROM t";
    let chars: Vec<char> = sql.chars().collect();
    for end in 0..=chars.len() {
        let prefix: String = chars[..end].iter().collect();
        let _ = Parser::parse_sql(&SingleStoreDialect {}, &prefix);
    }
    for skip in 0..chars.len() {
        let mut shorter = chars.clone();
        shorter.remove(skip);
        let shorter: String = shorter.into_iter().collect();
        let _ = Parser::parse_sql(&SingleStoreDialect {}, &shorter);
    }
}

#[test]
fn join_with_hints() {
    for sql in [
        "SELECT * FROM t AS a LEFT JOIN WITH (partition_left = (a.x, a.y), partition_right = (b.x, b.y)) u AS b ON a.x = b.x",
        "SELECT * FROM t AS a JOIN WITH (partition_left = (a.x), partition_right = (b.x)) u AS b ON a.x = b.x",
        "SELECT * FROM t AS a INNER JOIN WITH (partition_right = (b.x), partition_left = (a.x)) u AS b ON a.x = b.x",
        "SELECT * FROM t AS a LEFT OUTER JOIN WITH (partition_left = (a.x), partition_right = (b.x)) u AS b ON a.x = b.x",
        "SELECT * FROM t AS a RIGHT JOIN WITH (partition_left = (a.x), partition_right = (b.x)) u AS b ON a.x = b.x",
        "SELECT * FROM t AS a FULL JOIN WITH (partition_left = (a.x), partition_right = (b.x)) u AS b ON a.x = b.x",
        "SELECT * FROM t AS a STRAIGHT_JOIN WITH (partition_left = (a.x), partition_right = (b.x)) u AS b ON a.x = b.x",
        "SELECT * FROM t AS a CROSS JOIN WITH (partition_left = (a.x), partition_right = (b.x)) u AS b",
        "SELECT * FROM t AS a NATURAL JOIN WITH (partition_left = (a.x), partition_right = (b.x)) u AS b",
        "SELECT * FROM t AS a JOIN WITH (partition_left = (a.x), partition_right = (b.x)) u AS b USING(x)",
        "SELECT * FROM t AS a JOIN WITH (partition_left = (a.x), partition_right = (b.x)) (SELECT * FROM u) AS b ON a.x = b.x",
        "SELECT * FROM t AS a JOIN WITH (partition_left = (`a`.`x`), partition_right = (b.x)) d.u AS b ON a.x = b.x",
        "SELECT * FROM t AS a JOIN WITH (partition_left = (a.x), partition_right = (b.x)) u AS b ON a.x = b.x JOIN WITH (partition_left = (a.y), partition_right = (c.y)) t AS c ON a.y = c.y",
        "SELECT WITH (materialize = off) * FROM t AS a JOIN WITH (partition_left = (a.x), partition_right = (b.x)) u AS b ON a.x = b.x",
    ] {
        singlestore().verified_stmt(sql);
    }

    let select = singlestore().verified_only_select_with_canonical(
        "select * from t a left join with(partition_left=(a.x),partition_right=(b.x)) u b on a.x = b.x",
        "SELECT * FROM t a LEFT JOIN WITH (partition_left = (a.x), partition_right = (b.x)) u b ON a.x = b.x",
    );
    let join = &select.from[0].joins[0];
    let column = |t: &str| {
        Expr::Tuple(vec![Expr::CompoundIdentifier(vec![
            Ident::new(t),
            Ident::new("x"),
        ])])
    };
    assert_eq!(
        join.with_hints,
        vec![
            hint("partition_left", column("a")),
            hint("partition_right", column("b")),
        ]
    );
    match &join.relation {
        TableFactor::Table {
            name, alias, args, ..
        } => {
            assert_eq!(name.to_string(), "u");
            assert_eq!(alias.as_ref().unwrap().name.value, "b");
            assert!(args.is_none());
        }
        other => panic!("expected table u, got {other:?}"),
    }
    assert!(matches!(join.join_operator, JoinOperator::Left(_)));

    for sql in [
        "SELECT * FROM t AS a JOIN WITH () u AS b ON a.x = b.x",
        "SELECT * FROM t AS a JOIN WITH (partition_left = a.x, partition_right = b.x) u AS b ON a.x = b.x",
        "SELECT * FROM t AS a JOIN WITH (partition_left = (), partition_right = (b.x)) u AS b ON a.x = b.x",
        "SELECT * FROM t AS a JOIN WITH (partition_left = (a.x + 1), partition_right = (b.x)) u AS b ON a.x = b.x",
        "SELECT * FROM t AS a JOIN WITH (partition_left = ('x'), partition_right = (b.x)) u AS b ON a.x = b.x",
        "SELECT * FROM t AS a JOIN WITH (partition_left = (1), partition_right = (b.x)) u AS b ON a.x = b.x",
        "SELECT * FROM t AS a JOIN WITH (partition_left = (a.x), partition_right = (b.x),) u AS b ON a.x = b.x",
        "SELECT * FROM t AS a JOIN WITH (partition_left = (a.x)) WITH (partition_right = (b.x)) u AS b ON a.x = b.x",
        "SELECT * FROM t AS a JOIN u WITH (partition_left = (a.x), partition_right = (b.x)) b ON a.x = b.x",
        "SELECT * FROM t AS a, WITH (partition_left = (a.x), partition_right = (b.x)) u AS b",
        "SELECT * FROM WITH (partition_left = (a.x)) t AS a",
    ] {
        assert!(singlestore().parse_sql_statements(sql).is_err(), "{sql}");
    }

    let mysql = TestedDialects::new(vec![Box::new(MySqlDialect {})]);
    let select = mysql.verified_only_select("SELECT * FROM t JOIN with(a) AS b ON true");
    assert!(select.from[0].joins[0].with_hints.is_empty());
}

#[test]
#[ignore = "valid on SingleStore: join hints after the alias parse as table hints"]
fn join_hints_after_the_alias() {
    let sql = "SELECT * FROM t AS a JOIN u b WITH (partition_left = (a.x), partition_right = (b.x)) ON a.x = b.x";
    let Statement::Query(query) = singlestore().one_statement_parses_to(sql, "") else {
        panic!("expected a query");
    };
    let select = query.body.as_select().unwrap();
    assert_eq!(select.from[0].joins[0].with_hints.len(), 2);
}

#[test]
fn truncated_join_with_hints_never_panic() {
    let sql = "SELECT * FROM t a STRAIGHT_JOIN WITH (partition_left = (a.x, a.y), partition_right = (b.x, b.y)) u b ON a.x = b.x";
    let chars: Vec<char> = sql.chars().collect();
    for end in 0..=chars.len() {
        let prefix: String = chars[..end].iter().collect();
        let _ = Parser::parse_sql(&SingleStoreDialect {}, &prefix);
    }
    for skip in 0..chars.len() {
        let mut shorter = chars.clone();
        shorter.remove(skip);
        let shorter: String = shorter.into_iter().collect();
        let _ = Parser::parse_sql(&SingleStoreDialect {}, &shorter);
    }
}

#[test]
fn query_option_clause() {
    for sql in [
        r#"SELECT * FROM t OPTION (materialize_ctes = "OFF")"#,
        "SELECT * FROM t OPTION (materialize_ctes = 'OFF')",
        "SELECT * FROM t OPTION (materialize_ctes = off, interpreter_mode = compile)",
        r#"WITH c AS (SELECT a FROM t) SELECT * FROM c OPTION (materialize_ctes = "OFF")"#,
        r#"SELECT * FROM t WHERE a = 1 GROUP BY a ORDER BY a LIMIT 1 OPTION (materialize_ctes = "OFF")"#,
        r#"SELECT * FROM t FOR UPDATE OPTION (materialize_ctes = "OFF")"#,
        r#"SELECT a FROM t UNION SELECT a FROM u OPTION (materialize_ctes = "OFF")"#,
        r#"(SELECT a FROM t) OPTION (materialize_ctes = "OFF")"#,
        r#"INSERT INTO u SELECT * FROM t OPTION (materialize_ctes = "OFF")"#,
        r#"SELECT WITH (materialize = off) * FROM t OPTION (materialize_ctes = "OFF")"#,
    ] {
        singlestore().verified_stmt(sql);
    }

    let query =
        singlestore().verified_query(r#"SELECT * FROM final OPTION (materialize_ctes = "OFF")"#);
    assert_eq!(
        query.options,
        vec![hint(
            "materialize_ctes",
            Expr::Value(Value::DoubleQuotedString("OFF".to_string()).with_empty_span())
        )]
    );
    match *query.body {
        SetExpr::Select(select) => match &select.from[0].relation {
            TableFactor::Table { name, alias, .. } => {
                assert_eq!(name.to_string(), "final");
                assert!(alias.is_none());
            }
            other => panic!("expected table final, got {other:?}"),
        },
        other => panic!("expected select, got {other:?}"),
    }
    singlestore().one_statement_parses_to(
        r#"select * from t option(materialize_ctes="OFF")"#,
        r#"SELECT * FROM t OPTION (materialize_ctes = "OFF")"#,
    );

    for sql in [
        "SELECT * FROM t OPTION ()",
        r#"SELECT * FROM t OPTION materialize_ctes = "OFF""#,
        r#"SELECT * FROM t OPTION (materialize_ctes "OFF")"#,
        r#"SELECT * FROM t OPTION (materialize_ctes = "OFF",)"#,
        r#"SELECT * FROM t OPTION (materialize_ctes = "OFF") OPTION (interpreter_mode = compile)"#,
        r#"SELECT * FROM t OPTION (materialize_ctes = "OFF") ORDER BY a"#,
        r#"SELECT * FROM t OPTION (materialize_ctes = "OFF") LIMIT 1"#,
        r#"SELECT * FROM t OPTION (materialize_ctes = "OFF") FOR UPDATE"#,
        "SELECT * FROM t option",
        "SELECT 1 option",
    ] {
        assert!(singlestore().parse_sql_statements(sql).is_err(), "{sql}");
    }

    let mysql = TestedDialects::new(vec![Box::new(MySqlDialect {})]);
    mysql
        .parse_sql_statements(r#"SELECT * FROM t OPTION (materialize_ctes = "OFF")"#)
        .unwrap_err();
}

#[test]
#[ignore = "syntax errors on SingleStore that the parser accepts"]
fn query_option_errors_the_parser_accepts() {
    singlestore()
        .parse_sql_statements(
            r#"SELECT * FROM (SELECT a FROM t OPTION (materialize_ctes = "OFF")) AS s"#,
        )
        .unwrap_err();
}

#[test]
fn truncated_query_option_clause_never_panic() {
    let sql = r#"SELECT a FROM t ORDER BY a LIMIT 1 OPTION (materialize_ctes = "OFF", x = (a.b))"#;
    let chars: Vec<char> = sql.chars().collect();
    for end in 0..=chars.len() {
        let prefix: String = chars[..end].iter().collect();
        let _ = Parser::parse_sql(&SingleStoreDialect {}, &prefix);
    }
    for skip in 0..chars.len() {
        let mut shorter = chars.clone();
        shorter.remove(skip);
        let shorter: String = shorter.into_iter().collect();
        let _ = Parser::parse_sql(&SingleStoreDialect {}, &shorter);
    }
}

#[test]
fn cast_to_array() {
    for sql in [
        "SELECT (SPLIT(a, '-') :> Array(TEXT))[1] FROM t",
        "SELECT (SPLIT(a, '-') :> Array(VARCHAR(10)))[a + 0] FROM t",
        "SELECT (SPLIT(a, '-') :> ARRAY(TEXT NOT NULL))[0] FROM t",
        "SELECT LENGTH((SPLIT(a, '-') :> Array(Array(INT)))) FROM t",
        "SELECT CASE WHEN a LIKE '%x-%' THEN (SPLIT(a, '-') :> Array(TEXT))[1] END FROM t",
    ] {
        singlestore().verified_stmt(sql);
    }

    let select = singlestore().verified_only_select_with_canonical(
        "SELECT (split(a, '-') :> array(text))[1] FROM t",
        "SELECT (split(a, '-') :> Array(TEXT))[1] FROM t",
    );
    match &select.projection[0] {
        SelectItem::UnnamedExpr(Expr::CompoundFieldAccess { root, .. }) => match root.as_ref() {
            Expr::Nested(inner) => match inner.as_ref() {
                Expr::Cast {
                    kind: CastKind::ColonGt,
                    data_type,
                    ..
                } => assert_eq!(
                    *data_type,
                    DataType::Array(ArrayElemTypeDef::Parenthesis(Box::new(DataType::Text)))
                ),
                other => panic!("expected cast, got {other:?}"),
            },
            other => panic!("expected nested cast, got {other:?}"),
        },
        other => panic!("expected subscript, got {other:?}"),
    }

    for sql in [
        "SELECT (SPLIT(a, '-') :> ARRAY<TEXT>)[1] FROM t",
        "SELECT (SPLIT(a, '-') :> ARRAY)[1] FROM t",
        "SELECT (SPLIT(a, '-') :> TEXT[])[1] FROM t",
        "SELECT (SPLIT(a, '-') :> ARRAY())[1] FROM t",
    ] {
        assert!(singlestore().parse_sql_statements(sql).is_err(), "{sql}");
    }
}

#[test]
fn truncated_cast_to_array_never_panic() {
    let sql = "SELECT (SPLIT(a, '-') :> ARRAY(VARCHAR(10) NOT NULL))[1] FROM t";
    let chars: Vec<char> = sql.chars().collect();
    for end in 0..=chars.len() {
        let prefix: String = chars[..end].iter().collect();
        let _ = Parser::parse_sql(&SingleStoreDialect {}, &prefix);
    }
    for skip in 0..chars.len() {
        let mut shorter = chars.clone();
        shorter.remove(skip);
        let shorter: String = shorter.into_iter().collect();
        let _ = Parser::parse_sql(&SingleStoreDialect {}, &shorter);
    }
}

#[test]
fn cluster_as_alias() {
    for sql in [
        "SELECT cluster.a FROM t cluster",
        "SELECT cluster.a FROM t AS cluster",
        "SELECT t.a FROM t JOIN u cluster ON t.a = cluster.a",
        "SELECT * FROM t cluster WHERE cluster.a = 1",
        "SELECT cluster FROM (SELECT a AS cluster FROM t) AS s",
    ] {
        singlestore().verified_stmt(sql);
    }
    singlestore().one_statement_parses_to("SELECT a cluster FROM t", "SELECT a AS cluster FROM t");

    let select = singlestore().verified_only_select("SELECT * FROM t cluster JOIN u ON true");
    match &select.from[0].relation {
        TableFactor::Table { name, alias, .. } => {
            assert_eq!(name.to_string(), "t");
            assert_eq!(alias.as_ref().unwrap().name.value, "cluster");
        }
        other => panic!("expected table t, got {other:?}"),
    }
    assert_eq!(select.from[0].joins.len(), 1);
}

#[test]
fn repeated_select_distinct() {
    for (sql, canonical) in [
        (
            "SELECT DISTINCT DISTINCT a FROM t",
            "SELECT DISTINCT a FROM t",
        ),
        (
            "SELECT DISTINCT DISTINCT DISTINCT a FROM t",
            "SELECT DISTINCT a FROM t",
        ),
        (
            "SELECT DISTINCTROW DISTINCT a FROM t",
            "SELECT DISTINCT a FROM t",
        ),
        (
            "SELECT DISTINCT DISTINCTROW a FROM t",
            "SELECT DISTINCT a FROM t",
        ),
        ("SELECT ALL ALL a FROM t", "SELECT ALL a FROM t"),
        (
            "SELECT DISTINCT STRAIGHT_JOIN DISTINCT a FROM t",
            "SELECT DISTINCT STRAIGHT_JOIN a FROM t",
        ),
        (
            "SELECT WITH (materialize = off) DISTINCT DISTINCT a FROM t",
            "SELECT WITH (materialize = off) DISTINCT a FROM t",
        ),
    ] {
        singlestore().one_statement_parses_to(sql, canonical);
    }

    for sql in [
        "SELECT DISTINCT ALL a FROM t",
        "SELECT ALL DISTINCT a FROM t",
        "SELECT DISTINCT DISTINCT ALL a FROM t",
        "SELECT ALL ALL DISTINCT a FROM t",
    ] {
        assert!(singlestore().parse_sql_statements(sql).is_err(), "{sql}");
    }

    TestedDialects::new(vec![Box::new(MySqlDialect {})])
        .parse_sql_statements("SELECT DISTINCT DISTINCT a FROM t")
        .unwrap_err();
}

#[test]
fn into_after_the_query() {
    for sql in [
        "SELECT a FROM s INTO @v",
        "SELECT a, b FROM s WHERE a = 1 INTO @v, @w",
        "SELECT a FROM s ORDER BY a LIMIT 1 INTO @v",
        "SELECT a FROM s LIMIT 1 FOR UPDATE INTO @v",
        "SELECT a FROM s INTO @v OPTION (resource_pool = default_pool)",
        "SELECT a FROM s UNION ALL SELECT b FROM t INTO @v",
        "SELECT a FROM s INTO x",
        "SELECT a FROM s INTO OUTFILE '/x.csv'",
        "SELECT a FROM s INTO OUTFILE '/x.csv' FIELDS TERMINATED BY ',' ENCLOSED BY '\"' LINES TERMINATED BY '\\n'",
        "SELECT a FROM s INTO FS '/x.csv'",
        "SELECT a FROM s INTO S3 'bucket/x' CONFIG '{}' CREDENTIALS '{}' FORMAT PARQUET WITH COMPRESSION",
        "SELECT a FROM s INTO GCS 'bucket/x' CONFIG '{}' CREDENTIALS '{}'",
        "SELECT a FROM s INTO AZURE 'container/x' CREDENTIALS '{}' WITH COMPRESSION GZIP",
        "SELECT a FROM s INTO HDFS 'hdfs://h:8020/x'",
        "SELECT a FROM s INTO KAFKA 'host:9092/topic' FIELDS TERMINATED BY ','",
        "SELECT a FROM s INTO LINK lk 'backups/x'",
    ] {
        singlestore().verified_stmt(sql);
    }

    let query = singlestore().verified_query("SELECT a FROM s INTO s3");
    assert_eq!(
        query.into,
        Some(QueryInto::Variables(vec![Expr::Identifier(Ident::new(
            "s3"
        ))]))
    );
    match singlestore()
        .verified_query("SELECT a FROM s ORDER BY a INTO FS '/x'")
        .into
    {
        Some(QueryInto::Export {
            target: LoadDataSource::Cloud { kind, location, .. },
            ..
        }) => {
            assert_eq!(kind, LoadDataSourceKind::Fs);
            assert_eq!(location, "/x");
        }
        other => panic!("expected an export, got {other:?}"),
    }

    for sql in [
        "SELECT a FROM s INTO",
        "SELECT a FROM s INTO OUTFILE",
        "SELECT a FROM s INTO @v LIMIT 1",
        "SELECT a FROM s INTO @v FOR UPDATE",
        "SELECT a FROM s OPTION (resource_pool = default_pool) INTO @v",
        "SELECT a FROM s INTO S3 'bucket/x' FORMAT",
    ] {
        assert!(singlestore().parse_sql_statements(sql).is_err(), "{sql}");
    }

    TestedDialects::new(vec![Box::new(MySqlDialect {})])
        .parse_sql_statements("SELECT a FROM s INTO @v")
        .unwrap_err();
}

#[test]
fn profile() {
    for sql in [
        "PROFILE SELECT a FROM s WHERE a = 1",
        "PROFILE SELECT s.a, r.v FROM s JOIN r ON r.k = s.a",
        "PROFILE WITH x AS (SELECT a FROM s) SELECT * FROM x",
        "PROFILE UPDATE s SET c = c + 1 WHERE a = 8",
        "PROFILE DELETE FROM s WHERE a = 8",
    ] {
        singlestore().verified_stmt(sql);
    }
    match singlestore().verified_stmt("PROFILE SELECT 1") {
        Statement::Explain {
            describe_alias,
            statement,
            ..
        } => {
            assert_eq!(describe_alias, DescribeAlias::Profile);
            assert!(matches!(*statement, Statement::Query(_)));
        }
        other => panic!("expected a profile, got {other:?}"),
    }

    for sql in ["PROFILE", "PROFILE SELECT FROM s"] {
        assert!(singlestore().parse_sql_statements(sql).is_err(), "{sql}");
    }
    TestedDialects::new(vec![Box::new(MySqlDialect {})])
        .parse_sql_statements("PROFILE SELECT 1")
        .unwrap_err();
}

#[test]
fn create_database_partitions() {
    for sql in [
        "CREATE DATABASE d PARTITIONS 4",
        "CREATE DATABASE IF NOT EXISTS d DEFAULT CHARACTER SET utf8mb4 PARTITIONS 2",
    ] {
        singlestore().verified_stmt(sql);
    }
    singlestore().one_statement_parses_to(
        "CREATE DATABASE d PARTITIONS = 2 DEFAULT CHARSET utf8mb4",
        "CREATE DATABASE d DEFAULT CHARACTER SET utf8mb4 PARTITIONS 2",
    );
    match singlestore().verified_stmt("CREATE DATABASE d PARTITIONS 8") {
        Statement::CreateDatabase { partitions, .. } => assert_eq!(partitions, Some(8)),
        other => panic!("expected CREATE DATABASE, got {other:?}"),
    }

    for sql in [
        "CREATE DATABASE d PARTITIONS",
        "CREATE DATABASE d PARTITIONS 'x'",
        "CREATE DATABASE d PARTITIONS 2 PARTITIONS 2",
    ] {
        assert!(singlestore().parse_sql_statements(sql).is_err(), "{sql}");
    }
    TestedDialects::new(vec![Box::new(MySqlDialect {})])
        .parse_sql_statements("CREATE DATABASE d PARTITIONS 2")
        .unwrap_err();
}

#[test]
fn analyze_table_histograms() {
    for sql in [
        "ANALYZE TABLE s",
        "ANALYZE TABLE s COLUMNS a, b ENABLE",
        "ANALYZE TABLE s COLUMNS ALL ENABLE",
        "ANALYZE TABLE s COLUMNS c DISABLE",
        "ANALYZE TABLE s COLUMNS ALL DISABLE",
        "ANALYZE TABLE s DROP",
    ] {
        singlestore().verified_stmt(sql);
    }
    match singlestore().verified_stmt("ANALYZE TABLE s COLUMNS a ENABLE") {
        Statement::Analyze(analyze) => assert_eq!(
            analyze.histograms,
            Some(AnalyzeHistograms::Columns {
                columns: vec![Ident::new("a")],
                enable: true
            })
        ),
        other => panic!("expected ANALYZE, got {other:?}"),
    }

    for sql in [
        "ANALYZE TABLE s COLUMNS",
        "ANALYZE TABLE s COLUMNS a",
        "ANALYZE TABLE s COLUMNS ALL a ENABLE",
        "ANALYZE TABLE s DROP COLUMNS",
    ] {
        assert!(singlestore().parse_sql_statements(sql).is_err(), "{sql}");
    }
    TestedDialects::new(vec![Box::new(MySqlDialect {})])
        .parse_sql_statements("ANALYZE TABLE s DROP")
        .unwrap_err();
}

#[test]
fn drop_force() {
    for sql in [
        "DROP TABLE t FORCE",
        "DROP TABLE IF EXISTS t FORCE",
        "DROP DATABASE IF EXISTS d FORCE",
    ] {
        singlestore().verified_stmt(sql);
    }
    match singlestore().verified_stmt("DROP TABLE t FORCE") {
        Statement::Drop { force, .. } => assert!(force),
        other => panic!("expected DROP, got {other:?}"),
    }

    for sql in ["DROP VIEW v FORCE", "DROP TABLE t FORCE FORCE"] {
        assert!(singlestore().parse_sql_statements(sql).is_err(), "{sql}");
    }
    TestedDialects::new(vec![Box::new(MySqlDialect {})])
        .parse_sql_statements("DROP TABLE t FORCE")
        .unwrap_err();
}

#[test]
fn show_create_aggregate() {
    for sql in [
        "SHOW CREATE AGGREGATE agg_sum",
        "SHOW CREATE AGGREGATE d.agg_sum",
    ] {
        singlestore().verified_stmt(sql);
    }
    match singlestore().verified_stmt("SHOW CREATE AGGREGATE agg_sum") {
        Statement::ShowCreate { obj_type, .. } => {
            assert_eq!(obj_type, ShowCreateObject::Aggregate)
        }
        other => panic!("expected SHOW CREATE, got {other:?}"),
    }
    singlestore()
        .parse_sql_statements("SHOW CREATE AGGREGATE")
        .unwrap_err();
    TestedDialects::new(vec![Box::new(MySqlDialect {})])
        .parse_sql_statements("SHOW CREATE AGGREGATE agg_sum")
        .unwrap_err();
}

#[test]
fn array_element_null() {
    for sql in [
        "SELECT (SPLIT(a, '-') :> ARRAY(TEXT NULL))[0] FROM s",
        "SELECT SPLIT(a, '-') :> ARRAY(INT NULL) FROM s",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE a ARRAY(INT NULL) = CREATE_ARRAY(2); BEGIN END",
    ] {
        singlestore().verified_stmt(sql);
    }
    let select = singlestore().verified_only_select("SELECT a :> ARRAY(TEXT NULL) FROM s");
    match &select.projection[0] {
        SelectItem::UnnamedExpr(Expr::Cast { data_type, .. }) => assert_eq!(
            *data_type,
            DataType::Array(ArrayElemTypeDef::ParenthesisNull(Box::new(DataType::Text)))
        ),
        other => panic!("expected a cast, got {other:?}"),
    }

    for sql in [
        "SELECT a :> ARRAY(TEXT NULL NULL) FROM s",
        "SELECT a :> ARRAY(TEXT NOT NULL NULL) FROM s",
    ] {
        singlestore().parse_sql_statements(sql).unwrap_err();
    }
    TestedDialects::new(vec![Box::new(SnowflakeDialect {})])
        .parse_sql_statements("SELECT CAST(a AS ARRAY(TEXT NULL))")
        .unwrap_err();
}

#[test]
fn mod_operator() {
    singlestore().one_statement_parses_to("SELECT a MOD 2 FROM s", "SELECT a % 2 FROM s");
    singlestore().one_statement_parses_to(
        "SELECT a + b MOD 3 * 2, MOD(a, 2) FROM s",
        "SELECT a + b % 3 * 2, MOD(a, 2) FROM s",
    );
    let select = singlestore().verified_only_select("SELECT a + b % 3 FROM s");
    assert!(matches!(
        select.projection[0],
        SelectItem::UnnamedExpr(Expr::BinaryOp {
            op: BinaryOperator::Plus,
            ..
        })
    ));

    singlestore()
        .parse_sql_statements("SELECT a MOD")
        .unwrap_err();
    TestedDialects::new(vec![Box::new(MySqlDialect {})])
        .parse_sql_statements("SELECT a MOD 2 FROM s")
        .unwrap_err();
}

#[test]
fn lock_in_share_mode() {
    for sql in [
        "SELECT a FROM s LOCK IN SHARE MODE",
        "SELECT a FROM s WHERE a = 1 ORDER BY a LIMIT 1 LOCK IN SHARE MODE",
        "SELECT a FROM s LIMIT 1 LOCK IN SHARE MODE INTO @v",
    ] {
        singlestore().verified_stmt(sql);
    }
    let query = singlestore().verified_query("SELECT a FROM s LOCK IN SHARE MODE");
    assert_eq!(query.locks.len(), 1);
    assert_eq!(query.locks[0].lock_type, LockType::ShareMode);

    for sql in [
        "SELECT a FROM s LOCK IN SHARE",
        "SELECT a FROM s LOCK IN MODE",
    ] {
        singlestore().parse_sql_statements(sql).unwrap_err();
    }
    TestedDialects::new(vec![Box::new(MySqlDialect {})])
        .parse_sql_statements("SELECT a FROM s LOCK IN SHARE MODE")
        .unwrap_err();
}

#[test]
fn end_as_a_column_alias() {
    singlestore().one_statement_parses_to(
        "SELECT CASE WHEN a = 1 THEN 2 END end FROM s",
        "SELECT CASE WHEN a = 1 THEN 2 END AS end FROM s",
    );
    singlestore().verified_stmt(
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE x INT = 0; BEGIN CASE x WHEN 0 THEN x = 1; ELSE x = 2; END CASE; ECHO SELECT x AS end; END",
    );
    singlestore()
        .parse_sql_statements("SELECT CASE WHEN a = 1 THEN 2 END END END FROM s")
        .unwrap_err();
    TestedDialects::new(vec![Box::new(MySqlDialect {})])
        .parse_sql_statements("SELECT CASE WHEN a = 1 THEN 2 END end FROM s")
        .unwrap_err();
}

#[test]
fn update_of_several_tables() {
    for sql in [
        "UPDATE s, r SET s.b = r.v WHERE r.k = s.a",
        "UPDATE s AS x, r, t SET x.b = r.v WHERE r.k = x.a AND t.id = r.k",
    ] {
        singlestore().verified_stmt(sql);
    }
    match singlestore().verified_stmt("UPDATE s, r SET s.b = r.v") {
        Statement::Update(update) => match update.from {
            Some(UpdateTableFromKind::AfterTable(tables)) => assert_eq!(tables.len(), 1),
            other => panic!("expected more tables, got {other:?}"),
        },
        other => panic!("expected UPDATE, got {other:?}"),
    }

    for sql in ["UPDATE s, SET s.b = 1", "UPDATE s, r FROM t SET s.b = 1"] {
        singlestore().parse_sql_statements(sql).unwrap_err();
    }
    TestedDialects::new(vec![Box::new(PostgreSqlDialect {})])
        .parse_sql_statements("UPDATE s, r SET s.b = r.v")
        .unwrap_err();
}

#[test]
fn charset_column_option() {
    singlestore().one_statement_parses_to(
        "CREATE TABLE t (a VARCHAR(10) CHARSET utf8mb4 COLLATE utf8mb4_bin, b TEXT CHARSET latin1)",
        "CREATE TABLE t (a VARCHAR(10) CHARACTER SET utf8mb4 COLLATE utf8mb4_bin, b TEXT CHARACTER SET latin1)",
    );
    singlestore()
        .parse_sql_statements("CREATE TABLE t (b TEXT CHARSET)")
        .unwrap_err();
    TestedDialects::new(vec![Box::new(PostgreSqlDialect {})])
        .parse_sql_statements("CREATE TABLE t (b TEXT CHARSET latin1)")
        .unwrap_err();
}

#[test]
fn alter_table_add_column_list() {
    for sql in [
        "ALTER TABLE t ADD (c4 INT, c5 INT)",
        "ALTER TABLE t ADD COLUMN (c4 INT NOT NULL DEFAULT 0)",
    ] {
        singlestore().verified_stmt(sql);
    }
    match singlestore().verified_stmt("ALTER TABLE t ADD (a INT, b TEXT)") {
        Statement::AlterTable(AlterTable { operations, .. }) => match &operations[0] {
            AlterTableOperation::AddColumns { column_defs, .. } => {
                assert_eq!(column_defs.len(), 2)
            }
            other => panic!("expected ADD (...), got {other:?}"),
        },
        other => panic!("expected ALTER TABLE, got {other:?}"),
    }
    for sql in ["ALTER TABLE t ADD ()", "ALTER TABLE t ADD (a INT"] {
        singlestore().parse_sql_statements(sql).unwrap_err();
    }
    TestedDialects::new(vec![Box::new(PostgreSqlDialect {})])
        .parse_sql_statements("ALTER TABLE t ADD (a INT, b INT)")
        .unwrap_err();
}

#[test]
fn alter_table_change_column_name_only() {
    singlestore().one_statement_parses_to(
        "ALTER TABLE t CHANGE c c_renamed",
        "ALTER TABLE t CHANGE COLUMN c c_renamed",
    );
    singlestore().verified_stmt("ALTER TABLE t CHANGE COLUMN c c_renamed, ADD COLUMN d INT");
    singlestore().verified_stmt("ALTER TABLE t CHANGE COLUMN c c_other INT");
    match singlestore().verified_stmt("ALTER TABLE t CHANGE COLUMN a b") {
        Statement::AlterTable(AlterTable { operations, .. }) => match &operations[0] {
            AlterTableOperation::ChangeColumn { data_type, .. } => {
                assert_eq!(*data_type, DataType::Unspecified)
            }
            other => panic!("expected CHANGE, got {other:?}"),
        },
        other => panic!("expected ALTER TABLE, got {other:?}"),
    }
    singlestore()
        .parse_sql_statements("ALTER TABLE t CHANGE c")
        .unwrap_err();
    TestedDialects::new(vec![Box::new(MySqlDialect {})])
        .parse_sql_statements("ALTER TABLE t CHANGE c c_renamed")
        .unwrap_err();
}

#[test]
fn alter_table_drop_key() {
    singlestore().one_statement_parses_to(
        "ALTER TABLE t DROP KEY idx_c",
        "ALTER TABLE t DROP INDEX idx_c",
    );
    singlestore().verified_stmt("ALTER TABLE t DROP PRIMARY KEY");
    singlestore()
        .parse_sql_statements("ALTER TABLE t DROP KEY")
        .unwrap_err();
    TestedDialects::new(vec![Box::new(PostgreSqlDialect {})])
        .parse_sql_statements("ALTER TABLE t DROP KEY idx_c")
        .unwrap_err();
}

#[test]
fn alter_table_rename_without_to() {
    for sql in [
        "ALTER TABLE t RENAME t2",
        "ALTER TABLE t RENAME d.t2",
        "ALTER TABLE t RENAME TO t2",
    ] {
        singlestore().verified_stmt(sql);
    }
    match singlestore().verified_stmt("ALTER TABLE t RENAME t2") {
        Statement::AlterTable(AlterTable { operations, .. }) => assert!(matches!(
            &operations[0],
            AlterTableOperation::RenameTable {
                table_name: RenameTableNameKind::Bare(_)
            }
        )),
        other => panic!("expected ALTER TABLE, got {other:?}"),
    }
    singlestore()
        .parse_sql_statements("ALTER TABLE t RENAME")
        .unwrap_err();
    TestedDialects::new(vec![Box::new(MySqlDialect {})])
        .parse_sql_statements("ALTER TABLE t RENAME t2")
        .unwrap_err();
}

#[test]
fn alter_table_engine() {
    singlestore().verified_stmt("ALTER TABLE t ENGINE = rowstore");
    singlestore()
        .parse_sql_statements("ALTER TABLE t ENGINE =")
        .unwrap_err();
}

#[test]
fn drop_tables() {
    singlestore().one_statement_parses_to("DROP TABLES IF EXISTS t", "DROP TABLE IF EXISTS t");
    singlestore()
        .parse_sql_statements("DROP TABLES")
        .unwrap_err();
    TestedDialects::new(vec![Box::new(MySqlDialect {})])
        .parse_sql_statements("DROP TABLES t")
        .unwrap_err();
}

#[test]
fn create_routine_deterministic() {
    singlestore()
        .verified_stmt("CREATE FUNCTION f() RETURNS INT DETERMINISTIC AS BEGIN RETURN 1; END");
    assert!(
        create_routine("CREATE FUNCTION f() RETURNS INT DETERMINISTIC AS BEGIN RETURN 1; END")
            .deterministic
    );
    assert!(
        !create_routine("CREATE FUNCTION f() RETURNS INT AS BEGIN RETURN 1; END").deterministic
    );
    singlestore()
        .parse_sql_statements(
            "CREATE FUNCTION f() RETURNS INT DETERMINISTIC DETERMINISTIC AS BEGIN RETURN 1; END",
        )
        .unwrap_err();
}

#[test]
fn set_with_colon_equals() {
    singlestore().one_statement_parses_to("SET @y := 'text'", "SET @y = 'text'");
    singlestore().one_statement_parses_to(
        "SET @y := 'text', @z = @x + 1",
        "SET @y = 'text', @z = @x + 1",
    );
    singlestore().parse_sql_statements("SET @y :=").unwrap_err();
    TestedDialects::new(vec![Box::new(PostgreSqlDialect {})])
        .parse_sql_statements("SET y := 1")
        .unwrap_err();
}

#[test]
fn set_character_set() {
    for sql in ["SET CHARACTER SET utf8mb4", "SET CHARSET utf8mb4"] {
        singlestore().verified_stmt(sql);
    }
    for sql in ["SET CHARSET", "SET CHARACTER SET"] {
        singlestore().parse_sql_statements(sql).unwrap_err();
    }
    TestedDialects::new(vec![Box::new(PostgreSqlDialect {})])
        .parse_sql_statements("SET CHARSET utf8mb4")
        .unwrap_err();
}

#[test]
fn compound_assignment_operators_are_one_word() {
    for sql in [
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE x INT = 1; BEGIN x + = 1; END",
        "CREATE OR REPLACE PROCEDURE pp() AS DECLARE x INT = 1; BEGIN x - = 1; END",
    ] {
        singlestore().parse_sql_statements(sql).unwrap_err();
    }
    singlestore()
        .verified_stmt("CREATE OR REPLACE PROCEDURE pp() AS DECLARE x INT = 1; BEGIN x += 1; END");
}

#[test]
fn typed_literal_words_are_names_with_a_string_alias() {
    singlestore().one_statement_parses_to(
        "SELECT date '2026-01-01', timestamp '2026-01-01 10:00:00', time '10:00:00'",
        "SELECT date AS '2026-01-01', timestamp AS '2026-01-01 10:00:00', time AS '10:00:00'",
    );
    singlestore().one_statement_parses_to(
        "SELECT DATE'2026-01-01' FROM s",
        "SELECT DATE AS '2026-01-01' FROM s",
    );

    let select = singlestore().verified_only_select_with_canonical(
        "SELECT date '2026-01-01' FROM s",
        "SELECT date AS '2026-01-01' FROM s",
    );
    match &select.projection[0] {
        SelectItem::ExprWithAlias { expr, alias } => {
            assert_eq!(*expr, Expr::Identifier(Ident::new("date")));
            assert_eq!(*alias, Ident::with_quote('\'', "2026-01-01"));
        }
        other => panic!("expected an aliased column, got {other:?}"),
    }

    singlestore().verified_stmt("SELECT date FROM s");
    singlestore().verified_stmt("SELECT CAST('2026-01-01' AS DATE)");
    singlestore().verified_stmt("SELECT INTERVAL '1' DAY");

    for sql in [
        "SELECT * FROM s WHERE d > DATE '2026-01-01'",
        "SELECT * FROM s WHERE '2021-01-01' > date '2020-01-01'",
        "SELECT date '2026-01-01' AS x",
        "SELECT date '2026-01-01' 'x'",
    ] {
        singlestore().parse_sql_statements(sql).unwrap_err();
    }
}

#[test]
fn prefixed_strings_are_names_with_a_string_alias() {
    singlestore().one_statement_parses_to("SELECT n'nat'", "SELECT n AS 'nat'");
    singlestore().one_statement_parses_to("SELECT N'nat' FROM s", "SELECT N AS 'nat' FROM s");
    singlestore().one_statement_parses_to("SELECT _utf8mb4'x'", "SELECT _utf8mb4 AS 'x'");
    singlestore().one_statement_parses_to("SELECT _utf8mb4 'x'", "SELECT _utf8mb4 AS 'x'");
    singlestore().one_statement_parses_to(r#"SELECT _utf8mb4"x""#, r#"SELECT _utf8mb4 AS "x""#);

    let tokens = Tokenizer::new(&SingleStoreDialect {}, "n'x'")
        .tokenize()
        .unwrap();
    assert_eq!(
        tokens,
        vec![
            Token::make_word("n", None),
            Token::SingleQuotedString("x".into())
        ]
    );

    singlestore().one_statement_parses_to(
        "SELECT x'4142', b'0101', 0x4142",
        "SELECT X'4142', B'0101', X'4142'",
    );

    for sql in [
        "SELECT _utf8mb4 x'41'",
        "SELECT _utf8mb4'x' COLLATE utf8mb4_bin",
        "SELECT n'x' 'y'",
        "SELECT * FROM s WHERE a = _utf8mb4'x'",
        "SELECT * FROM s WHERE a = n'x'",
    ] {
        singlestore().parse_sql_statements(sql).unwrap_err();
    }
}

#[test]
fn binary_introducer() {
    singlestore().one_statement_parses_to("SELECT _binary'abc'", "SELECT _binary 'abc'");
    singlestore().verified_stmt("SELECT _binary 'abc'");
    singlestore().verified_stmt("SELECT * FROM s WHERE a = _binary 'abc'");
    assert!(matches!(
        singlestore().verified_expr("_binary 'abc'"),
        Expr::Prefixed { .. }
    ));
}

#[test]
fn typed_literals_and_prefixed_strings_read_as_before_elsewhere() {
    let elsewhere =
        TestedDialects::new(vec![Box::new(MySqlDialect {}), Box::new(GenericDialect {})]);
    elsewhere.verified_stmt(
        "SELECT DATE '2026-01-01', TIMESTAMP '2026-01-01 10:00:00', TIME '10:00:00'",
    );
    elsewhere.verified_stmt("SELECT * FROM s WHERE d > DATE '2026-01-01'");
    elsewhere.one_statement_parses_to("SELECT n'nat'", "SELECT N'nat'");
    elsewhere.verified_stmt("SELECT _utf8mb4 'x'");
    elsewhere.verified_stmt("SELECT _binary 'x'");
    elsewhere.verified_stmt("SELECT _utf8mb4 X'41'");
    elsewhere.verified_stmt("SELECT _utf8mb4 'x' COLLATE utf8mb4_bin");

    assert!(matches!(
        elsewhere.verified_expr("DATE '2026-01-01'"),
        Expr::TypedString(_)
    ));
    assert!(matches!(
        elsewhere.verified_expr("_utf8mb4 'x'"),
        Expr::Prefixed { .. }
    ));
    assert_eq!(
        elsewhere.verified_expr("N'nat'"),
        Expr::value(Value::NationalStringLiteral("nat".into()))
    );

    let tokens = Tokenizer::new(&MySqlDialect {}, "n'x'").tokenize().unwrap();
    assert_eq!(tokens, vec![Token::NationalStringLiteral("x".into())]);
}

#[test]
fn dialect_methods_for_words_before_strings() {
    let d: &dyn Dialect = &SingleStoreDialect {};
    assert!(d.reads_word_before_string_as_name());
    assert!(!d.supports_national_string_literal());
    for other in [&MySqlDialect {} as &dyn Dialect, &GenericDialect {}] {
        assert!(!other.reads_word_before_string_as_name());
        assert!(other.supports_national_string_literal());
    }
}

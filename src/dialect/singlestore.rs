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

use core::any::TypeId;

#[cfg(not(feature = "std"))]
use alloc::{string::String, vec::Vec};

use crate::{
    ast::{
        AlterPipelineOperation, Assignment, BinaryOperator, ColumnOption, CreatePipeline,
        DescribeAlias, Expr, LoadDataColumn, LoadDataCompression, LoadDataCsvOptions,
        LoadDataErrorMode, LoadDataFields, LoadDataFormat, LoadDataLines, LoadDataPath,
        LoadDataSource, LoadDataSourceKind, LoadDataTarget, NullDefinedBy, OnInsert,
        PipelineOption, PipelineSetting, PipelineStatement, PipelineTarget, QueryInto,
        SingleStoreLoadData, SkipErrorKind, Statement,
    },
    dialect::{BindPlaceholderStyle, Dialect, MySqlDialect, Precedence},
    keywords::Keyword,
    parser::{Parser, ParserError},
    tokenizer::Token,
};

const MYSQL: MySqlDialect = MySqlDialect {};

/// A [`Dialect`] for [SingleStore](https://docs.singlestore.com/cloud/reference/sql-reference/).
///
/// SingleStore speaks the MySQL wire protocol and most of its SQL, so every
/// method delegates to [`MySqlDialect`] and reports MySQL's [`TypeId`], which
/// keeps the parser's `dialect_of!(... MySqlDialect ...)` branches working.
/// SingleStore-only syntax is switched on by dedicated `Dialect` methods
/// instead of `dialect_of!`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SingleStoreDialect {}

impl Dialect for SingleStoreDialect {
    fn dialect(&self) -> TypeId {
        MYSQL.dialect()
    }

    fn supports_string_literal_table_alias(&self, explicit: bool) -> bool {
        MYSQL.supports_string_literal_table_alias(explicit)
    }

    fn is_identifier_start(&self, ch: char) -> bool {
        MYSQL.is_identifier_start(ch)
    }

    fn is_identifier_part(&self, ch: char) -> bool {
        MYSQL.is_identifier_part(ch)
    }

    fn is_delimited_identifier_start(&self, ch: char) -> bool {
        MYSQL.is_delimited_identifier_start(ch)
    }

    fn identifier_quote_style(&self, identifier: &str) -> Option<char> {
        MYSQL.identifier_quote_style(identifier)
    }

    fn ordered_bind_placeholder_style(&self) -> Option<BindPlaceholderStyle> {
        MYSQL.ordered_bind_placeholder_style()
    }

    fn supports_string_literal_backslash_escape(&self) -> bool {
        MYSQL.supports_string_literal_backslash_escape()
    }

    fn supports_string_literal_concatenation(&self) -> bool {
        MYSQL.supports_string_literal_concatenation()
    }

    fn supports_national_string_literal(&self) -> bool {
        false
    }

    fn reads_word_before_string_as_name(&self) -> bool {
        true
    }

    fn ignores_wildcard_escapes(&self) -> bool {
        MYSQL.ignores_wildcard_escapes()
    }

    fn supports_numeric_prefix(&self) -> bool {
        MYSQL.supports_numeric_prefix()
    }

    fn supports_literal_prefix_in_qualified_name(&self) -> bool {
        MYSQL.supports_literal_prefix_in_qualified_name()
    }

    fn supports_bitwise_shift_operators(&self) -> bool {
        MYSQL.supports_bitwise_shift_operators()
    }

    fn supports_singular_value_keyword(&self) -> bool {
        MYSQL.supports_singular_value_keyword()
    }

    fn supports_multiline_comment_hints(&self) -> bool {
        MYSQL.supports_multiline_comment_hints()
    }

    fn parse_infix(
        &self,
        parser: &mut Parser,
        expr: &Expr,
        precedence: u8,
    ) -> Option<Result<Expr, ParserError>> {
        if parser.parse_keyword(Keyword::MOD) {
            return Some(
                parser
                    .parse_subexpr(precedence)
                    .map(|right| Expr::BinaryOp {
                        left: Box::new(expr.clone()),
                        op: BinaryOperator::Modulo,
                        right: Box::new(right),
                    }),
            );
        }
        MYSQL.parse_infix(parser, expr, precedence)
    }

    fn parse_statement(&self, parser: &mut Parser) -> Option<Result<Statement, ParserError>> {
        if let Some(statement) = parse_routine_statement(parser) {
            return Some(statement);
        }
        if let Some(statement) = parse_pipeline_or_load_data(parser) {
            return Some(statement);
        }
        if parser.parse_keyword(Keyword::PROFILE) {
            return Some(parse_profile(parser));
        }
        MYSQL.parse_statement(parser)
    }

    fn require_interval_qualifier(&self) -> bool {
        MYSQL.require_interval_qualifier()
    }

    fn supports_limit_comma(&self) -> bool {
        MYSQL.supports_limit_comma()
    }

    fn supports_create_table_select(&self) -> bool {
        MYSQL.supports_create_table_select()
    }

    fn supports_insert_set(&self) -> bool {
        MYSQL.supports_insert_set()
    }

    fn supports_user_host_grantee(&self) -> bool {
        MYSQL.supports_user_host_grantee()
    }

    /// `CLUSTER` may name a table, while `OPTION`, `INTO` and `LOCK` start a query's
    /// trailing `OPTION (...)`, `INTO ...` and `LOCK IN SHARE MODE`.
    fn is_table_factor_alias(&self, explicit: bool, kw: &Keyword, parser: &mut Parser) -> bool {
        match kw {
            Keyword::CLUSTER => true,
            Keyword::OPTION | Keyword::INTO | Keyword::LOCK => explicit,
            _ => MYSQL.is_table_factor_alias(explicit, kw, parser),
        }
    }

    fn supports_table_hints(&self) -> bool {
        MYSQL.supports_table_hints()
    }

    fn requires_single_line_comment_whitespace(&self) -> bool {
        MYSQL.requires_single_line_comment_whitespace()
    }

    fn supports_hash_comment(&self) -> bool {
        MYSQL.supports_hash_comment()
    }

    fn supports_match_against(&self) -> bool {
        MYSQL.supports_match_against()
    }

    fn supports_select_modifiers(&self) -> bool {
        MYSQL.supports_select_modifiers()
    }

    fn supports_set_names(&self) -> bool {
        MYSQL.supports_set_names()
    }

    fn supports_comma_separated_set_assignments(&self) -> bool {
        MYSQL.supports_comma_separated_set_assignments()
    }

    fn supports_alter_column_position(&self) -> bool {
        MYSQL.supports_alter_column_position()
    }

    fn supports_update_order_by(&self) -> bool {
        MYSQL.supports_update_order_by()
    }

    fn supports_data_type_signed_suffix(&self) -> bool {
        MYSQL.supports_data_type_signed_suffix()
    }

    fn supports_data_type_zerofill_suffix(&self) -> bool {
        MYSQL.supports_data_type_zerofill_suffix()
    }

    fn supports_cross_join_constraint(&self) -> bool {
        MYSQL.supports_cross_join_constraint()
    }

    fn supports_double_ampersand_operator(&self) -> bool {
        MYSQL.supports_double_ampersand_operator()
    }

    /// `MOD` binds as `%` does.
    fn get_next_precedence(&self, parser: &Parser) -> Option<Result<u8, ParserError>> {
        if keyword_at(parser, 0) == Keyword::MOD {
            return Some(Ok(self.prec_value(Precedence::MulDivModOp)));
        }
        MYSQL.get_next_precedence(parser)
    }

    fn supports_binary_kw_as_cast(&self) -> bool {
        MYSQL.supports_binary_kw_as_cast()
    }

    fn supports_table_partitions(&self) -> bool {
        MYSQL.supports_table_partitions()
    }

    fn supports_comment_optimizer_hint(&self) -> bool {
        MYSQL.supports_comment_optimizer_hint()
    }

    fn supports_constraint_keyword_without_name(&self) -> bool {
        MYSQL.supports_constraint_keyword_without_name()
    }

    fn supports_key_column_option(&self) -> bool {
        MYSQL.supports_key_column_option()
    }

    fn supports_group_by_with_modifier(&self) -> bool {
        MYSQL.supports_group_by_with_modifier()
    }

    fn supports_left_associative_joins_without_parens(&self) -> bool {
        MYSQL.supports_left_associative_joins_without_parens()
    }

    fn supports_colon_gt_cast(&self) -> bool {
        true
    }

    /// SingleStore accepts `!<expr>`, unlike this crate's [`MySqlDialect`].
    fn supports_bang_not_operator(&self) -> bool {
        true
    }

    /// `ON` never names a column, so that `INSERT ... SELECT 1 ON DUPLICATE KEY ...` parses;
    /// neither does `OPTION`, which starts a query's trailing `OPTION (...)`.
    fn is_column_alias(&self, kw: &Keyword, parser: &mut Parser) -> bool {
        match kw {
            Keyword::ON | Keyword::OPTION => false,
            Keyword::CLUSTER | Keyword::END => true,
            _ => MYSQL.is_column_alias(kw, parser),
        }
    }

    fn supports_json_colon_operators(&self) -> bool {
        true
    }

    fn supports_vector_infix_operators(&self) -> bool {
        true
    }

    fn supports_order_by_search_options(&self) -> bool {
        true
    }

    fn supports_match_table_against(&self) -> bool {
        true
    }

    fn supports_rowstore_and_reference_tables(&self) -> bool {
        true
    }

    fn supports_columnstore_keys(&self) -> bool {
        true
    }

    fn supports_persisted_computed_columns(&self) -> bool {
        true
    }

    fn supports_procedural_sql_blocks(&self) -> bool {
        true
    }

    fn supports_columnstore_table_options(&self) -> bool {
        true
    }

    fn supports_vector_and_multi_value_indexes(&self) -> bool {
        true
    }

    fn supports_fulltext_version(&self) -> bool {
        true
    }

    fn supports_on_duplicate_key_delete(&self) -> bool {
        true
    }

    fn supports_alter_table_extensions(&self) -> bool {
        true
    }

    fn supports_optimize_table_modes(&self) -> bool {
        true
    }

    fn supports_optimize_table(&self) -> bool {
        true
    }

    fn supports_select_with_hints(&self) -> bool {
        true
    }

    fn supports_join_with_hints(&self) -> bool {
        true
    }

    fn supports_analyze_histograms(&self) -> bool {
        true
    }

    fn supports_set_character_set(&self) -> bool {
        true
    }

    fn supports_set_colon_equals(&self) -> bool {
        true
    }

    fn supports_drop_tables_keyword(&self) -> bool {
        true
    }

    fn supports_rename_table_without_to(&self) -> bool {
        true
    }

    fn supports_alter_table_drop_key(&self) -> bool {
        true
    }

    fn supports_change_column_without_type(&self) -> bool {
        true
    }

    fn supports_add_column_list(&self) -> bool {
        true
    }

    fn supports_charset_column_option(&self) -> bool {
        true
    }

    fn supports_update_of_several_tables(&self) -> bool {
        true
    }

    fn supports_lock_in_share_mode(&self) -> bool {
        true
    }

    fn supports_show_create_aggregate(&self) -> bool {
        true
    }

    fn supports_drop_force(&self) -> bool {
        true
    }

    fn supports_create_database_partitions(&self) -> bool {
        true
    }

    fn supports_into_after_query(&self) -> bool {
        true
    }

    fn supports_query_option_clause(&self) -> bool {
        true
    }

    fn supports_repeated_select_distinct(&self) -> bool {
        true
    }

    fn supports_array_typedef_with_parentheses(&self) -> bool {
        true
    }

    fn supports_array_element_null(&self) -> bool {
        true
    }

    fn supports_array_element_not_null(&self) -> bool {
        true
    }

    fn parse_column_option(
        &self,
        parser: &mut Parser,
    ) -> Result<Option<Result<Option<ColumnOption>, ParserError>>, ParserError> {
        let words: &[&str] = if parser.parse_keyword(Keyword::SPARSE) {
            &["SPARSE"]
        } else if parser.parse_keywords(&[Keyword::SERIES, Keyword::TIMESTAMP]) {
            &["SERIES", "TIMESTAMP"]
        } else if parser.parse_keywords(&[Keyword::AUTO_INCREMENT, Keyword::AS, Keyword::SEQUENCE])
        {
            &["AUTO_INCREMENT", "AS", "SEQUENCE"]
        } else {
            return Ok(None);
        };
        let tokens = words.iter().copied().map(Token::make_keyword).collect();
        Ok(Some(Ok(Some(ColumnOption::DialectSpecific(tokens)))))
    }
}

/// Parses the statement after `PROFILE`.
fn parse_profile(parser: &mut Parser) -> Result<Statement, ParserError> {
    let statement = parser.parse_statement()?;
    Ok(Statement::Explain {
        describe_alias: DescribeAlias::Profile,
        analyze: false,
        verbose: false,
        query_plan: false,
        estimate: false,
        statement: Box::new(statement),
        format: None,
        options: None,
    })
}

fn keyword_at(parser: &Parser, n: usize) -> Keyword {
    match &parser.peek_nth_token_ref(n).token {
        Token::Word(w) => w.keyword,
        _ => Keyword::NoKeyword,
    }
}

/// Recognises `LOAD DATA`, `CREATE PIPELINE` and the pipeline control statements
/// without consuming anything, then parses them.
fn parse_pipeline_or_load_data(parser: &mut Parser) -> Option<Result<Statement, ParserError>> {
    let first = keyword_at(parser, 0);
    let second = keyword_at(parser, 1);
    match first {
        Keyword::LOAD if second == Keyword::DATA => {
            let source_start = match keyword_at(parser, 2) {
                Keyword::LOCAL => keyword_at(parser, 3) == Keyword::INFILE,
                Keyword::INFILE
                | Keyword::S3
                | Keyword::GCS
                | Keyword::AZURE
                | Keyword::HDFS
                | Keyword::KAFKA
                | Keyword::FS
                | Keyword::LINK => true,
                _ => false,
            };
            source_start.then(|| {
                parser.advance_token(); // LOAD
                parser.advance_token(); // DATA
                parse_load_data(parser, false).map(Statement::SingleStoreLoadData)
            })
        }
        Keyword::CREATE => {
            let mut i = 1;
            if keyword_at(parser, i) == Keyword::OR && keyword_at(parser, i + 1) == Keyword::REPLACE
            {
                i += 2;
            }
            if keyword_at(parser, i) == Keyword::AGGREGATOR {
                i += 1;
            }
            (keyword_at(parser, i) == Keyword::PIPELINE)
                .then(|| parse_create_pipeline(parser).map(Statement::CreatePipeline))
        }
        Keyword::START | Keyword::STOP
            if second == Keyword::PIPELINE
                || (matches!(second, Keyword::ALL | Keyword::FAILED)
                    && keyword_at(parser, 2) == Keyword::PIPELINES) =>
        {
            Some(parse_start_stop(parser).map(Statement::Pipeline))
        }
        Keyword::DROP | Keyword::TEST | Keyword::ALTER | Keyword::DETACH | Keyword::OPTIMIZE
            if second == Keyword::PIPELINE =>
        {
            Some(parse_drop_test_alter(parser).map(Statement::Pipeline))
        }
        Keyword::SHOW
            if second == Keyword::CREATE && keyword_at(parser, 2) == Keyword::PIPELINE =>
        {
            Some(parse_drop_test_alter(parser).map(Statement::Pipeline))
        }
        _ => None,
    }
}

fn parse_create_pipeline(parser: &mut Parser) -> Result<CreatePipeline, ParserError> {
    parser.expect_keyword_is(Keyword::CREATE)?;
    let or_replace = parser.parse_keywords(&[Keyword::OR, Keyword::REPLACE]);
    let aggregator = parser.parse_keyword(Keyword::AGGREGATOR);
    parser.expect_keyword_is(Keyword::PIPELINE)?;
    let if_not_exists = parser.parse_keywords(&[Keyword::IF, Keyword::NOT, Keyword::EXISTS]);
    if or_replace && if_not_exists {
        return parser.expected_ref(
            "either OR REPLACE or IF NOT EXISTS, not both",
            parser.peek_token_ref(),
        );
    }
    let name = parser.parse_object_name(false)?;
    parser.expect_keyword_is(Keyword::AS)?;
    parser.expect_keywords(&[Keyword::LOAD, Keyword::DATA])?;
    let load_data = parse_load_data(parser, true)?;
    Ok(CreatePipeline {
        or_replace,
        aggregator,
        if_not_exists,
        name,
        load_data,
    })
}

fn parse_start_stop(parser: &mut Parser) -> Result<PipelineStatement, ParserError> {
    let start = parser.parse_keyword(Keyword::START);
    if !start {
        parser.expect_keyword_is(Keyword::STOP)?;
    }
    if parser.parse_keywords(&[Keyword::ALL, Keyword::PIPELINES]) {
        return Ok(if start {
            PipelineStatement::Start {
                target: PipelineTarget::All,
                if_not_running: false,
                foreground: false,
                limit_batches: None,
            }
        } else {
            PipelineStatement::Stop {
                target: PipelineTarget::All,
                if_running: false,
                detach: false,
            }
        });
    }
    if start && parser.parse_keywords(&[Keyword::FAILED, Keyword::PIPELINES]) {
        return Ok(PipelineStatement::Start {
            target: PipelineTarget::Failed,
            if_not_running: false,
            foreground: false,
            limit_batches: None,
        });
    }
    parser.expect_keyword_is(Keyword::PIPELINE)?;
    if start {
        let if_not_running = parser.parse_keywords(&[Keyword::IF, Keyword::NOT, Keyword::RUNNING]);
        let name = parser.parse_object_name(false)?;
        let foreground = parser.parse_keyword(Keyword::FOREGROUND);
        let limit_batches = if foreground && parser.parse_keyword(Keyword::LIMIT) {
            let n = parser.parse_literal_uint()?;
            parser.expect_keyword_is(Keyword::BATCHES)?;
            Some(n)
        } else {
            None
        };
        Ok(PipelineStatement::Start {
            target: PipelineTarget::Named(name),
            if_not_running,
            foreground,
            limit_batches,
        })
    } else {
        let if_running = parser.parse_keywords(&[Keyword::IF, Keyword::RUNNING]);
        let name = parser.parse_object_name(false)?;
        let detach = parser.parse_keyword(Keyword::DETACH);
        Ok(PipelineStatement::Stop {
            target: PipelineTarget::Named(name),
            if_running,
            detach,
        })
    }
}

fn parse_drop_test_alter(parser: &mut Parser) -> Result<PipelineStatement, ParserError> {
    if parser.parse_keywords(&[Keyword::DROP, Keyword::PIPELINE]) {
        let if_exists = parser.parse_keywords(&[Keyword::IF, Keyword::EXISTS]);
        let name = parser.parse_object_name(false)?;
        return Ok(PipelineStatement::Drop { name, if_exists });
    }
    if parser.parse_keywords(&[Keyword::TEST, Keyword::PIPELINE]) {
        let name = parser.parse_object_name(false)?;
        let limit = if parser.parse_keyword(Keyword::LIMIT) {
            Some(parser.parse_literal_uint()?)
        } else {
            None
        };
        return Ok(PipelineStatement::Test { name, limit });
    }
    if parser.parse_keywords(&[Keyword::DETACH, Keyword::PIPELINE]) {
        let if_exists = parser.parse_keywords(&[Keyword::IF, Keyword::EXISTS]);
        let name = parser.parse_object_name(false)?;
        return Ok(PipelineStatement::Detach { name, if_exists });
    }
    if parser.parse_keywords(&[Keyword::OPTIMIZE, Keyword::PIPELINE]) {
        let name = parser.parse_object_name(false)?;
        return Ok(PipelineStatement::Optimize { name });
    }
    if parser.parse_keywords(&[Keyword::SHOW, Keyword::CREATE, Keyword::PIPELINE]) {
        let name = parser.parse_object_name(false)?;
        let extended = parser.parse_keyword(Keyword::EXTENDED);
        return Ok(PipelineStatement::ShowCreate { name, extended });
    }
    parser.expect_keywords(&[Keyword::ALTER, Keyword::PIPELINE])?;
    let name = parser.parse_object_name(false)?;
    let mut operations = Vec::new();
    while let Some(operation) = parse_alter_pipeline_operation(parser)? {
        operations.push(operation);
    }
    if operations.is_empty() {
        return parser.expected_ref(
            "SET, DROP, ENABLE, DISABLE, FIELDS or LINES after ALTER PIPELINE <name>",
            parser.peek_token_ref(),
        );
    }
    Ok(PipelineStatement::Alter { name, operations })
}

fn parse_alter_pipeline_operation(
    parser: &mut Parser,
) -> Result<Option<AlterPipelineOperation>, ParserError> {
    let operation = if parser.parse_keyword(Keyword::SET) {
        AlterPipelineOperation::Set(parse_pipeline_setting(parser)?)
    } else if parser.parse_keyword(Keyword::DROP) {
        if parser.parse_keyword(Keyword::FILE) {
            AlterPipelineOperation::DropFile(parser.parse_literal_string()?)
        } else if parser.parse_keyword(Keyword::PARTITION) {
            AlterPipelineOperation::DropPartition(parser.parse_literal_string()?)
        } else {
            parser.expect_keyword_is(Keyword::ORPHAN)?;
            if parser.parse_keyword(Keyword::FILES) {
                AlterPipelineOperation::DropOrphanFiles
            } else {
                parser.expect_keyword_is(Keyword::PARTITIONS)?;
                AlterPipelineOperation::DropOrphanPartitions
            }
        }
    } else if let Some(enable) = parse_out_of_order(parser)? {
        AlterPipelineOperation::OutOfOrderOptimization(enable)
    } else if parser
        .peek_one_of_keywords(&[Keyword::FIELDS, Keyword::COLUMNS, Keyword::LINES])
        .is_some()
    {
        AlterPipelineOperation::CsvOptions(parse_csv_options(parser)?)
    } else {
        return Ok(None);
    };
    Ok(Some(operation))
}

/// Parses a string literal, or a hex literal such as `0x09` that stands for its bytes.
fn parse_string_or_hex(parser: &mut Parser) -> Result<String, ParserError> {
    let Token::HexStringLiteral(hex) = &parser.peek_token_ref().token else {
        return parser.parse_literal_string();
    };
    let bytes: Option<Vec<u8>> = (hex.len() % 2 == 0)
        .then(|| {
            (0..hex.len())
                .step_by(2)
                .map(|i| {
                    hex.get(i..i + 2)
                        .and_then(|b| u8::from_str_radix(b, 16).ok())
                })
                .collect()
        })
        .flatten();
    match bytes.and_then(|bytes| String::from_utf8(bytes).ok()) {
        Some(string) => {
            parser.advance_token();
            Ok(string)
        }
        None => parser.expected_ref("a hex literal holding UTF-8 text", parser.peek_token_ref()),
    }
}

fn parse_pipeline_setting(parser: &mut Parser) -> Result<PipelineSetting, ParserError> {
    if parser.parse_keyword(Keyword::OFFSETS) {
        return if parser.parse_keyword(Keyword::EARLIEST) {
            Ok(PipelineSetting::OffsetsEarliest)
        } else if parser.parse_keyword(Keyword::LATEST) {
            Ok(PipelineSetting::OffsetsLatest)
        } else {
            Ok(PipelineSetting::Offsets(parser.parse_literal_string()?))
        };
    }
    if parser.parse_keyword(Keyword::CONFIG) {
        return Ok(PipelineSetting::Config(parser.parse_literal_string()?));
    }
    if parser.parse_keyword(Keyword::CREDENTIALS) {
        return Ok(PipelineSetting::Credentials(parser.parse_literal_string()?));
    }
    match parse_pipeline_option(parser)? {
        Some(option) => Ok(PipelineSetting::Option(option)),
        None => parser.expected_ref("a pipeline setting after SET", parser.peek_token_ref()),
    }
}

fn parse_out_of_order(parser: &mut Parser) -> Result<Option<bool>, ParserError> {
    let enable = if parser.parse_keyword(Keyword::ENABLE) {
        true
    } else if parser.parse_keyword(Keyword::DISABLE) {
        false
    } else {
        return Ok(None);
    };
    parser.expect_keywords(&[Keyword::OUT_OF_ORDER, Keyword::OPTIMIZATION])?;
    Ok(Some(enable))
}

/// Parses one pipeline option, if the next tokens start one.
fn parse_pipeline_option(parser: &mut Parser) -> Result<Option<PipelineOption>, ParserError> {
    if parser.parse_keyword(Keyword::BATCH_INTERVAL) {
        return Ok(Some(PipelineOption::BatchInterval(
            parser.parse_literal_uint()?,
        )));
    }
    if parser.parse_keyword(Keyword::MAX_PARTITIONS_PER_BATCH) {
        return Ok(Some(PipelineOption::MaxPartitionsPerBatch(
            parser.parse_literal_uint()?,
        )));
    }
    if parser.parse_keyword(Keyword::MAX_RETRIES_PER_BATCH_PARTITION) {
        return Ok(Some(PipelineOption::MaxRetriesPerBatchPartition(
            parser.parse_literal_uint()?,
        )));
    }
    if parser.parse_keyword(Keyword::MAX_OFFSETS_PER_BATCH_PARTITION) {
        return Ok(Some(PipelineOption::MaxOffsetsPerBatchPartition(
            parser.parse_literal_uint()?,
        )));
    }
    if parser.parse_keywords(&[Keyword::RESOURCE, Keyword::POOL]) {
        return Ok(Some(PipelineOption::ResourcePool(
            parser.parse_identifier()?,
        )));
    }
    if parser.parse_keywords(&[Keyword::WITH, Keyword::TRANSFORM]) {
        parser.expect_token(&Token::LParen)?;
        let args = parser.parse_comma_separated(Parser::parse_literal_string)?;
        parser.expect_token(&Token::RParen)?;
        return Ok(Some(PipelineOption::WithTransform(args)));
    }
    Ok(parse_out_of_order(parser)?.map(PipelineOption::OutOfOrderOptimization))
}

fn parse_optional_pipeline_option(
    parser: &mut Parser,
    pipeline: bool,
) -> Result<Option<PipelineOption>, ParserError> {
    if pipeline {
        parse_pipeline_option(parser)
    } else {
        Ok(None)
    }
}

fn parse_load_data_source(parser: &mut Parser) -> Result<LoadDataSource, ParserError> {
    let local = parser.parse_keyword(Keyword::LOCAL);
    if local || parser.peek_keyword(Keyword::INFILE) {
        parser.expect_keyword_is(Keyword::INFILE)?;
        return Ok(LoadDataSource::Infile {
            local,
            path: parser.parse_literal_string()?,
        });
    }
    if parser.parse_keyword(Keyword::LINK) {
        return Ok(LoadDataSource::Link {
            name: parser.parse_identifier()?,
            location: parser.parse_literal_string()?,
        });
    }
    let kind = match parser.expect_one_of_keywords(&[
        Keyword::S3,
        Keyword::GCS,
        Keyword::AZURE,
        Keyword::HDFS,
        Keyword::KAFKA,
        Keyword::FS,
    ])? {
        Keyword::S3 => LoadDataSourceKind::S3,
        Keyword::GCS => LoadDataSourceKind::Gcs,
        Keyword::AZURE => LoadDataSourceKind::Azure,
        Keyword::HDFS => LoadDataSourceKind::Hdfs,
        Keyword::KAFKA => LoadDataSourceKind::Kafka,
        _ => LoadDataSourceKind::Fs,
    };
    let location = parser.parse_literal_string()?;
    let mut config = None;
    let mut credentials = None;
    loop {
        if config.is_none() && parser.parse_keyword(Keyword::CONFIG) {
            config = Some(parser.parse_literal_string()?);
        } else if credentials.is_none() && parser.parse_keyword(Keyword::CREDENTIALS) {
            credentials = Some(parser.parse_literal_string()?);
        } else {
            break;
        }
    }
    Ok(LoadDataSource::Cloud {
        kind,
        location,
        config,
        credentials,
    })
}

/// Parses what follows the `INTO` that ends a query. A target keyword is a variable
/// name unless a string (or, after `LINK`, a name and a string) follows it.
pub(crate) fn parse_query_into(parser: &mut Parser) -> Result<QueryInto, ParserError> {
    if parser.parse_keyword(Keyword::OUTFILE) {
        return Ok(QueryInto::Outfile {
            path: parser.parse_literal_string()?,
            options: parse_csv_options(parser)?,
        });
    }
    let string_at = |n: usize| {
        matches!(
            parser.peek_nth_token_ref(n).token,
            Token::SingleQuotedString(_)
        )
    };
    let export = match keyword_at(parser, 0) {
        Keyword::LINK => string_at(2),
        Keyword::S3
        | Keyword::GCS
        | Keyword::AZURE
        | Keyword::HDFS
        | Keyword::KAFKA
        | Keyword::FS => string_at(1),
        _ => false,
    };
    if !export {
        return Ok(QueryInto::Variables(
            parser.parse_comma_separated(Parser::parse_expr)?,
        ));
    }
    let target = parse_load_data_source(parser)?;
    let options = parse_csv_options(parser)?;
    let parquet = parser.parse_keywords(&[Keyword::FORMAT, Keyword::PARQUET]);
    let compression = if parser.parse_keywords(&[Keyword::WITH, Keyword::COMPRESSION]) {
        Some(parser.parse_keyword(Keyword::GZIP))
    } else {
        None
    };
    Ok(QueryInto::Export {
        target,
        options,
        parquet,
        compression,
    })
}

fn parse_error_mode(parser: &mut Parser) -> Result<Option<LoadDataErrorMode>, ParserError> {
    if parser.parse_keyword(Keyword::REPLACE) {
        return Ok(Some(LoadDataErrorMode::Replace));
    }
    if parser.parse_keyword(Keyword::IGNORE) {
        return Ok(Some(LoadDataErrorMode::Ignore));
    }
    if !parser.parse_keyword(Keyword::SKIP) {
        return Ok(None);
    }
    let kind = if parser.parse_keyword(Keyword::ALL) {
        SkipErrorKind::All
    } else if parser.parse_keyword(Keyword::CONSTRAINT) {
        SkipErrorKind::Constraint
    } else if parser.parse_keywords(&[Keyword::DUPLICATE, Keyword::KEY]) {
        SkipErrorKind::DuplicateKey
    } else {
        parser.expect_keyword_is(Keyword::PARSER)?;
        SkipErrorKind::Parser
    };
    parser.expect_keyword_is(Keyword::ERRORS)?;
    Ok(Some(LoadDataErrorMode::Skip(kind)))
}

fn parse_load_data_path(parser: &mut Parser) -> Result<LoadDataPath, ParserError> {
    let percent = parser.consume_token(&Token::Mod);
    let mut keys = Vec::new();
    if percent {
        while parser.consume_token(&Token::DoubleColon) {
            keys.push(parser.parse_identifier()?);
        }
    } else {
        keys.push(parser.parse_identifier()?);
        while parser.consume_token(&Token::DoubleColon) {
            keys.push(parser.parse_identifier()?);
        }
    }
    Ok(LoadDataPath { percent, keys })
}

fn parse_load_data_column(parser: &mut Parser) -> Result<LoadDataColumn, ParserError> {
    let target = parser.parse_identifier()?;
    if !parser.consume_token(&Token::Lt) {
        return Ok(LoadDataColumn {
            target,
            source: None,
            default: None,
        });
    }
    parser.expect_token(&Token::Minus)?;
    let source = Some(parse_load_data_path(parser)?);
    let default = if parser.parse_keyword(Keyword::DEFAULT) {
        Some(parser.parse_expr()?)
    } else {
        None
    };
    Ok(LoadDataColumn {
        target,
        source,
        default,
    })
}

fn parse_load_data_columns(parser: &mut Parser) -> Result<Vec<LoadDataColumn>, ParserError> {
    parser.expect_token(&Token::LParen)?;
    let columns = parser.parse_comma_separated(parse_load_data_column)?;
    parser.expect_token(&Token::RParen)?;
    Ok(columns)
}

fn parse_csv_options(parser: &mut Parser) -> Result<LoadDataCsvOptions, ParserError> {
    let mut options = LoadDataCsvOptions::default();
    if let Some(keyword) = parser.parse_one_of_keywords(&[Keyword::FIELDS, Keyword::COLUMNS]) {
        let mut fields = LoadDataFields {
            columns_keyword: keyword == Keyword::COLUMNS,
            terminated_by: None,
            optionally_enclosed: false,
            enclosed_by: None,
            escaped_by: None,
        };
        loop {
            if fields.terminated_by.is_none()
                && parser.parse_keywords(&[Keyword::TERMINATED, Keyword::BY])
            {
                fields.terminated_by = Some(parse_string_or_hex(parser)?);
            } else if fields.enclosed_by.is_none()
                && (parser.peek_keyword(Keyword::OPTIONALLY)
                    || parser.peek_keyword(Keyword::ENCLOSED))
            {
                fields.optionally_enclosed = parser.parse_keyword(Keyword::OPTIONALLY);
                parser.expect_keywords(&[Keyword::ENCLOSED, Keyword::BY])?;
                fields.enclosed_by = Some(parse_string_or_hex(parser)?);
            } else if fields.escaped_by.is_none()
                && parser.parse_keywords(&[Keyword::ESCAPED, Keyword::BY])
            {
                fields.escaped_by = Some(parse_string_or_hex(parser)?);
            } else {
                break;
            }
        }
        options.fields = Some(fields);
    }
    if parser.parse_keyword(Keyword::LINES) {
        let mut lines = LoadDataLines {
            starting_by: None,
            terminated_by: None,
        };
        loop {
            if lines.starting_by.is_none()
                && parser.parse_keywords(&[Keyword::STARTING, Keyword::BY])
            {
                lines.starting_by = Some(parse_string_or_hex(parser)?);
            } else if lines.terminated_by.is_none()
                && parser.parse_keywords(&[Keyword::TERMINATED, Keyword::BY])
            {
                lines.terminated_by = Some(parse_string_or_hex(parser)?);
            } else {
                break;
            }
        }
        options.lines = Some(lines);
    }
    options.trailing_nullcols = parser.parse_keywords(&[Keyword::TRAILING, Keyword::NULLCOLS]);
    if parser.parse_keywords(&[Keyword::NULL, Keyword::DEFINED, Keyword::BY]) {
        options.null_defined_by = Some(NullDefinedBy {
            value: parse_string_or_hex(parser)?,
            optionally_enclosed: parser.parse_keywords(&[Keyword::OPTIONALLY, Keyword::ENCLOSED]),
        });
    }
    if parser.peek_keyword(Keyword::IGNORE)
        && matches!(&parser.peek_nth_token_ref(1).token, Token::Number(_, _))
    {
        parser.expect_keyword_is(Keyword::IGNORE)?;
        let n = parser.parse_literal_uint()?;
        parser.expect_keyword_is(Keyword::LINES)?;
        options.ignore_lines = Some(n);
    }
    Ok(options)
}

fn parse_load_data(
    parser: &mut Parser,
    pipeline: bool,
) -> Result<SingleStoreLoadData, ParserError> {
    let source = parse_load_data_source(parser)?;
    let mut compression = None;
    let mut pipeline_options = Vec::new();
    let mut error_mode = None;
    let mut stop_on_error = None;
    loop {
        if compression.is_none() && parser.parse_keyword(Keyword::COMPRESSION) {
            compression = Some(
                match parser.expect_one_of_keywords(&[
                    Keyword::AUTO,
                    Keyword::NONE,
                    Keyword::LZ4,
                    Keyword::GZIP,
                ])? {
                    Keyword::AUTO => LoadDataCompression::Auto,
                    Keyword::NONE => LoadDataCompression::None,
                    Keyword::LZ4 => LoadDataCompression::Lz4,
                    _ => LoadDataCompression::Gzip,
                },
            );
        } else if pipeline
            && stop_on_error.is_none()
            && parser.parse_keyword(Keyword::STOP_ON_ERROR)
        {
            stop_on_error =
                Some(parser.expect_one_of_keywords(&[Keyword::ON, Keyword::OFF])? == Keyword::ON);
        } else if error_mode.is_none() {
            match parse_error_mode(parser)? {
                Some(mode) => error_mode = Some(mode),
                None => match parse_optional_pipeline_option(parser, pipeline)? {
                    Some(option) => pipeline_options.push(option),
                    None => break,
                },
            }
        } else {
            match parse_optional_pipeline_option(parser, pipeline)? {
                Some(option) => pipeline_options.push(option),
                None => break,
            }
        }
    }

    parser.expect_keyword_is(Keyword::INTO)?;
    let target = if parser.parse_keyword(Keyword::TABLE) {
        LoadDataTarget::Table(parser.parse_object_name(false)?)
    } else if pipeline && parser.parse_keyword(Keyword::PROCEDURE) {
        LoadDataTarget::Procedure(parser.parse_object_name(false)?)
    } else {
        return parser.expected_ref("TABLE after INTO", parser.peek_token_ref());
    };

    let character_set = if parser.parse_keywords(&[Keyword::CHARACTER, Keyword::SET]) {
        Some(parser.parse_identifier()?)
    } else {
        None
    };

    let mut columns = Vec::new();
    let mut columns_before_format = false;
    if parser.peek_token_ref().token == Token::LParen {
        columns = parse_load_data_columns(parser)?;
        columns_before_format = parser.peek_keyword(Keyword::FORMAT);
    }

    let mut kafka_key = Vec::new();
    let format_csv = parser.parse_keywords(&[Keyword::FORMAT, Keyword::CSV]);
    let format = if !format_csv && parser.parse_keyword(Keyword::FORMAT) {
        let format = match parser.expect_one_of_keywords(&[
            Keyword::JSON,
            Keyword::BSON,
            Keyword::AVRO,
            Keyword::PARQUET,
            Keyword::ICEBERG,
        ])? {
            Keyword::JSON => LoadDataFormat::Json { bson: false },
            Keyword::BSON => LoadDataFormat::Json { bson: true },
            Keyword::AVRO => LoadDataFormat::Avro {
                schema_registry: if parser.parse_keywords(&[Keyword::SCHEMA, Keyword::REGISTRY]) {
                    Some(parser.parse_literal_string()?)
                } else {
                    None
                },
                schema: None,
            },
            Keyword::PARQUET => LoadDataFormat::Parquet { timezone: None },
            _ => LoadDataFormat::Iceberg,
        };
        if columns.is_empty() && parser.peek_token_ref().token == Token::LParen {
            columns = parse_load_data_columns(parser)?;
        }
        if parser.parse_keywords(&[Keyword::KAFKA, Keyword::KEY]) {
            kafka_key = parse_load_data_columns(parser)?;
        }
        match format {
            LoadDataFormat::Parquet { .. } if parser.parse_keyword(Keyword::TIMEZONE) => {
                LoadDataFormat::Parquet {
                    timezone: Some(parser.parse_literal_string()?),
                }
            }
            other => other,
        }
    } else {
        let mut options = parse_csv_options(parser)?;
        options.format_keyword = format_csv;
        if columns.is_empty() && parser.peek_token_ref().token == Token::LParen {
            columns = parse_load_data_columns(parser)?;
        }
        LoadDataFormat::Csv(options)
    };

    let set = if parser.parse_keyword(Keyword::SET) {
        parser.parse_comma_separated(Parser::parse_assignment)?
    } else {
        Vec::<Assignment>::new()
    };
    let selection = if parser.parse_keyword(Keyword::WHERE) {
        Some(parser.parse_expr()?)
    } else {
        None
    };
    let on_duplicate =
        if pipeline && parser.parse_keywords(&[Keyword::ON, Keyword::DUPLICATE, Keyword::KEY]) {
            Some(
                if parser.parse_keywords(&[Keyword::DELETE, Keyword::WHEN]) {
                    let when = parser.parse_expr()?;
                    parser.expect_keywords(&[Keyword::ELSE, Keyword::UPDATE])?;
                    OnInsert::DuplicateKeyDelete {
                        when,
                        else_update: parser.parse_comma_separated(Parser::parse_assignment)?,
                    }
                } else {
                    parser.expect_keyword_is(Keyword::UPDATE)?;
                    OnInsert::DuplicateKeyUpdate(
                        parser.parse_comma_separated(Parser::parse_assignment)?,
                    )
                },
            )
        } else {
            None
        };
    let max_errors = if parser.parse_keyword(Keyword::MAX_ERRORS) {
        Some(parser.parse_literal_uint()?)
    } else {
        None
    };
    let errors_handle = if parser.parse_keywords(&[Keyword::ERRORS, Keyword::HANDLE]) {
        Some(parser.parse_literal_string()?)
    } else {
        None
    };
    let format = match format {
        LoadDataFormat::Avro {
            schema_registry, ..
        } if parser.parse_keyword(Keyword::SCHEMA) => LoadDataFormat::Avro {
            schema_registry,
            schema: Some(parser.parse_literal_string()?),
        },
        other => other,
    };

    Ok(SingleStoreLoadData {
        source,
        compression,
        pipeline_options,
        error_mode,
        stop_on_error,
        target,
        character_set,
        format,
        columns,
        columns_before_format,
        kafka_key,
        set,
        selection,
        on_duplicate,
        max_errors,
        errors_handle,
    })
}

use crate::ast::{
    AccessExpr, AggregateSerialization, ConditionalBranch, CreateRoutine, CreateRoutineAggregate,
    DeclarationDefault, EchoStatement, ExceptionHandler, Ident, ObjectName,
    ProceduralAssignmentOperator, ProceduralBlock, ProceduralLoop, ProceduralLoopKind,
    ProceduralStatement, ProceduralValue, RoutineBody, RoutineField, RoutineKind, RoutineParam,
    RoutineStatement, RoutineType, RoutineTypeKind, Subscript, Value, VariableDeclaration,
    VariableDefault,
};
use crate::tokenizer::TokenWithSpan;
#[cfg(not(feature = "std"))]
use alloc::{boxed::Box, vec};

/// Recognises the procedural SQL statements without consuming anything, then parses them.
fn parse_routine_statement(parser: &mut Parser) -> Option<Result<Statement, ParserError>> {
    let statement = match keyword_at(parser, 0) {
        Keyword::CREATE => {
            let mut i = 1;
            if keyword_at(parser, i) == Keyword::OR && keyword_at(parser, i + 1) == Keyword::REPLACE
            {
                i += 2;
            }
            while matches!(
                keyword_at(parser, i),
                Keyword::TEMPORARY | Keyword::EXTERNAL
            ) {
                i += 1;
            }
            match keyword_at(parser, i) {
                Keyword::PROCEDURE | Keyword::FUNCTION if has_routine_body(parser, i + 1) => {
                    parse_create_routine(parser).map(RoutineStatement::Create)
                }
                Keyword::AGGREGATE => {
                    parse_create_aggregate(parser).map(RoutineStatement::CreateAggregate)
                }
                _ => return None,
            }
        }
        Keyword::DROP if keyword_at(parser, 1) == Keyword::AGGREGATE => {
            parser.advance_token();
            parser.advance_token();
            let if_exists = parser.parse_keywords(&[Keyword::IF, Keyword::EXISTS]);
            parser
                .parse_object_name(false)
                .map(|name| RoutineStatement::DropAggregate { name, if_exists })
        }
        Keyword::DO if matches!(keyword_at(parser, 1), Keyword::DECLARE | Keyword::BEGIN) => {
            parser.advance_token();
            parse_block(parser, None).map(RoutineStatement::Do)
        }
        Keyword::ECHO => parse_echo(parser).map(RoutineStatement::Echo),
        _ => return None,
    };
    Some(statement.map(Statement::Routine))
}

/// Looks ahead from the routine name for `(<params>) ... AS {DECLARE | BEGIN | RETURN | REMOTE}`,
/// which tells a procedural SQL definition from the forms other dialects share.
fn has_routine_body(parser: &Parser, name_at: usize) -> bool {
    let mut n = name_at;
    let mut depth = 0usize;
    let mut seen_params = false;
    loop {
        let token = &parser.peek_nth_token_ref(n).token;
        match token {
            Token::EOF | Token::SemiColon => return false,
            Token::LParen => depth += 1,
            Token::RParen => {
                depth = depth.saturating_sub(1);
                seen_params = true;
            }
            Token::Word(w) if depth == 0 && seen_params => match w.keyword {
                Keyword::AS => {
                    return matches!(
                        keyword_at(parser, n + 1),
                        Keyword::DECLARE | Keyword::BEGIN | Keyword::RETURN | Keyword::REMOTE
                    )
                }
                // `AUTHORIZE AS <who>` precedes the `AS` of the body.
                Keyword::AUTHORIZE => n += 2,
                Keyword::LANGUAGE | Keyword::BEGIN => return false,
                _ => {}
            },
            _ => {}
        }
        n += 1;
    }
}

fn parse_create_routine(parser: &mut Parser) -> Result<CreateRoutine, ParserError> {
    parser.expect_keyword_is(Keyword::CREATE)?;
    let or_replace = parser.parse_keywords(&[Keyword::OR, Keyword::REPLACE]);
    let mut temporary = false;
    let mut external = false;
    loop {
        if !temporary && parser.parse_keyword(Keyword::TEMPORARY) {
            temporary = true;
        } else if !external && parser.parse_keyword(Keyword::EXTERNAL) {
            external = true;
        } else {
            break;
        }
    }
    let kind = if parser.parse_keyword(Keyword::PROCEDURE) {
        RoutineKind::Procedure
    } else {
        parser.expect_keyword_is(Keyword::FUNCTION)?;
        RoutineKind::Function
    };
    let name = parser.parse_object_name(false)?;
    parser.expect_token(&Token::LParen)?;
    let params = parser.parse_comma_separated0(parse_routine_param, Token::RParen)?;
    parser.expect_token(&Token::RParen)?;
    let returns = if parser.parse_keyword(Keyword::RETURNS) {
        Some(parse_routine_type(parser)?)
    } else {
        None
    };
    let deterministic = parser.parse_keyword(Keyword::DETERMINISTIC);
    let authorize_as = if parser.parse_keywords(&[Keyword::AUTHORIZE, Keyword::AS]) {
        Some(parser.parse_identifier()?)
    } else {
        None
    };
    let definer = if parser.parse_keyword(Keyword::DEFINER) {
        parser.expect_token(&Token::Eq)?;
        Some(parser.parse_grantee_name()?)
    } else {
        None
    };
    parser.expect_keyword_is(Keyword::AS)?;
    let body = if parser.parse_keyword(Keyword::RETURN) {
        RoutineBody::Return(parser.parse_query()?)
    } else if parser.parse_keywords(&[Keyword::REMOTE, Keyword::SERVICE]) {
        let url = parser.parse_value()?;
        if !matches!(url.value, Value::SingleQuotedString(_)) {
            return parser.expected_ref(
                "a string literal after REMOTE SERVICE",
                parser.peek_token_ref(),
            );
        }
        parser.expect_keyword_is(Keyword::FORMAT)?;
        RoutineBody::RemoteService {
            url,
            format: parser.parse_identifier()?,
        }
    } else {
        RoutineBody::Block(parse_block(parser, None)?)
    };
    Ok(CreateRoutine {
        or_replace,
        temporary,
        external,
        kind,
        name,
        params,
        returns,
        deterministic,
        authorize_as,
        definer,
        body,
    })
}

fn parse_routine_param(parser: &mut Parser) -> Result<RoutineParam, ParserError> {
    let name = parser.parse_identifier()?;
    let data_type = parse_routine_type(parser)?;
    let default = if parser.parse_keyword(Keyword::DEFAULT) {
        Some(parser.parse_expr()?)
    } else {
        None
    };
    Ok(RoutineParam {
        name,
        data_type,
        default,
    })
}

fn parse_routine_fields(parser: &mut Parser) -> Result<Vec<RoutineField>, ParserError> {
    parser.expect_token(&Token::LParen)?;
    let fields = parser.parse_comma_separated(|parser| {
        Ok(RoutineField {
            name: parser.parse_identifier()?,
            data_type: parse_routine_type(parser)?,
        })
    })?;
    parser.expect_token(&Token::RParen)?;
    Ok(fields)
}

fn parse_routine_type(parser: &mut Parser) -> Result<RoutineType, ParserError> {
    let followed_by_paren = parser.peek_nth_token_ref(1).token == Token::LParen;
    let kind = match keyword_at(parser, 0) {
        Keyword::ARRAY if followed_by_paren => {
            parser.advance_token();
            parser.expect_token(&Token::LParen)?;
            let element = parse_routine_type(parser)?;
            parser.expect_token(&Token::RParen)?;
            RoutineTypeKind::Array(Box::new(element))
        }
        Keyword::RECORD if followed_by_paren => {
            parser.advance_token();
            RoutineTypeKind::Record(parse_routine_fields(parser)?)
        }
        Keyword::QUERY if followed_by_paren => {
            parser.advance_token();
            RoutineTypeKind::Query(parse_routine_fields(parser)?)
        }
        Keyword::TABLE => {
            parser.advance_token();
            RoutineTypeKind::Table(if followed_by_paren {
                Some(parse_routine_fields(parser)?)
            } else {
                None
            })
        }
        _ => {
            return Ok(RoutineType {
                kind: RoutineTypeKind::Scalar(parser.parse_data_type_with_attributes()?),
                nullable: None,
            })
        }
    };
    let nullable = if parser.parse_keywords(&[Keyword::NOT, Keyword::NULL]) {
        Some(false)
    } else if parser.parse_keyword(Keyword::NULL) {
        Some(true)
    } else {
        None
    };
    Ok(RoutineType { kind, nullable })
}

fn parse_procedural_value(parser: &mut Parser) -> Result<ProceduralValue, ParserError> {
    if matches!(keyword_at(parser, 0), Keyword::SELECT | Keyword::WITH) {
        Ok(ProceduralValue::Query(parser.parse_query()?))
    } else {
        Ok(ProceduralValue::Expr(parser.parse_expr()?))
    }
}

/// Parses the label repeated after `END` or `END LOOP`, which must name the block it closes.
fn parse_end_label(parser: &mut Parser, label: &Option<Ident>) -> Result<bool, ParserError> {
    match (label, &parser.peek_token_ref().token) {
        (Some(label), Token::Word(w)) if w.value == label.value => {
            parser.advance_token();
            Ok(true)
        }
        (_, Token::Word(_)) => {
            parser.expected_ref("the label of this block", parser.peek_token_ref())
        }
        _ => Ok(false),
    }
}

/// Parses `[DECLARE ...] BEGIN ... [EXCEPTION ...] END [<label>]`.
fn parse_block(parser: &mut Parser, label: Option<Ident>) -> Result<ProceduralBlock, ParserError> {
    let mut declarations = Vec::new();
    if parser.parse_keyword(Keyword::DECLARE) {
        while !parser.peek_keyword(Keyword::BEGIN) {
            if parser.parse_keyword(Keyword::DECLARE) {
                continue;
            }
            let name = parser.parse_identifier()?;
            let data_type = parse_routine_type(parser)?;
            let keyword = if parser.consume_token(&Token::Eq) {
                Some(DeclarationDefault::Eq)
            } else if parser.consume_token(&Token::Assignment) {
                Some(DeclarationDefault::ColonEq)
            } else if parser.parse_keyword(Keyword::DEFAULT) {
                Some(DeclarationDefault::Default)
            } else {
                None
            };
            let default = match keyword {
                Some(keyword) => Some(VariableDefault {
                    keyword,
                    value: parse_procedural_value(parser)?,
                }),
                None => None,
            };
            parser.expect_token(&Token::SemiColon)?;
            declarations.push(VariableDeclaration {
                name,
                data_type,
                default,
            });
        }
    }
    parser.expect_keyword_is(Keyword::BEGIN)?;
    let statements = parse_statements(parser, &[Keyword::EXCEPTION, Keyword::END])?;
    let mut exception_handlers = Vec::new();
    if parser.parse_keyword(Keyword::EXCEPTION) {
        while parser.parse_keyword(Keyword::WHEN) {
            let mut conditions = vec![parser.parse_identifier()?];
            while parser.parse_keyword(Keyword::OR) {
                conditions.push(parser.parse_identifier()?);
            }
            parser.expect_keyword_is(Keyword::THEN)?;
            exception_handlers.push(ExceptionHandler {
                conditions,
                statements: parse_statements(parser, &[Keyword::WHEN, Keyword::END])?,
            });
        }
        if exception_handlers.is_empty() {
            return parser.expected_ref("WHEN after EXCEPTION", parser.peek_token_ref());
        }
    }
    parser.expect_keyword_is(Keyword::END)?;
    let end_label = parse_end_label(parser, &label)?;
    Ok(ProceduralBlock {
        label,
        end_label,
        declarations,
        statements,
        exception_handlers,
    })
}

/// Parses `<statement>;` repeatedly, up to one of the keywords that end the list.
fn parse_statements(
    parser: &mut Parser,
    terminators: &[Keyword],
) -> Result<Vec<ProceduralStatement>, ParserError> {
    let mut statements = Vec::new();
    while parser.peek_one_of_keywords(terminators).is_none() {
        statements.push(parse_procedural_statement(parser)?);
        parser.expect_token(&Token::SemiColon)?;
    }
    Ok(statements)
}

fn parse_procedural_statement(parser: &mut Parser) -> Result<ProceduralStatement, ParserError> {
    if let Some((target, operator)) = maybe_parse_assignment_target(parser)? {
        return Ok(ProceduralStatement::Assignment {
            target,
            operator,
            value: parse_procedural_value(parser)?,
        });
    }
    if parser.consume_token(&Token::ShiftLeft) {
        let label = Some(parser.parse_identifier()?);
        parser.expect_token(&Token::ShiftRight)?;
        return match keyword_at(parser, 0) {
            Keyword::DECLARE | Keyword::BEGIN => {
                Ok(ProceduralStatement::Block(parse_block(parser, label)?))
            }
            Keyword::LOOP | Keyword::WHILE | Keyword::FOR => parse_loop(parser, label),
            _ => parser.expected_ref(
                "LOOP, WHILE, FOR, DECLARE or BEGIN after a label",
                parser.peek_token_ref(),
            ),
        };
    }
    match keyword_at(parser, 0) {
        Keyword::DECLARE | Keyword::BEGIN => {
            Ok(ProceduralStatement::Block(parse_block(parser, None)?))
        }
        Keyword::IF => parse_if(parser),
        Keyword::CASE => parse_case(parser),
        Keyword::LOOP | Keyword::WHILE | Keyword::FOR => parse_loop(parser, None),
        keyword @ (Keyword::EXIT | Keyword::CONTINUE) => {
            parser.advance_token();
            let label = match &parser.peek_token_ref().token {
                Token::Word(w) if w.keyword != Keyword::WHEN => Some(parser.parse_identifier()?),
                _ => None,
            };
            let when = if parser.parse_keyword(Keyword::WHEN) {
                Some(parser.parse_expr()?)
            } else {
                None
            };
            Ok(if keyword == Keyword::EXIT {
                ProceduralStatement::Exit { label, when }
            } else {
                ProceduralStatement::Continue { label, when }
            })
        }
        Keyword::ECHO => Ok(ProceduralStatement::Echo(parse_echo(parser)?)),
        _ => Ok(ProceduralStatement::Sql(Box::new(
            parser.parse_statement()?,
        ))),
    }
}

/// Parses `<variable>[.<field>][[<index>]]... <assignment operator>` if the next
/// tokens are the start of an assignment.
fn maybe_parse_assignment_target(
    parser: &mut Parser,
) -> Result<Option<(Expr, ProceduralAssignmentOperator)>, ParserError> {
    if !matches!(parser.peek_token_ref().token, Token::Word(_)) {
        return Ok(None);
    }
    let next_is_eq = parser.peek_nth_token_ref(2).token == Token::Eq;
    match &parser.peek_nth_token_ref(1).token {
        Token::Eq | Token::Assignment | Token::Period | Token::LBracket => {}
        Token::Plus | Token::Minus | Token::Mul | Token::Div | Token::Mod if next_is_eq => {}
        _ => return Ok(None),
    }
    parser.maybe_parse(|parser| {
        let mut path = vec![parser.parse_identifier()?];
        let mut access_chain = Vec::new();
        loop {
            if parser.consume_token(&Token::LBracket) {
                let index = parser.parse_expr()?;
                parser.expect_token(&Token::RBracket)?;
                access_chain.push(AccessExpr::Subscript(Subscript::Index { index }));
            } else if parser.consume_token(&Token::Period) {
                let field = parser.parse_identifier()?;
                if access_chain.is_empty() {
                    path.push(field);
                } else {
                    access_chain.push(AccessExpr::Dot(Expr::Identifier(field)));
                }
            } else {
                break;
            }
        }
        let root = match path.len() {
            1 => Expr::Identifier(path.remove(0)),
            _ => Expr::CompoundIdentifier(path),
        };
        let target = if access_chain.is_empty() {
            root
        } else {
            Expr::CompoundFieldAccess {
                root: Box::new(root),
                access_chain,
            }
        };
        let token = parser.next_token();
        let operator = match token.token {
            Token::Eq => return Ok((target, ProceduralAssignmentOperator::Eq)),
            Token::Assignment => return Ok((target, ProceduralAssignmentOperator::ColonEq)),
            Token::Plus => ProceduralAssignmentOperator::PlusEq,
            Token::Minus => ProceduralAssignmentOperator::MinusEq,
            Token::Mul => ProceduralAssignmentOperator::MulEq,
            Token::Div => ProceduralAssignmentOperator::DivEq,
            Token::Mod => ProceduralAssignmentOperator::ModEq,
            _ => return parser.expected("an assignment operator", token),
        };
        // `x + = 1` is no assignment: the two characters must touch.
        if parser.peek_token_no_skip().token != Token::Eq {
            return parser.expected("an assignment operator", token);
        }
        parser.expect_token(&Token::Eq)?;
        Ok((target, operator))
    })
}

fn parse_if(parser: &mut Parser) -> Result<ProceduralStatement, ParserError> {
    const ENDS: [Keyword; 4] = [Keyword::ELSIF, Keyword::ELSEIF, Keyword::ELSE, Keyword::END];
    parser.expect_keyword_is(Keyword::IF)?;
    let mut branches = Vec::new();
    let mut elseif_keyword = false;
    loop {
        let condition = parser.parse_expr()?;
        parser.expect_keyword_is(Keyword::THEN)?;
        branches.push(ConditionalBranch {
            condition,
            statements: parse_statements(parser, &ENDS)?,
            elseif_keyword,
        });
        if parser.parse_keyword(Keyword::ELSEIF) {
            elseif_keyword = true;
        } else if parser.parse_keyword(Keyword::ELSIF) {
            elseif_keyword = false;
        } else {
            break;
        }
    }
    let else_statements = if parser.parse_keyword(Keyword::ELSE) {
        Some(parse_statements(parser, &[Keyword::END])?)
    } else {
        None
    };
    parser.expect_keywords(&[Keyword::END, Keyword::IF])?;
    Ok(ProceduralStatement::If {
        branches,
        else_statements,
    })
}

fn parse_case(parser: &mut Parser) -> Result<ProceduralStatement, ParserError> {
    parser.expect_keyword_is(Keyword::CASE)?;
    let operand = if parser.peek_keyword(Keyword::WHEN) {
        None
    } else {
        Some(parser.parse_expr()?)
    };
    let mut branches = Vec::new();
    while parser.parse_keyword(Keyword::WHEN) {
        let condition = parser.parse_expr()?;
        parser.expect_keyword_is(Keyword::THEN)?;
        branches.push(ConditionalBranch {
            condition,
            statements: parse_statements(parser, &[Keyword::WHEN, Keyword::ELSE, Keyword::END])?,
            elseif_keyword: false,
        });
    }
    if branches.is_empty() {
        return parser.expected_ref("WHEN", parser.peek_token_ref());
    }
    let else_statements = if parser.parse_keyword(Keyword::ELSE) {
        Some(parse_statements(parser, &[Keyword::END])?)
    } else {
        None
    };
    parser.expect_keywords(&[Keyword::END, Keyword::CASE])?;
    Ok(ProceduralStatement::Case {
        operand,
        branches,
        else_statements,
    })
}

fn parse_loop(
    parser: &mut Parser,
    label: Option<Ident>,
) -> Result<ProceduralStatement, ParserError> {
    let kind = if parser.parse_keyword(Keyword::WHILE) {
        ProceduralLoopKind::While(parser.parse_expr()?)
    } else if parser.parse_keyword(Keyword::FOR) {
        let variable = parser.parse_identifier()?;
        parser.expect_keyword_is(Keyword::IN)?;
        let reverse = parser.parse_keyword(Keyword::REVERSE);
        parse_for_source(parser, variable, reverse)?
    } else {
        ProceduralLoopKind::Unconditional
    };
    parser.expect_keyword_is(Keyword::LOOP)?;
    let statements = parse_statements(parser, &[Keyword::END])?;
    parser.expect_keywords(&[Keyword::END, Keyword::LOOP])?;
    let end_label = parse_end_label(parser, &label)?;
    Ok(ProceduralStatement::Loop(ProceduralLoop {
        label,
        end_label,
        kind,
        statements,
    }))
}

/// Parses what follows `FOR <variable> IN [REVERSE]`, up to `LOOP`.
///
/// The bounds of a range are parsed from their own token slices, because the
/// tokenizer reads `1..10` as the numbers `1.` and `.10`.
fn parse_for_source(
    parser: &mut Parser,
    variable: Ident,
    reverse: bool,
) -> Result<ProceduralLoopKind, ParserError> {
    let mut tokens = Vec::new();
    let mut depth = 0usize;
    loop {
        let token = parser.peek_nth_token_ref(tokens.len());
        match &token.token {
            Token::EOF => return parser.expected_ref("LOOP", token),
            Token::LParen | Token::LBracket => depth += 1,
            Token::RParen | Token::RBracket => depth = depth.saturating_sub(1),
            Token::Word(w) if depth == 0 && w.keyword == Keyword::LOOP => break,
            _ => {}
        }
        tokens.push(token.clone());
    }
    let Some((from, to)) = split_range(&tokens) else {
        return Ok(ProceduralLoopKind::ForEach {
            variable,
            source: parser.parse_expr()?,
        });
    };
    let mut from_parser = Parser::new(&SINGLESTORE).with_tokens_with_locations(from);
    let from = from_parser.parse_expr()?;
    expect_end_of_tokens(&from_parser, "..")?;
    let mut to_parser = Parser::new(&SINGLESTORE).with_tokens_with_locations(to);
    let to = to_parser.parse_expr()?;
    let by = if to_parser.parse_keyword(Keyword::BY) {
        Some(to_parser.parse_expr()?)
    } else {
        None
    };
    expect_end_of_tokens(&to_parser, "LOOP")?;
    for _ in 0..tokens.len() {
        parser.advance_token();
    }
    Ok(ProceduralLoopKind::ForRange {
        variable,
        reverse,
        from,
        to,
        by,
    })
}

const SINGLESTORE: SingleStoreDialect = SingleStoreDialect {};

fn expect_end_of_tokens(parser: &Parser, expected: &str) -> Result<(), ParserError> {
    match &parser.peek_token_ref().token {
        Token::EOF => Ok(()),
        _ => parser.expected_ref(expected, parser.peek_token_ref()),
    }
}

/// Splits the tokens of `<from> .. <to>` at the first `..` outside brackets.
fn split_range(tokens: &[TokenWithSpan]) -> Option<(Vec<TokenWithSpan>, Vec<TokenWithSpan>)> {
    let number = |token: &TokenWithSpan, text: &str| {
        TokenWithSpan::new(Token::Number(text.into(), false), token.span)
    };
    let mut depth = 0usize;
    for (i, pair) in tokens.windows(2).enumerate() {
        match &pair[0].token {
            Token::LParen | Token::LBracket => depth += 1,
            Token::RParen | Token::RBracket => depth = depth.saturating_sub(1),
            _ => {}
        }
        if depth != 0 {
            continue;
        }
        let mut from = tokens[..i].to_vec();
        let mut to = tokens[i + 2..].to_vec();
        match (&pair[0].token, &pair[1].token) {
            (Token::Period, Token::Period) => {}
            (Token::Number(a, _), Token::Number(b, _))
                if a.ends_with('.') && b.starts_with('.') =>
            {
                from.push(number(&pair[0], &a[..a.len() - 1]));
                to.insert(0, number(&pair[1], &b[1..]));
            }
            (Token::Number(a, _), Token::Period) if a.ends_with('.') => {
                from.push(number(&pair[0], &a[..a.len() - 1]));
            }
            (Token::Period, Token::Number(b, _)) if b.starts_with('.') => {
                to.insert(0, number(&pair[1], &b[1..]));
            }
            _ => continue,
        }
        return Some((from, to));
    }
    None
}

fn parse_echo(parser: &mut Parser) -> Result<EchoStatement, ParserError> {
    parser.expect_keyword_is(Keyword::ECHO)?;
    if matches!(keyword_at(parser, 0), Keyword::SELECT | Keyword::WITH)
        || parser.peek_token_ref().token == Token::LParen
    {
        return Ok(EchoStatement::Query(parser.parse_query()?));
    }
    let name = parser.parse_object_name(false)?;
    let args = if parser.consume_token(&Token::LParen) {
        let args = parser.parse_comma_separated0(Parser::parse_expr, Token::RParen)?;
        parser.expect_token(&Token::RParen)?;
        Some(args)
    } else {
        None
    };
    Ok(EchoStatement::Procedure { name, args })
}

fn parse_create_aggregate(parser: &mut Parser) -> Result<CreateRoutineAggregate, ParserError> {
    fn function_after(parser: &mut Parser, keyword: Keyword) -> Result<ObjectName, ParserError> {
        parser.expect_keywords(&[keyword, Keyword::WITH])?;
        parser.parse_object_name(false)
    }
    parser.expect_keyword_is(Keyword::CREATE)?;
    let or_replace = parser.parse_keywords(&[Keyword::OR, Keyword::REPLACE]);
    parser.expect_keyword_is(Keyword::AGGREGATE)?;
    let name = parser.parse_object_name(false)?;
    parser.expect_token(&Token::LParen)?;
    let arg_types = parser.parse_comma_separated0(parse_routine_type, Token::RParen)?;
    parser.expect_token(&Token::RParen)?;
    parser.expect_keyword_is(Keyword::RETURNS)?;
    let returns = parse_routine_type(parser)?;
    parser.expect_keywords(&[Keyword::WITH, Keyword::STATE])?;
    let state = parse_routine_type(parser)?;
    let initialize = function_after(parser, Keyword::INITIALIZE)?;
    let iterate = function_after(parser, Keyword::ITERATE)?;
    let merge = function_after(parser, Keyword::MERGE)?;
    let terminate = if parser.peek_keyword(Keyword::TERMINATE) {
        Some(function_after(parser, Keyword::TERMINATE)?)
    } else {
        None
    };
    let serialization = if parser.peek_keyword(Keyword::SERIALIZE) {
        Some(AggregateSerialization {
            serialize: function_after(parser, Keyword::SERIALIZE)?,
            deserialize: function_after(parser, Keyword::DESERIALIZE)?,
        })
    } else {
        None
    };
    Ok(CreateRoutineAggregate {
        or_replace,
        name,
        arg_types,
        returns,
        state,
        initialize,
        iterate,
        merge,
        terminate,
        serialization,
    })
}

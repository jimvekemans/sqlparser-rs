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
        AlterPipelineOperation, Assignment, ColumnOption, CreatePipeline, Expr, LoadDataColumn,
        LoadDataCompression, LoadDataCsvOptions, LoadDataErrorMode, LoadDataFields, LoadDataFormat,
        LoadDataLines, LoadDataPath, LoadDataSource, LoadDataSourceKind, LoadDataTarget,
        NullDefinedBy, OnInsert, PipelineOption, PipelineSetting, PipelineStatement,
        PipelineTarget, SingleStoreLoadData, SkipErrorKind, Statement,
    },
    dialect::{BindPlaceholderStyle, Dialect, MySqlDialect},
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
        MYSQL.parse_infix(parser, expr, precedence)
    }

    fn parse_statement(&self, parser: &mut Parser) -> Option<Result<Statement, ParserError>> {
        if let Some(statement) = parse_pipeline_or_load_data(parser) {
            return Some(statement);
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

    fn is_table_factor_alias(&self, explicit: bool, kw: &Keyword, parser: &mut Parser) -> bool {
        MYSQL.is_table_factor_alias(explicit, kw, parser)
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

    fn get_next_precedence(&self, parser: &Parser) -> Option<Result<u8, ParserError>> {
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

    /// `ON` never names a column, so that `INSERT ... SELECT 1 ON DUPLICATE KEY ...` parses.
    fn is_column_alias(&self, kw: &Keyword, parser: &mut Parser) -> bool {
        *kw != Keyword::ON && MYSQL.is_column_alias(kw, parser)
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

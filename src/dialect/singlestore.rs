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

use crate::{
    ast::{ColumnOption, Expr, Statement},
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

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

//! SQL Abstract Syntax Tree (AST) types for SingleStore `LOAD DATA` and pipelines.
//!
//! See <https://docs.singlestore.com/cloud/reference/sql-reference/data-manipulation-language-dml/load-data/>
//! and <https://docs.singlestore.com/cloud/reference/sql-reference/pipelines-commands/>.

use core::fmt;

use crate::ast::{display_comma_separated, Assignment, Expr, Ident, ObjectName, OnInsert};

#[cfg(not(feature = "std"))]
use alloc::{format, string::String, vec::Vec};

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

#[cfg(feature = "visitor")]
use sqlparser_derive::{Visit, VisitMut};

/// Renders a string literal the way the SingleStore dialect reads it back.
fn quoted(s: &str) -> String {
    let mut out = String::from("'");
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\'' => out.push_str("''"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0' => out.push_str("\\0"),
            other => out.push(other),
        }
    }
    out.push('\'');
    out
}

/// The kind of remote source of a [`LoadDataSource::Cloud`].
#[derive(Debug, Copy, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub enum LoadDataSourceKind {
    /// `S3`
    S3,
    /// `GCS`
    Gcs,
    /// `AZURE`
    Azure,
    /// `HDFS`
    Hdfs,
    /// `KAFKA`
    Kafka,
    /// `FS`
    Fs,
}

impl fmt::Display for LoadDataSourceKind {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Self::S3 => "S3",
            Self::Gcs => "GCS",
            Self::Azure => "AZURE",
            Self::Hdfs => "HDFS",
            Self::Kafka => "KAFKA",
            Self::Fs => "FS",
        })
    }
}

/// Where a `LOAD DATA` statement reads from.
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub enum LoadDataSource {
    /// `[LOCAL] INFILE '<path>'`
    Infile {
        /// Whether `LOCAL` was specified.
        local: bool,
        /// The file path.
        path: String,
    },
    /// `{S3 | GCS | AZURE | HDFS | KAFKA | FS} '<location>' [CONFIG '<json>'] [CREDENTIALS '<json>']`
    Cloud {
        /// The source type.
        kind: LoadDataSourceKind,
        /// The bucket, path or topic endpoint.
        location: String,
        /// Optional `CONFIG` JSON.
        config: Option<String>,
        /// Optional `CREDENTIALS` JSON.
        credentials: Option<String>,
    },
    /// `LINK <connection> '<path>'`
    Link {
        /// The link name.
        name: Ident,
        /// The path within the link.
        location: String,
    },
}

impl fmt::Display for LoadDataSource {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Infile { local, path } => {
                if *local {
                    write!(f, "LOCAL ")?;
                }
                write!(f, "INFILE {}", quoted(path))
            }
            Self::Cloud {
                kind,
                location,
                config,
                credentials,
            } => {
                write!(f, "{kind} {}", quoted(location))?;
                if let Some(config) = config {
                    write!(f, " CONFIG {}", quoted(config))?;
                }
                if let Some(credentials) = credentials {
                    write!(f, " CREDENTIALS {}", quoted(credentials))?;
                }
                Ok(())
            }
            Self::Link { name, location } => write!(f, "LINK {name} {}", quoted(location)),
        }
    }
}

/// `COMPRESSION { AUTO | NONE | LZ4 | GZIP }`
#[derive(Debug, Copy, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub enum LoadDataCompression {
    /// `AUTO`
    Auto,
    /// `NONE`
    None,
    /// `LZ4`
    Lz4,
    /// `GZIP`
    Gzip,
}

impl fmt::Display for LoadDataCompression {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Self::Auto => "AUTO",
            Self::None => "NONE",
            Self::Lz4 => "LZ4",
            Self::Gzip => "GZIP",
        })
    }
}

/// What `SKIP ... ERRORS` skips.
#[derive(Debug, Copy, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub enum SkipErrorKind {
    /// `SKIP ALL ERRORS`
    All,
    /// `SKIP CONSTRAINT ERRORS`
    Constraint,
    /// `SKIP DUPLICATE KEY ERRORS`
    DuplicateKey,
    /// `SKIP PARSER ERRORS`
    Parser,
}

/// How `LOAD DATA` treats rows that fail.
#[derive(Debug, Copy, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub enum LoadDataErrorMode {
    /// `REPLACE`
    Replace,
    /// `IGNORE`
    Ignore,
    /// `SKIP {ALL | CONSTRAINT | DUPLICATE KEY | PARSER} ERRORS`
    Skip(SkipErrorKind),
}

impl fmt::Display for LoadDataErrorMode {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Replace => f.write_str("REPLACE"),
            Self::Ignore => f.write_str("IGNORE"),
            Self::Skip(SkipErrorKind::All) => f.write_str("SKIP ALL ERRORS"),
            Self::Skip(SkipErrorKind::Constraint) => f.write_str("SKIP CONSTRAINT ERRORS"),
            Self::Skip(SkipErrorKind::DuplicateKey) => f.write_str("SKIP DUPLICATE KEY ERRORS"),
            Self::Skip(SkipErrorKind::Parser) => f.write_str("SKIP PARSER ERRORS"),
        }
    }
}

/// The `INTO ...` target of `LOAD DATA`.
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub enum LoadDataTarget {
    /// `INTO TABLE <table>`
    Table(ObjectName),
    /// `INTO PROCEDURE <procedure>` (pipelines only)
    Procedure(ObjectName),
}

impl fmt::Display for LoadDataTarget {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Table(name) => write!(f, "INTO TABLE {name}"),
            Self::Procedure(name) => write!(f, "INTO PROCEDURE {name}"),
        }
    }
}

/// `{FIELDS | COLUMNS} [TERMINATED BY '..'] [[OPTIONALLY] ENCLOSED BY '..'] [ESCAPED BY '..']`
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub struct LoadDataFields {
    /// Whether the keyword was `COLUMNS` (true) or `FIELDS` (false).
    pub columns_keyword: bool,
    /// `TERMINATED BY`
    pub terminated_by: Option<String>,
    /// Whether `OPTIONALLY` precedes `ENCLOSED BY`.
    pub optionally_enclosed: bool,
    /// `ENCLOSED BY`
    pub enclosed_by: Option<String>,
    /// `ESCAPED BY`
    pub escaped_by: Option<String>,
}

impl fmt::Display for LoadDataFields {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(
            f,
            "{}",
            if self.columns_keyword {
                "COLUMNS"
            } else {
                "FIELDS"
            }
        )?;
        if let Some(s) = &self.terminated_by {
            write!(f, " TERMINATED BY {}", quoted(s))?;
        }
        if let Some(s) = &self.enclosed_by {
            let optionally = if self.optionally_enclosed {
                "OPTIONALLY "
            } else {
                ""
            };
            write!(f, " {optionally}ENCLOSED BY {}", quoted(s))?;
        }
        if let Some(s) = &self.escaped_by {
            write!(f, " ESCAPED BY {}", quoted(s))?;
        }
        Ok(())
    }
}

/// `LINES [STARTING BY '..'] [TERMINATED BY '..']`
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub struct LoadDataLines {
    /// `STARTING BY`
    pub starting_by: Option<String>,
    /// `TERMINATED BY`
    pub terminated_by: Option<String>,
}

impl fmt::Display for LoadDataLines {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "LINES")?;
        if let Some(s) = &self.starting_by {
            write!(f, " STARTING BY {}", quoted(s))?;
        }
        if let Some(s) = &self.terminated_by {
            write!(f, " TERMINATED BY {}", quoted(s))?;
        }
        Ok(())
    }
}

/// `NULL DEFINED BY '<string>' [OPTIONALLY ENCLOSED]`
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub struct NullDefinedBy {
    /// The string that stands for `NULL`.
    pub value: String,
    /// Whether `OPTIONALLY ENCLOSED` was specified.
    pub optionally_enclosed: bool,
}

/// Delimited-file options of a CSV `LOAD DATA`.
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub struct LoadDataCsvOptions {
    /// Whether the options are introduced by `FORMAT CSV`.
    pub format_keyword: bool,
    /// `FIELDS` / `COLUMNS` clause.
    pub fields: Option<LoadDataFields>,
    /// `LINES` clause.
    pub lines: Option<LoadDataLines>,
    /// Whether `TRAILING NULLCOLS` was specified.
    pub trailing_nullcols: bool,
    /// `NULL DEFINED BY` clause.
    pub null_defined_by: Option<NullDefinedBy>,
    /// `IGNORE <n> LINES`
    pub ignore_lines: Option<u64>,
}

impl fmt::Display for LoadDataCsvOptions {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if self.format_keyword {
            write!(f, " FORMAT CSV")?;
        }
        if let Some(fields) = &self.fields {
            write!(f, " {fields}")?;
        }
        if let Some(lines) = &self.lines {
            write!(f, " {lines}")?;
        }
        if self.trailing_nullcols {
            write!(f, " TRAILING NULLCOLS")?;
        }
        if let Some(null) = &self.null_defined_by {
            write!(f, " NULL DEFINED BY {}", quoted(&null.value))?;
            if null.optionally_enclosed {
                write!(f, " OPTIONALLY ENCLOSED")?;
            }
        }
        if let Some(n) = self.ignore_lines {
            write!(f, " IGNORE {n} LINES")?;
        }
        Ok(())
    }
}

/// The file format of a `LOAD DATA` statement.
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub enum LoadDataFormat {
    /// Delimited text (no `FORMAT` clause).
    Csv(LoadDataCsvOptions),
    /// `FORMAT JSON`, or `FORMAT BSON` when `bson` is true.
    Json {
        /// Whether the format is BSON.
        bson: bool,
    },
    /// `FORMAT AVRO [SCHEMA REGISTRY '<uri>']`
    Avro {
        /// The schema registry address.
        schema_registry: Option<String>,
        /// Trailing `SCHEMA '<avro schema>'` clause.
        schema: Option<String>,
    },
    /// `FORMAT PARQUET [TIMEZONE '<name>']`
    Parquet {
        /// Optional `TIMEZONE` clause.
        timezone: Option<String>,
    },
    /// `FORMAT ICEBERG`
    Iceberg,
}

/// A subvalue path, `%` or `[%::]key[::key]...`
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub struct LoadDataPath {
    /// Whether the path starts with `%`.
    pub percent: bool,
    /// The keys, joined by `::`.
    pub keys: Vec<Ident>,
}

impl fmt::Display for LoadDataPath {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let mut first = true;
        if self.percent {
            write!(f, "%")?;
            first = false;
        }
        for key in &self.keys {
            if !first {
                write!(f, "::")?;
            }
            write!(f, "{key}")?;
            first = false;
        }
        Ok(())
    }
}

/// One entry of a `LOAD DATA` column list: `col`, `@var`, or `col <- path [DEFAULT expr]`.
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub struct LoadDataColumn {
    /// The column or `@variable`.
    pub target: Ident,
    /// The `<- path` source, absent for plain column lists.
    pub source: Option<LoadDataPath>,
    /// The `DEFAULT` expression.
    pub default: Option<Expr>,
}

impl fmt::Display for LoadDataColumn {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.target)?;
        if let Some(source) = &self.source {
            write!(f, " <- {source}")?;
        }
        if let Some(default) = &self.default {
            write!(f, " DEFAULT {default}")?;
        }
        Ok(())
    }
}

/// An option of a `CREATE PIPELINE` statement, also used by `ALTER PIPELINE ... SET`.
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub enum PipelineOption {
    /// `BATCH_INTERVAL <milliseconds>`
    BatchInterval(u64),
    /// `MAX_PARTITIONS_PER_BATCH <n>`
    MaxPartitionsPerBatch(u64),
    /// `MAX_RETRIES_PER_BATCH_PARTITION <n>`
    MaxRetriesPerBatchPartition(u64),
    /// `MAX_OFFSETS_PER_BATCH_PARTITION <n>`
    MaxOffsetsPerBatchPartition(u64),
    /// `RESOURCE POOL <name>`
    ResourcePool(Ident),
    /// `ENABLE OUT_OF_ORDER OPTIMIZATION` (true) or `DISABLE ...` (false)
    OutOfOrderOptimization(bool),
    /// `WITH TRANSFORM ('<uri>', '<executable>', '<arguments>')`
    WithTransform(Vec<String>),
}

impl fmt::Display for PipelineOption {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::BatchInterval(n) => write!(f, "BATCH_INTERVAL {n}"),
            Self::MaxPartitionsPerBatch(n) => write!(f, "MAX_PARTITIONS_PER_BATCH {n}"),
            Self::MaxRetriesPerBatchPartition(n) => {
                write!(f, "MAX_RETRIES_PER_BATCH_PARTITION {n}")
            }
            Self::MaxOffsetsPerBatchPartition(n) => {
                write!(f, "MAX_OFFSETS_PER_BATCH_PARTITION {n}")
            }
            Self::ResourcePool(name) => write!(f, "RESOURCE POOL {name}"),
            Self::OutOfOrderOptimization(enable) => write!(
                f,
                "{} OUT_OF_ORDER OPTIMIZATION",
                if *enable { "ENABLE" } else { "DISABLE" }
            ),
            Self::WithTransform(args) => {
                let args: Vec<String> = args.iter().map(|a| quoted(a)).collect();
                write!(f, "WITH TRANSFORM ({})", args.join(", "))
            }
        }
    }
}

/// A SingleStore `LOAD DATA` statement, also the body of `CREATE PIPELINE`.
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub struct SingleStoreLoadData {
    /// Where the data comes from.
    pub source: LoadDataSource,
    /// `COMPRESSION` clause.
    pub compression: Option<LoadDataCompression>,
    /// Pipeline options between the source and the error mode (pipelines only).
    pub pipeline_options: Vec<PipelineOption>,
    /// `REPLACE | IGNORE | SKIP ... ERRORS`
    pub error_mode: Option<LoadDataErrorMode>,
    /// `STOP_ON_ERROR {ON | OFF}` (pipelines only)
    pub stop_on_error: Option<bool>,
    /// The `INTO ...` target.
    pub target: LoadDataTarget,
    /// `CHARACTER SET <name>`
    pub character_set: Option<Ident>,
    /// The file format.
    pub format: LoadDataFormat,
    /// The column list or `col <- path` mapping.
    pub columns: Vec<LoadDataColumn>,
    /// Whether the column list precedes `FORMAT` (as in `(a <- %) FORMAT PARQUET`).
    pub columns_before_format: bool,
    /// `KAFKA KEY (mapping)`
    pub kafka_key: Vec<LoadDataColumn>,
    /// `SET col = expr, ...`
    pub set: Vec<Assignment>,
    /// `WHERE <expr>`
    pub selection: Option<Expr>,
    /// `ON DUPLICATE KEY ...` (pipelines only)
    pub on_duplicate: Option<OnInsert>,
    /// `MAX_ERRORS <n>`
    pub max_errors: Option<u64>,
    /// `ERRORS HANDLE '<name>'`
    pub errors_handle: Option<String>,
}

impl fmt::Display for SingleStoreLoadData {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "LOAD DATA {}", self.source)?;
        if let Some(compression) = &self.compression {
            write!(f, " COMPRESSION {compression}")?;
        }
        for option in &self.pipeline_options {
            write!(f, " {option}")?;
        }
        if let Some(mode) = &self.error_mode {
            write!(f, " {mode}")?;
        }
        if let Some(stop) = self.stop_on_error {
            write!(f, " STOP_ON_ERROR {}", if stop { "ON" } else { "OFF" })?;
        }
        write!(f, " {}", self.target)?;
        if let Some(charset) = &self.character_set {
            write!(f, " CHARACTER SET {charset}")?;
        }
        let columns = |f: &mut fmt::Formatter, list: &[LoadDataColumn]| -> fmt::Result {
            write!(f, " ({})", display_comma_separated(list))
        };
        match &self.format {
            LoadDataFormat::Csv(options) => {
                if self.columns_before_format && !self.columns.is_empty() {
                    columns(f, &self.columns)?;
                }
                write!(f, "{options}")?;
                if !self.columns_before_format && !self.columns.is_empty() {
                    columns(f, &self.columns)?;
                }
            }
            format => {
                if self.columns_before_format && !self.columns.is_empty() {
                    columns(f, &self.columns)?;
                }
                match format {
                    LoadDataFormat::Json { bson } => {
                        write!(f, " FORMAT {}", if *bson { "BSON" } else { "JSON" })?
                    }
                    LoadDataFormat::Avro {
                        schema_registry, ..
                    } => {
                        write!(f, " FORMAT AVRO")?;
                        if let Some(registry) = schema_registry {
                            write!(f, " SCHEMA REGISTRY {}", quoted(registry))?;
                        }
                    }
                    LoadDataFormat::Parquet { .. } => write!(f, " FORMAT PARQUET")?,
                    LoadDataFormat::Iceberg => write!(f, " FORMAT ICEBERG")?,
                    LoadDataFormat::Csv(_) => {}
                }
                if !self.columns_before_format && !self.columns.is_empty() {
                    columns(f, &self.columns)?;
                }
                if !self.kafka_key.is_empty() {
                    write!(f, " KAFKA KEY")?;
                    columns(f, &self.kafka_key)?;
                }
                if let LoadDataFormat::Parquet {
                    timezone: Some(tz), ..
                } = format
                {
                    write!(f, " TIMEZONE {}", quoted(tz))?;
                }
            }
        }
        if !self.set.is_empty() {
            write!(f, " SET {}", display_comma_separated(&self.set))?;
        }
        if let Some(selection) = &self.selection {
            write!(f, " WHERE {selection}")?;
        }
        if let Some(on_duplicate) = &self.on_duplicate {
            write!(f, "{on_duplicate}")?;
        }
        if let Some(n) = self.max_errors {
            write!(f, " MAX_ERRORS {n}")?;
        }
        if let Some(handle) = &self.errors_handle {
            write!(f, " ERRORS HANDLE {}", quoted(handle))?;
        }
        if let LoadDataFormat::Avro {
            schema: Some(schema),
            ..
        } = &self.format
        {
            write!(f, " SCHEMA {}", quoted(schema))?;
        }
        Ok(())
    }
}

/// `CREATE [OR REPLACE] [AGGREGATOR] PIPELINE [IF NOT EXISTS] <name> AS LOAD DATA ...`
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub struct CreatePipeline {
    /// Whether `OR REPLACE` was specified.
    pub or_replace: bool,
    /// Whether `AGGREGATOR` was specified.
    pub aggregator: bool,
    /// Whether `IF NOT EXISTS` was specified.
    pub if_not_exists: bool,
    /// The pipeline name.
    pub name: ObjectName,
    /// The `LOAD DATA` body.
    pub load_data: SingleStoreLoadData,
}

impl fmt::Display for CreatePipeline {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(
            f,
            "CREATE {}{}PIPELINE {}{} AS {}",
            if self.or_replace { "OR REPLACE " } else { "" },
            if self.aggregator { "AGGREGATOR " } else { "" },
            if self.if_not_exists {
                "IF NOT EXISTS "
            } else {
                ""
            },
            self.name,
            self.load_data
        )
    }
}

/// The subject of `START` / `STOP`.
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub enum PipelineTarget {
    /// `PIPELINE <name>`
    Named(ObjectName),
    /// `ALL PIPELINES`
    All,
    /// `FAILED PIPELINES` (`START` only)
    Failed,
}

/// What `ALTER PIPELINE <name> SET` changes.
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub enum PipelineSetting {
    /// A [`PipelineOption`] such as `BATCH_INTERVAL 0`.
    Option(PipelineOption),
    /// `OFFSETS EARLIEST`
    OffsetsEarliest,
    /// `OFFSETS LATEST`
    OffsetsLatest,
    /// `OFFSETS '<json>'`
    Offsets(String),
    /// `CONFIG '<json>'`
    Config(String),
    /// `CREDENTIALS '<json>'`
    Credentials(String),
}

impl fmt::Display for PipelineSetting {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Option(option) => write!(f, "{option}"),
            Self::OffsetsEarliest => write!(f, "OFFSETS EARLIEST"),
            Self::OffsetsLatest => write!(f, "OFFSETS LATEST"),
            Self::Offsets(json) => write!(f, "OFFSETS {}", quoted(json)),
            Self::Config(json) => write!(f, "CONFIG {}", quoted(json)),
            Self::Credentials(json) => write!(f, "CREDENTIALS {}", quoted(json)),
        }
    }
}

/// A single `ALTER PIPELINE` operation.
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub enum AlterPipelineOperation {
    /// `SET <setting>`
    Set(PipelineSetting),
    /// `DROP FILE '<name>'`
    DropFile(String),
    /// `DROP PARTITION '<id>'`
    DropPartition(String),
    /// `DROP ORPHAN FILES`
    DropOrphanFiles,
    /// `DROP ORPHAN PARTITIONS`
    DropOrphanPartitions,
    /// `{ENABLE | DISABLE} OUT_OF_ORDER OPTIMIZATION`
    OutOfOrderOptimization(bool),
    /// `{FIELDS | COLUMNS} ...` and `LINES ...` clauses
    CsvOptions(LoadDataCsvOptions),
}

impl fmt::Display for AlterPipelineOperation {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Set(setting) => write!(f, "SET {setting}"),
            Self::DropFile(name) => write!(f, "DROP FILE {}", quoted(name)),
            Self::DropPartition(id) => write!(f, "DROP PARTITION {}", quoted(id)),
            Self::DropOrphanFiles => write!(f, "DROP ORPHAN FILES"),
            Self::DropOrphanPartitions => write!(f, "DROP ORPHAN PARTITIONS"),
            Self::OutOfOrderOptimization(enable) => write!(
                f,
                "{} OUT_OF_ORDER OPTIMIZATION",
                if *enable { "ENABLE" } else { "DISABLE" }
            ),
            Self::CsvOptions(options) => f.write_str(format!("{options}").trim_start()),
        }
    }
}

/// SingleStore pipeline control statements.
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub enum PipelineStatement {
    /// `START {PIPELINE [IF NOT RUNNING] <name> [FOREGROUND [LIMIT <n> BATCHES]] | ALL PIPELINES | FAILED PIPELINES}`
    Start {
        /// What to start.
        target: PipelineTarget,
        /// Whether `IF NOT RUNNING` was specified.
        if_not_running: bool,
        /// Whether `FOREGROUND` was specified.
        foreground: bool,
        /// `LIMIT <n> BATCHES`
        limit_batches: Option<u64>,
    },
    /// `STOP {PIPELINE [IF RUNNING] <name> [DETACH] | ALL PIPELINES}`
    Stop {
        /// What to stop.
        target: PipelineTarget,
        /// Whether `IF RUNNING` was specified.
        if_running: bool,
        /// Whether `DETACH` was specified.
        detach: bool,
    },
    /// `DROP PIPELINE [IF EXISTS] <name>`
    Drop {
        /// The pipeline name.
        name: ObjectName,
        /// Whether `IF EXISTS` was specified.
        if_exists: bool,
    },
    /// `TEST PIPELINE <name> [LIMIT <n>]`
    Test {
        /// The pipeline name.
        name: ObjectName,
        /// `LIMIT <n>`
        limit: Option<u64>,
    },
    /// `ALTER PIPELINE <name> <operation> [<operation> ...]`
    Alter {
        /// The pipeline name.
        name: ObjectName,
        /// The operations, in source order.
        operations: Vec<AlterPipelineOperation>,
    },
    /// `DETACH PIPELINE [IF EXISTS] <name>`
    Detach {
        /// The pipeline name.
        name: ObjectName,
        /// Whether `IF EXISTS` was specified.
        if_exists: bool,
    },
    /// `OPTIMIZE PIPELINE <name>`
    Optimize {
        /// The pipeline name.
        name: ObjectName,
    },
    /// `SHOW CREATE PIPELINE <name> [EXTENDED]`
    ShowCreate {
        /// The pipeline name.
        name: ObjectName,
        /// Whether `EXTENDED` was specified.
        extended: bool,
    },
}

impl fmt::Display for PipelineStatement {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Start {
                target,
                if_not_running,
                foreground,
                limit_batches,
            } => {
                write!(f, "START ")?;
                match target {
                    PipelineTarget::Named(name) => {
                        write!(f, "PIPELINE ")?;
                        if *if_not_running {
                            write!(f, "IF NOT RUNNING ")?;
                        }
                        write!(f, "{name}")?;
                    }
                    PipelineTarget::All => write!(f, "ALL PIPELINES")?,
                    PipelineTarget::Failed => write!(f, "FAILED PIPELINES")?,
                }
                if *foreground {
                    write!(f, " FOREGROUND")?;
                }
                if let Some(n) = limit_batches {
                    write!(f, " LIMIT {n} BATCHES")?;
                }
                Ok(())
            }
            Self::Stop {
                target,
                if_running,
                detach,
            } => {
                write!(f, "STOP ")?;
                match target {
                    PipelineTarget::Named(name) => {
                        write!(f, "PIPELINE ")?;
                        if *if_running {
                            write!(f, "IF RUNNING ")?;
                        }
                        write!(f, "{name}")?;
                    }
                    PipelineTarget::All | PipelineTarget::Failed => write!(f, "ALL PIPELINES")?,
                }
                if *detach {
                    write!(f, " DETACH")?;
                }
                Ok(())
            }
            Self::Drop { name, if_exists } => write!(
                f,
                "DROP PIPELINE {}{name}",
                if *if_exists { "IF EXISTS " } else { "" }
            ),
            Self::Test { name, limit } => {
                write!(f, "TEST PIPELINE {name}")?;
                if let Some(n) = limit {
                    write!(f, " LIMIT {n}")?;
                }
                Ok(())
            }
            Self::Alter { name, operations } => {
                write!(f, "ALTER PIPELINE {name}")?;
                for operation in operations {
                    write!(f, " {operation}")?;
                }
                Ok(())
            }
            Self::Detach { name, if_exists } => write!(
                f,
                "DETACH PIPELINE {}{name}",
                if *if_exists { "IF EXISTS " } else { "" }
            ),
            Self::Optimize { name } => write!(f, "OPTIMIZE PIPELINE {name}"),
            Self::ShowCreate { name, extended } => write!(
                f,
                "SHOW CREATE PIPELINE {name}{}",
                if *extended { " EXTENDED" } else { "" }
            ),
        }
    }
}

/// `INTO` at the end of a query: variables, a file, or an export target.
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub enum QueryInto {
    /// `INTO @a, b`
    Variables(Vec<Expr>),
    /// `INTO OUTFILE '<path>' [FIELDS ...] [LINES ...]`
    Outfile {
        /// The file path.
        path: String,
        /// The delimited-file options.
        options: LoadDataCsvOptions,
    },
    /// `INTO {FS | S3 | GCS | AZURE | HDFS | KAFKA} '<target>' ...` or `INTO LINK <name> '<path>'`
    Export {
        /// Where the rows go.
        target: LoadDataSource,
        /// The delimited-file options.
        options: LoadDataCsvOptions,
        /// Whether `FORMAT PARQUET` was specified.
        parquet: bool,
        /// `WITH COMPRESSION [GZIP]`; `Some(true)` when `GZIP` was written.
        compression: Option<bool>,
    },
}

impl fmt::Display for QueryInto {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Variables(variables) => {
                write!(f, "INTO {}", display_comma_separated(variables))
            }
            Self::Outfile { path, options } => write!(f, "INTO OUTFILE {}{options}", quoted(path)),
            Self::Export {
                target,
                options,
                parquet,
                compression,
            } => {
                write!(f, "INTO {target}{options}")?;
                if *parquet {
                    write!(f, " FORMAT PARQUET")?;
                }
                match compression {
                    Some(true) => write!(f, " WITH COMPRESSION GZIP"),
                    Some(false) => write!(f, " WITH COMPRESSION"),
                    None => Ok(()),
                }
            }
        }
    }
}

/// What `ANALYZE TABLE` does to a table's histograms.
#[derive(Debug, Clone, PartialEq, PartialOrd, Eq, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "visitor", derive(Visit, VisitMut))]
pub enum AnalyzeHistograms {
    /// `COLUMNS {<column>, ... | ALL} {ENABLE | DISABLE}`; no columns stands for `ALL`.
    Columns {
        /// The columns named.
        columns: Vec<Ident>,
        /// `ENABLE` (true) or `DISABLE` (false).
        enable: bool,
    },
    /// `DROP`
    Drop,
}

impl fmt::Display for AnalyzeHistograms {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Columns { columns, enable } => {
                if columns.is_empty() {
                    write!(f, "COLUMNS ALL")?;
                } else {
                    write!(f, "COLUMNS {}", display_comma_separated(columns))?;
                }
                f.write_str(if *enable { " ENABLE" } else { " DISABLE" })
            }
            Self::Drop => f.write_str("DROP"),
        }
    }
}

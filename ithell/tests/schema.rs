//! `Storage::schema`, the SurrealQL that defines every table (`ITHELL_PLAN.md`
//! box 6, decisions AB to AI in `ITHELL_DECISIONS.md`).
//!
//! The first part declares apcsp's tables as Ithell would and compares each
//! with what surreal-table generates for them today, in apcsp's
//! `create_tables.surql` (the oracle, decision AH). Where Ithell's line
//! differs, a comment on it says why, and a test in the second part pins
//! the rule. The second part is one test per rule of AC and AE.
//!
//! The last part loads the schema into an embedded SurrealDB, to show that
//! it is accepted, that what the walk writes passes it, and that a bad
//! value does not; and to settle what only the database could say: whether
//! `string::len` counts as cet does, whether `string::is_email` takes every
//! address cet does, whether a `UNIQUE` index takes two `NONE`s.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use cet::{Email, Ref};
use chrono::{DateTime, NaiveDate, NaiveDateTime, NaiveTime, Utc};
use facet::Facet;
use googletest::prelude::*;
use ithell::{OnDelete, Storage, StorageSpec, TableSpec};
use surrealdb::Surreal;
use surrealdb::engine::local::Mem;
use surrealdb_types::{RecordId, Value};

// ----- apcsp's tables, as Ithell declares them ---------------------------

#[derive(Facet, Clone, Debug, PartialEq)]
struct AcademicYear {
    id: Ref<AcademicYear>,
    #[facet(cet_storage::unique)]
    name: String,
}

/// A role: nothing but its id.
#[derive(Facet, Clone, Debug, PartialEq)]
struct Admin {
    id: Ref<Admin>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Department {
    id: Ref<Department>,
    #[facet(cet_storage::unique)]
    name: String,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Course {
    id: Ref<Course>,
    #[facet(cet_storage::unique)]
    name: String,
    #[facet(cet_storage::unique)]
    master_number: String,
    department: Ref<Department>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
#[facet(tag = "type", rename_all = "snake_case")]
#[repr(u8)]
enum ContentType {
    Unit { title: String },
    Topic { title: String, description: String },
}

#[derive(Facet, Clone, Debug, PartialEq)]
#[repr(u8)]
enum ContentParent {
    Content(Ref<CourseContent>),
    Course(Ref<Course>),
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct CourseContent {
    id: Ref<CourseContent>,
    #[facet(cet_storage::unique)]
    code: String,
    content: ContentType,
    parent: ContentParent,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Credentials {
    id: Ref<Credentials>,
    #[facet(cet_storage::unique)]
    user: Ref<User>,
    password_hash: String,
    #[facet(cet_storage::computed)]
    last_changed: DateTime<Utc>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Period {
    id: Ref<Period>,
    #[facet(cet_storage::unique)]
    name: String,
    order: u8,
    #[facet(cet_storage::unique)]
    slug: String,
}

#[derive(Facet, Clone, Debug, PartialEq)]
#[facet(tag = "type", rename_all = "snake_case")]
#[repr(u8)]
enum QuestionData {
    Composite { text: String },
    TrueFalse { text: String, answer: bool },
}

#[derive(Facet, Clone, Debug, PartialEq)]
#[facet(cet_storage::unique_together(name, source))]
struct Question {
    id: Ref<Question>,
    name: String,
    source: Ref<Source>,
    data: QuestionData,
}

#[derive(Facet, Clone, Debug, PartialEq)]
#[facet(cet_storage::unique_together(question, number))]
struct QuestionVersion {
    id: Ref<QuestionVersion>,
    question: Ref<Question>,
    #[facet(cet::min = 1)]
    number: u32,
    data: QuestionData,
    #[facet(cet_storage::readonly, cet_storage::computed)]
    created_at: DateTime<Utc>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Room {
    id: Ref<Room>,
    #[facet(cet_storage::unique)]
    name: String,
}

#[derive(Facet, Clone, Debug, PartialEq)]
#[expect(clippy::struct_field_names, reason = "apcsp's names")]
struct Section {
    id: Ref<Section>,
    course: Ref<Course>,
    #[facet(cet_storage::unique)]
    section_id: String,
    terms: Vec<Ref<Term>>,
    periods: Vec<Ref<Period>>,
    room: Ref<Room>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Session {
    id: Ref<Session>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
#[repr(u8)]
enum SourceParent {
    Course(Ref<Course>),
    Source(Ref<Source>),
}

#[derive(Facet, Clone, Debug, PartialEq)]
#[facet(cet_storage::unique_together(name, parent))]
struct Source {
    id: Ref<Source>,
    name: String,
    parent: SourceParent,
}

#[derive(Facet, Clone, Debug, PartialEq)]
#[repr(u8)]
enum Language {
    English,
    Unknown(String),
}

fn language_code(language: &Language) -> String {
    match language {
        Language::English => "en".to_string(),
        Language::Unknown(code) => code.clone(),
    }
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "a conversion's read returns a `Result`"
)]
fn language_from_code(code: String) -> Result<Language, String> {
    Ok(match code.as_str() {
        "en" => Language::English,
        _ => Language::Unknown(code),
    })
}

#[derive(Facet, Clone, Debug, PartialEq)]
#[repr(u8)]
enum Magnet {
    Hsu,
    Jc,
    Mst,
    Va,
    Ypas,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Student {
    id: Ref<Student>,
    #[facet(cet_storage::unique)]
    jcps_id: String,
    graduation_year: u16,
    language: Language,
    date_of_birth: NaiveDate,
    magnet: Magnet,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Term {
    id: Ref<Term>,
    #[facet(cet_storage::unique)]
    name: String,
    academic_year: Ref<AcademicYear>,
    #[facet(cet_storage::unique)]
    slug: String,
    start_date: NaiveDate,
    end_date: NaiveDate,
}

#[derive(Facet, Clone, Debug, PartialEq)]
#[expect(clippy::struct_field_names, reason = "apcsp's names")]
struct Name {
    family_name: String,
    given_name: String,
    middle_names: Option<String>,
    suffix: Option<String>,
    preferred_name: Option<String>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct User {
    id: Ref<User>,
    #[facet(cet_storage::unique)]
    username: String,
    name: Option<Name>,
    #[facet(cet_storage::unique)]
    email: Email,
    is_active: bool,
    must_change_password: bool,
    #[facet(cet_storage::readonly, cet_storage::computed)]
    created_at: DateTime<Utc>,
    #[facet(cet_storage::computed)]
    last_modified: DateTime<Utc>,
    last_login: Option<DateTime<Utc>>,
}

/// Roles: nothing but their ids, as `Admin`.
#[derive(Facet, Clone, Debug, PartialEq)]
struct Teacher {
    id: Ref<Teacher>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Guardian {
    id: Ref<Guardian>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Sysadmin {
    id: Ref<Sysadmin>,
}

/// apcsp's `Assignment`, without its `data`, which the edges do not need.
#[derive(Facet, Clone, Debug, PartialEq)]
struct Assignment {
    id: Ref<Assignment>,
    course: Ref<Course>,
    name: String,
}

// apcsp's edges (decisions AR to AW). Each end is renamed `in` or `out`, as
// apcsp's are today, so the field keeps the name of what it holds.

#[derive(Facet, Clone, Debug, PartialEq)]
struct Teaches {
    id: Ref<Teaches>,
    start_date: Option<DateTime<Utc>>,
    end_date: Option<DateTime<Utc>>,
    #[facet(rename = "in")]
    teacher: Ref<Teacher>,
    #[facet(rename = "out")]
    section: Ref<Section>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct IsEnrolledIn {
    id: Ref<IsEnrolledIn>,
    start_date: Option<DateTime<Utc>>,
    end_date: Option<DateTime<Utc>>,
    #[facet(rename = "in")]
    student: Ref<Student>,
    #[facet(rename = "out")]
    section: Ref<Section>,
}

/// What replaces apcsp's `RoleRef`, an `Either5` (decision S).
#[derive(Facet, Clone, Debug, PartialEq)]
#[repr(u8)]
enum Role {
    Sysadmin(Ref<Sysadmin>),
    Admin(Ref<Admin>),
    Teacher(Ref<Teacher>),
    Guardian(Ref<Guardian>),
    Student(Ref<Student>),
}

#[derive(Facet, Clone, Debug, PartialEq)]
#[facet(cet_storage::unique_together(user, role))]
struct HasRole {
    id: Ref<HasRole>,
    #[facet(rename = "in")]
    user: Ref<User>,
    #[facet(rename = "out")]
    role: Role,
}

#[derive(Facet, Clone, Debug, PartialEq)]
#[facet(cet_storage::unique_together(guardian, student))]
struct IsGuardianOf {
    id: Ref<IsGuardianOf>,
    #[facet(rename = "in")]
    guardian: Ref<Guardian>,
    #[facet(rename = "out")]
    student: Ref<Student>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
#[facet(cet_storage::unique_together(teacher, room))]
struct TeacherRoom {
    id: Ref<TeacherRoom>,
    is_primary: bool,
    #[facet(cet_storage::computed, cet_storage::unique)]
    primary_for: Option<Ref<Teacher>>,
    #[facet(rename = "in")]
    teacher: Ref<Teacher>,
    #[facet(rename = "out")]
    room: Ref<Room>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
#[repr(u8)]
enum Assignee {
    Section(Ref<Section>),
    Student(Ref<Student>),
}

#[derive(Facet, Clone, Debug, PartialEq)]
#[facet(cet_storage::unique_together(assignment, assignee))]
struct IsAssignedTo {
    id: Ref<IsAssignedTo>,
    available_at: Option<DateTime<Utc>>,
    due_by: Option<DateTime<Utc>>,
    #[facet(rename = "in")]
    assignment: Ref<Assignment>,
    #[facet(rename = "out")]
    assignee: Assignee,
}

#[derive(Facet, Clone, Debug, PartialEq)]
#[facet(cet_storage::unique_together(topic, content))]
struct TopicRelatesTo {
    id: Ref<TopicRelatesTo>,
    #[facet(rename = "in")]
    topic: Ref<CourseContent>,
    #[facet(rename = "out")]
    content: Ref<CourseContent>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct QuestionCoversContent {
    id: Ref<QuestionCoversContent>,
    #[facet(rename = "in")]
    question: Ref<Question>,
    #[facet(rename = "out")]
    content: Ref<CourseContent>,
}

fn apcsp() -> Storage {
    apcsp_edges(apcsp_tables())
        .with_conversion::<Language, String>(language_code, language_from_code)
        .build()
}

/// apcsp's tables that are not edges.
fn apcsp_tables() -> StorageSpec {
    StorageSpec::new()
        .with_table(TableSpec::<AcademicYear>::new().build())
        .with_table(TableSpec::<Admin>::new().build())
        .with_table(TableSpec::<Department>::new().build())
        .with_table(TableSpec::<Course>::new().build())
        .with_table(
            TableSpec::<CourseContent>::new()
                .with_type("content", "object")
                .with_flexible("content")
                .build(),
        )
        .with_table(
            TableSpec::<Credentials>::new()
                .with_computed("last_changed", "time::now()")
                .build(),
        )
        .with_table(TableSpec::<Period>::new().build())
        .with_table(
            TableSpec::<Question>::new()
                .with_on_delete("source", OnDelete::Reject)
                .build(),
        )
        .with_table(
            TableSpec::<QuestionVersion>::new()
                .with_on_delete("question", OnDelete::Reject)
                .with_computed("created_at", "time::now()")
                .build(),
        )
        .with_table(TableSpec::<Room>::new().build())
        .with_table(TableSpec::<Section>::new().build())
        .with_table(TableSpec::<Session>::new().schemaless().build())
        .with_table(
            TableSpec::<Source>::new()
                .with_on_delete("parent", OnDelete::Reject)
                .build(),
        )
        .with_table(TableSpec::<Student>::new().build())
        .with_table(TableSpec::<Term>::new().build())
        .with_table(
            TableSpec::<User>::new()
                .with_computed("created_at", "time::now()")
                .with_computed("last_modified", "time::now()")
                .build(),
        )
}

/// `spec` with apcsp's edges, and the tables only they refer to.
fn apcsp_edges(spec: StorageSpec) -> StorageSpec {
    spec.with_table(TableSpec::<Teacher>::new().build())
        .with_table(TableSpec::<Guardian>::new().build())
        .with_table(TableSpec::<Sysadmin>::new().build())
        .with_table(
            TableSpec::<Assignment>::new()
                .with_on_delete("course", OnDelete::Reject)
                .build(),
        )
        .with_table(
            TableSpec::<Teaches>::new()
                .relation()
                .enforced()
                .with_index("in")
                .with_index("out")
                .build(),
        )
        .with_table(
            TableSpec::<IsEnrolledIn>::new()
                .relation()
                .enforced()
                .with_index("in")
                .with_index("out")
                .build(),
        )
        .with_table(
            TableSpec::<HasRole>::new()
                .relation()
                .enforced()
                .with_index("in")
                .with_index("out")
                .build(),
        )
        .with_table(
            TableSpec::<IsGuardianOf>::new()
                .relation()
                .enforced()
                .with_index("in")
                .with_index("out")
                .build(),
        )
        .with_table(
            TableSpec::<TeacherRoom>::new()
                .relation()
                .enforced()
                .with_computed("primary_for", "(IF is_primary THEN in ELSE NONE END)")
                .build(),
        )
        .with_table(
            TableSpec::<IsAssignedTo>::new()
                .relation()
                .enforced()
                .with_assert(
                    "due_by",
                    "$value IS NONE OR $this.available_at IS NONE OR $value > $this.available_at",
                )
                .with_index("in")
                .with_index("out")
                .build(),
        )
        .with_table(
            TableSpec::<TopicRelatesTo>::new()
                .relation()
                .enforced()
                .with_assert("in", "$value.content.type = 'topic'")
                .build(),
        )
        // apcsp's derive asks for indexes on both ends, inside
        // `#[surreal(…)]`, where surreal-table never sees them; the oracle
        // has none, so neither has this.
        .with_table(
            TableSpec::<QuestionCoversContent>::new()
                .relation()
                .enforced()
                .build(),
        )
}

/// One table's block of `storage`'s schema, from its `-- name` line to the
/// line before the blank one after it.
fn block(storage: &Storage, table: &str) -> String {
    let schema = storage.schema();
    let start = schema
        .find(&format!("-- {table}\n"))
        .unwrap_or_else(|| panic!("no block for `{table}` in:\n{schema}"));
    let rest = &schema[start..];
    rest.split("\n\n").next().unwrap().trim_end().to_string()
}

fn lines(lines: &[&str]) -> String {
    lines.join("\n")
}

/// Ithell's `DEFINE FIELD` for `field` of `table`.
fn field(storage: &Storage, table: &str, field: &str) -> String {
    let prefix = format!("DEFINE FIELD {field} ON TABLE {table} ");
    let block = block(storage, table);
    block
        .lines()
        .find(|line| line.starts_with(&prefix))
        .unwrap_or_else(|| panic!("no field `{field}` in:\n{block}"))
        .to_string()
}

/// Ithell's `DEFINE INDEX`es for `table`.
fn indexes(storage: &Storage, table: &str) -> Vec<String> {
    block(storage, table)
        .lines()
        .filter(|line| line.starts_with("DEFINE INDEX "))
        .map(str::to_string)
        .collect()
}

// ----- apcsp's tables, against the oracle -------------------------------

#[gtest]
fn academic_year() {
    expect_that!(
        block(&apcsp(), "academic_year"),
        eq(&lines(&[
            "-- academic_year",
            "DEFINE TABLE academic_year SCHEMAFULL;",
            // The oracle has no `ASSERT`: empty text is `None`.
            r#"DEFINE FIELD name ON TABLE academic_year TYPE string ASSERT $value != "";"#,
            "DEFINE INDEX uq_academic_year_name ON TABLE academic_year COLUMNS name UNIQUE;",
        ]))
    );
}

#[gtest]
fn admin() {
    expect_that!(
        block(&apcsp(), "admin"),
        eq(&lines(&["-- admin", "DEFINE TABLE admin SCHEMAFULL;"]))
    );
}

#[gtest]
fn course() {
    expect_that!(
        block(&apcsp(), "course"),
        eq(&lines(&[
            "-- course",
            "DEFINE TABLE course SCHEMAFULL;",
            r#"DEFINE FIELD name ON TABLE course TYPE string ASSERT $value != "";"#,
            r#"DEFINE FIELD master_number ON TABLE course TYPE string ASSERT $value != "";"#,
            "DEFINE FIELD department ON TABLE course TYPE record<department> REFERENCE;",
            "DEFINE INDEX uq_course_name ON TABLE course COLUMNS name UNIQUE;",
            "DEFINE INDEX uq_course_master_number ON TABLE course COLUMNS master_number UNIQUE;",
        ]))
    );
}

/// `content` keeps the oracle's `object FLEXIBLE`, declared with
/// `with_type` and `with_flexible`, which still work.
#[gtest]
fn course_content() {
    expect_that!(
        block(&apcsp(), "course_content"),
        eq(&lines(&[
            "-- course_content",
            "DEFINE TABLE course_content SCHEMAFULL;",
            r#"DEFINE FIELD code ON TABLE course_content TYPE string ASSERT $value != "";"#,
            "DEFINE FIELD content ON TABLE course_content TYPE object FLEXIBLE;",
            "DEFINE FIELD parent ON TABLE course_content TYPE record<course_content> | \
             record<course> REFERENCE;",
            "DEFINE INDEX uq_course_content_code ON TABLE course_content COLUMNS code UNIQUE;",
        ]))
    );
}

#[gtest]
fn credentials() {
    expect_that!(
        block(&apcsp(), "credentials"),
        eq(&lines(&[
            "-- credentials",
            "DEFINE TABLE credentials SCHEMAFULL;",
            "DEFINE FIELD user ON TABLE credentials TYPE record<user> REFERENCE;",
            r#"DEFINE FIELD password_hash ON TABLE credentials TYPE string ASSERT $value != "";"#,
            "DEFINE FIELD last_changed ON TABLE credentials TYPE datetime VALUE time::now();",
            "DEFINE INDEX uq_credentials_user ON TABLE credentials COLUMNS user UNIQUE;",
        ]))
    );
}

/// `order` is the oracle's line exactly, with nothing declared: apcsp wrote
/// its type and its range by hand.
#[gtest]
fn period() {
    expect_that!(
        block(&apcsp(), "period"),
        eq(&lines(&[
            "-- period",
            "DEFINE TABLE period SCHEMAFULL;",
            r#"DEFINE FIELD name ON TABLE period TYPE string ASSERT $value != "";"#,
            "DEFINE FIELD order ON TABLE period TYPE int ASSERT $value >= 0 AND $value <= 255;",
            r#"DEFINE FIELD slug ON TABLE period TYPE string ASSERT $value != "";"#,
            "DEFINE INDEX uq_period_name ON TABLE period COLUMNS name UNIQUE;",
            "DEFINE INDEX uq_period_slug ON TABLE period COLUMNS slug UNIQUE;",
        ]))
    );
}

#[gtest]
fn question() {
    expect_that!(
        block(&apcsp(), "question"),
        eq(&lines(&[
            "-- question",
            "DEFINE TABLE question SCHEMAFULL;",
            r#"DEFINE FIELD name ON TABLE question TYPE string ASSERT $value != "";"#,
            "DEFINE FIELD source ON TABLE question TYPE record<source> REFERENCE ON DELETE \
             REJECT;",
            // The oracle has `object FLEXIBLE`, which apcsp declared.
            "DEFINE FIELD data ON TABLE question TYPE {type: 'composite', text: string} | \
             {type: 'true_false', text: string, answer: bool};",
            "DEFINE INDEX uq_question_name_source ON TABLE question COLUMNS name, source UNIQUE;",
        ]))
    );
}

#[gtest]
fn question_version() {
    expect_that!(
        block(&apcsp(), "question_version"),
        eq(&lines(&[
            "-- question_version",
            "DEFINE TABLE question_version SCHEMAFULL;",
            "DEFINE FIELD question ON TABLE question_version TYPE record<question> REFERENCE ON \
             DELETE REJECT;",
            // The oracle has `ASSERT $value >= 1`, which apcsp declared.
            "DEFINE FIELD number ON TABLE question_version TYPE int ASSERT $value >= 1 AND \
             $value <= 4294967295;",
            // The oracle has `object FLEXIBLE`, which apcsp declared.
            "DEFINE FIELD data ON TABLE question_version TYPE {type: 'composite', text: string} \
             | {type: 'true_false', text: string, answer: bool};",
            "DEFINE FIELD created_at ON TABLE question_version TYPE datetime READONLY VALUE \
             time::now();",
            "DEFINE INDEX uq_question_version_question_number ON TABLE question_version COLUMNS \
             question, number UNIQUE;",
        ]))
    );
}

#[gtest]
fn section() {
    expect_that!(
        block(&apcsp(), "section"),
        eq(&lines(&[
            "-- section",
            "DEFINE TABLE section SCHEMAFULL;",
            "DEFINE FIELD course ON TABLE section TYPE record<course> REFERENCE;",
            r#"DEFINE FIELD section_id ON TABLE section TYPE string ASSERT $value != "";"#,
            "DEFINE FIELD terms ON TABLE section TYPE array<record<term>> REFERENCE;",
            "DEFINE FIELD periods ON TABLE section TYPE array<record<period>> REFERENCE;",
            "DEFINE FIELD room ON TABLE section TYPE record<room> REFERENCE;",
            "DEFINE INDEX uq_section_section_id ON TABLE section COLUMNS section_id UNIQUE;",
        ]))
    );
}

#[gtest]
fn session() {
    expect_that!(
        block(&apcsp(), "session"),
        eq(&lines(&["-- session", "DEFINE TABLE session SCHEMALESS;"]))
    );
}

#[gtest]
fn source() {
    expect_that!(
        block(&apcsp(), "source"),
        eq(&lines(&[
            "-- source",
            "DEFINE TABLE source SCHEMAFULL;",
            r#"DEFINE FIELD name ON TABLE source TYPE string ASSERT $value != "";"#,
            "DEFINE FIELD parent ON TABLE source TYPE record<course> | record<source> REFERENCE \
             ON DELETE REJECT;",
            "DEFINE INDEX uq_source_name_parent ON TABLE source COLUMNS name, parent UNIQUE;",
        ]))
    );
}

#[gtest]
fn student() {
    expect_that!(
        block(&apcsp(), "student"),
        eq(&lines(&[
            "-- student",
            "DEFINE TABLE student SCHEMAFULL;",
            r#"DEFINE FIELD jcps_id ON TABLE student TYPE string ASSERT $value != "";"#,
            // The oracle has `int`, which apcsp declared, with no range.
            "DEFINE FIELD graduation_year ON TABLE student TYPE int ASSERT $value >= 0 AND \
             $value <= 65535;",
            // The conversion's type, a `String`: so not empty either.
            r#"DEFINE FIELD language ON TABLE student TYPE string ASSERT $value != "";"#,
            "DEFINE FIELD date_of_birth ON TABLE student TYPE date;",
            "DEFINE FIELD magnet ON TABLE student TYPE 'Hsu' | 'Jc' | 'Mst' | 'Va' | 'Ypas';",
            "DEFINE INDEX uq_student_jcps_id ON TABLE student COLUMNS jcps_id UNIQUE;",
        ]))
    );
}

#[gtest]
fn term() {
    expect_that!(
        block(&apcsp(), "term"),
        eq(&lines(&[
            "-- term",
            "DEFINE TABLE term SCHEMAFULL;",
            r#"DEFINE FIELD name ON TABLE term TYPE string ASSERT $value != "";"#,
            "DEFINE FIELD academic_year ON TABLE term TYPE record<academic_year> REFERENCE;",
            r#"DEFINE FIELD slug ON TABLE term TYPE string ASSERT $value != "";"#,
            "DEFINE FIELD start_date ON TABLE term TYPE date;",
            "DEFINE FIELD end_date ON TABLE term TYPE date;",
            "DEFINE INDEX uq_term_name ON TABLE term COLUMNS name UNIQUE;",
            "DEFINE INDEX uq_term_slug ON TABLE term COLUMNS slug UNIQUE;",
        ]))
    );
}

/// `email`'s `ASSERT`, which apcsp declared, now comes from its type.
#[gtest]
fn user() {
    expect_that!(
        block(&apcsp(), "user"),
        eq(&lines(&[
            "-- user",
            "DEFINE TABLE user SCHEMAFULL;",
            r#"DEFINE FIELD username ON TABLE user TYPE string ASSERT $value != "";"#,
            // The oracle sorts the keys; Ithell keeps the struct's order.
            "DEFINE FIELD name ON TABLE user TYPE option<{family_name: string, given_name: \
             string, middle_names: option<string>, suffix: option<string>, preferred_name: \
             option<string>}>;",
            "DEFINE FIELD email ON TABLE user TYPE string ASSERT string::is_email($value);",
            "DEFINE FIELD is_active ON TABLE user TYPE bool;",
            "DEFINE FIELD must_change_password ON TABLE user TYPE bool;",
            "DEFINE FIELD created_at ON TABLE user TYPE datetime READONLY VALUE time::now();",
            "DEFINE FIELD last_modified ON TABLE user TYPE datetime VALUE time::now();",
            "DEFINE FIELD last_login ON TABLE user TYPE option<datetime>;",
            "DEFINE INDEX uq_user_username ON TABLE user COLUMNS username UNIQUE;",
            "DEFINE INDEX uq_user_email ON TABLE user COLUMNS email UNIQUE;",
        ]))
    );
}

// ----- apcsp's edges, against the oracle (decisions AV and AW) -------------

#[gtest]
fn teaches() {
    expect_that!(
        block(&apcsp(), "teaches"),
        eq(&lines(&[
            "-- teaches",
            "DEFINE TABLE teaches SCHEMAFULL TYPE RELATION IN teacher OUT section ENFORCED;",
            "DEFINE FIELD start_date ON TABLE teaches TYPE option<datetime>;",
            "DEFINE FIELD end_date ON TABLE teaches TYPE option<datetime>;",
            "DEFINE INDEX idx_teaches_in ON TABLE teaches COLUMNS in;",
            "DEFINE INDEX idx_teaches_out ON TABLE teaches COLUMNS out;",
        ]))
    );
}

#[gtest]
fn is_enrolled_in() {
    expect_that!(
        block(&apcsp(), "is_enrolled_in"),
        eq(&lines(&[
            "-- is_enrolled_in",
            "DEFINE TABLE is_enrolled_in SCHEMAFULL TYPE RELATION IN student OUT section \
             ENFORCED;",
            "DEFINE FIELD start_date ON TABLE is_enrolled_in TYPE option<datetime>;",
            "DEFINE FIELD end_date ON TABLE is_enrolled_in TYPE option<datetime>;",
            "DEFINE INDEX idx_is_enrolled_in_in ON TABLE is_enrolled_in COLUMNS in;",
            "DEFINE INDEX idx_is_enrolled_in_out ON TABLE is_enrolled_in COLUMNS out;",
        ]))
    );
}

/// A union end's tables, in its variants' order.
#[gtest]
fn has_role() {
    expect_that!(
        block(&apcsp(), "has_role"),
        eq(&lines(&[
            "-- has_role",
            "DEFINE TABLE has_role SCHEMAFULL TYPE RELATION IN user OUT sysadmin | admin | \
             teacher | guardian | student ENFORCED;",
            "DEFINE INDEX uq_has_role_in_out ON TABLE has_role COLUMNS in, out UNIQUE;",
            "DEFINE INDEX idx_has_role_in ON TABLE has_role COLUMNS in;",
            "DEFINE INDEX idx_has_role_out ON TABLE has_role COLUMNS out;",
        ]))
    );
}

#[gtest]
fn is_guardian_of() {
    expect_that!(
        block(&apcsp(), "is_guardian_of"),
        eq(&lines(&[
            "-- is_guardian_of",
            "DEFINE TABLE is_guardian_of SCHEMAFULL TYPE RELATION IN guardian OUT student \
             ENFORCED;",
            "DEFINE INDEX uq_is_guardian_of_in_out ON TABLE is_guardian_of COLUMNS in, out \
             UNIQUE;",
            "DEFINE INDEX idx_is_guardian_of_in ON TABLE is_guardian_of COLUMNS in;",
            "DEFINE INDEX idx_is_guardian_of_out ON TABLE is_guardian_of COLUMNS out;",
        ]))
    );
}

#[gtest]
fn teacher_room() {
    expect_that!(
        block(&apcsp(), "teacher_room"),
        eq(&lines(&[
            "-- teacher_room",
            "DEFINE TABLE teacher_room SCHEMAFULL TYPE RELATION IN teacher OUT room ENFORCED;",
            "DEFINE FIELD is_primary ON TABLE teacher_room TYPE bool;",
            // The oracle has no `REFERENCE`: rule R gives every field holding
            // only records one, a computed one too, and the database takes it
            // (`a_computed_reference_on_an_edge_is_unique`).
            "DEFINE FIELD primary_for ON TABLE teacher_room TYPE option<record<teacher>> VALUE \
             (IF is_primary THEN in ELSE NONE END) REFERENCE;",
            "DEFINE INDEX uq_teacher_room_in_out ON TABLE teacher_room COLUMNS in, out UNIQUE;",
            "DEFINE INDEX uq_teacher_room_primary_for ON TABLE teacher_room COLUMNS primary_for \
             UNIQUE;",
        ]))
    );
}

#[gtest]
fn is_assigned_to() {
    expect_that!(
        block(&apcsp(), "is_assigned_to"),
        eq(&lines(&[
            "-- is_assigned_to",
            "DEFINE TABLE is_assigned_to SCHEMAFULL TYPE RELATION IN assignment OUT section | \
             student ENFORCED;",
            "DEFINE FIELD available_at ON TABLE is_assigned_to TYPE option<datetime>;",
            "DEFINE FIELD due_by ON TABLE is_assigned_to TYPE option<datetime> ASSERT $value IS \
             NONE OR $this.available_at IS NONE OR $value > $this.available_at;",
            "DEFINE INDEX uq_is_assigned_to_in_out ON TABLE is_assigned_to COLUMNS in, out \
             UNIQUE;",
            "DEFINE INDEX idx_is_assigned_to_in ON TABLE is_assigned_to COLUMNS in;",
            "DEFINE INDEX idx_is_assigned_to_out ON TABLE is_assigned_to COLUMNS out;",
        ]))
    );
}

/// An end's `assert` is an `ALTER FIELD`, since SurrealDB defines the end
/// itself. The oracle has no line for it: surreal-table dropped it.
#[gtest]
fn topic_relates_to() {
    expect_that!(
        block(&apcsp(), "topic_relates_to"),
        eq(&lines(&[
            "-- topic_relates_to",
            "DEFINE TABLE topic_relates_to SCHEMAFULL TYPE RELATION IN course_content OUT \
             course_content ENFORCED;",
            "ALTER FIELD in ON TABLE topic_relates_to ASSERT $value.content.type = 'topic';",
            "DEFINE INDEX uq_topic_relates_to_in_out ON TABLE topic_relates_to COLUMNS in, out \
             UNIQUE;",
        ]))
    );
}

#[gtest]
fn question_covers_content() {
    expect_that!(
        block(&apcsp(), "question_covers_content"),
        eq(&lines(&[
            "-- question_covers_content",
            "DEFINE TABLE question_covers_content SCHEMAFULL TYPE RELATION IN question OUT \
             course_content ENFORCED;",
        ]))
    );
}

/// Without `enforced()`, and schemaless: the clauses follow the mode.
#[gtest]
fn a_relation_need_not_be_enforced() {
    let storage = StorageSpec::new()
        .with_table(TableSpec::<Teacher>::new().build())
        .with_table(TableSpec::<Room>::new().build())
        .with_table(TableSpec::<Plain>::new().relation().schemaless().build())
        .build();
    expect_that!(
        block(&storage, "plain"),
        eq(&lines(&[
            "-- plain",
            "DEFINE TABLE plain SCHEMALESS TYPE RELATION IN teacher OUT room;",
            "DEFINE FIELD note ON TABLE plain TYPE string ASSERT $value != \"\";",
        ]))
    );
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Plain {
    id: Ref<Plain>,
    r#in: Ref<Teacher>,
    out: Ref<Room>,
    note: String,
}

// ----- The whole schema (decision AB) -------------------------------------

#[derive(Facet, Clone, Debug, PartialEq)]
struct Beta {
    id: Ref<Beta>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Alpha {
    id: Ref<Alpha>,
    beta: Ref<Beta>,
}

/// Sorted by table name, a blank line between blocks, each headed by its
/// name as apcsp's file has it, and ending in one newline.
#[gtest]
fn tables_are_sorted_by_name_with_a_blank_line_between() {
    let storage = StorageSpec::new()
        .with_table(TableSpec::<Beta>::new().build())
        .with_table(TableSpec::<Alpha>::new().build())
        .build();
    expect_that!(
        storage.schema(),
        eq("-- alpha\n\
            DEFINE TABLE alpha SCHEMAFULL;\n\
            DEFINE FIELD beta ON TABLE alpha TYPE record<beta> REFERENCE;\n\
            \n\
            -- beta\n\
            DEFINE TABLE beta SCHEMAFULL;\n")
    );
}

/// Sorted by the table's name, not the model's.
#[gtest]
fn a_renamed_table_is_sorted_and_referred_to_by_its_name() {
    let storage = StorageSpec::new()
        .with_table(TableSpec::<Beta>::new().with_name("aardvark").build())
        .with_table(TableSpec::<Alpha>::new().build())
        .build();
    expect_that!(
        storage.schema(),
        eq("-- aardvark\n\
            DEFINE TABLE aardvark SCHEMAFULL;\n\
            \n\
            -- alpha\n\
            DEFINE TABLE alpha SCHEMAFULL;\n\
            DEFINE FIELD beta ON TABLE alpha TYPE record<aardvark> REFERENCE;\n")
    );
}

#[gtest]
fn no_tables_is_an_empty_schema() {
    expect_that!(StorageSpec::new().build().schema(), eq(""));
}

// ----- A field's type (decision AC) ----------------------------------------

/// SurrealDB has sized integer types, but a value stored as one reads back
/// as that size, not as the `int` the walk reads. So every integer is an
/// `int`, with its type's range as an `ASSERT` (the oracle gives `number`,
/// which takes 1.5, for any but `i64`). A `u64` past `i64::MAX` cannot be
/// stored (below, loaded into SurrealDB).
#[derive(Facet, Clone, Debug, PartialEq)]
struct Ints {
    id: Ref<Ints>,
    a: i8,
    b: i16,
    c: i32,
    d: i64,
    e: u8,
    f: u16,
    g: u32,
    h: u64,
    i: usize,
}

#[gtest]
fn every_integer_is_an_int_with_its_types_range() {
    let storage = StorageSpec::new()
        .with_table(TableSpec::<Ints>::new().build())
        .build();
    expect_that!(
        block(&storage, "ints"),
        eq(&lines(&[
            "-- ints",
            "DEFINE TABLE ints SCHEMAFULL;",
            "DEFINE FIELD a ON TABLE ints TYPE int ASSERT $value >= -128 AND $value <= 127;",
            "DEFINE FIELD b ON TABLE ints TYPE int ASSERT $value >= -32768 AND $value <= 32767;",
            "DEFINE FIELD c ON TABLE ints TYPE int ASSERT $value >= -2147483648 AND $value <= \
             2147483647;",
            "DEFINE FIELD d ON TABLE ints TYPE int;",
            "DEFINE FIELD e ON TABLE ints TYPE int ASSERT $value >= 0 AND $value <= 255;",
            "DEFINE FIELD f ON TABLE ints TYPE int ASSERT $value >= 0 AND $value <= 65535;",
            "DEFINE FIELD g ON TABLE ints TYPE int ASSERT $value >= 0 AND $value <= 4294967295;",
            "DEFINE FIELD h ON TABLE ints TYPE int ASSERT $value >= 0;",
            "DEFINE FIELD i ON TABLE ints TYPE int ASSERT $value >= 0;",
        ]))
    );
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Leaves {
    id: Ref<Leaves>,
    flag: bool,
    single: f32,
    double: f64,
    text: Cow<'static, str>,
    at: DateTime<Utc>,
    day: NaiveDate,
    clock: NaiveTime,
    stamp: NaiveDateTime,
}

/// Each as the kind the walk writes it.
#[gtest]
fn every_other_leaf_is_its_kind() {
    let storage = StorageSpec::new()
        .with_table(TableSpec::<Leaves>::new().build())
        .build();
    expect_that!(
        block(&storage, "leaves"),
        eq(&lines(&[
            "-- leaves",
            "DEFINE TABLE leaves SCHEMAFULL;",
            "DEFINE FIELD flag ON TABLE leaves TYPE bool;",
            "DEFINE FIELD single ON TABLE leaves TYPE float;",
            "DEFINE FIELD double ON TABLE leaves TYPE float;",
            r#"DEFINE FIELD text ON TABLE leaves TYPE string ASSERT $value != "";"#,
            "DEFINE FIELD at ON TABLE leaves TYPE datetime;",
            "DEFINE FIELD day ON TABLE leaves TYPE date;",
            "DEFINE FIELD clock ON TABLE leaves TYPE time;",
            "DEFINE FIELD stamp ON TABLE leaves TYPE timestamp;",
        ]))
    );
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Markdown(String);

#[derive(Facet, Clone, Debug, PartialEq)]
struct Wrappers {
    id: Ref<Wrappers>,
    maybe: Option<bool>,
    list: Vec<bool>,
    hashed: HashSet<i64>,
    sorted: BTreeSet<String>,
    triple: [u8; 3],
    boxed: Box<bool>,
    shared: Arc<String>,
    newtype: Markdown,
    nested: Option<Vec<i64>>,
}

/// A list or a set is an `array`, as the walk writes it; a fixed array has
/// its length; a pointer or a newtype is what it holds. What is inside an
/// `array` gets no `ASSERT` (decision AF).
#[gtest]
fn a_wrapper_is_what_it_holds() {
    let storage = StorageSpec::new()
        .with_table(TableSpec::<Wrappers>::new().build())
        .build();
    expect_that!(
        block(&storage, "wrappers"),
        eq(&lines(&[
            "-- wrappers",
            "DEFINE TABLE wrappers SCHEMAFULL;",
            "DEFINE FIELD maybe ON TABLE wrappers TYPE option<bool>;",
            "DEFINE FIELD list ON TABLE wrappers TYPE array<bool>;",
            "DEFINE FIELD hashed ON TABLE wrappers TYPE array<int>;",
            "DEFINE FIELD sorted ON TABLE wrappers TYPE array<string>;",
            "DEFINE FIELD triple ON TABLE wrappers TYPE array<int, 3>;",
            "DEFINE FIELD boxed ON TABLE wrappers TYPE bool;",
            r#"DEFINE FIELD shared ON TABLE wrappers TYPE string ASSERT $value != "";"#,
            r#"DEFINE FIELD newtype ON TABLE wrappers TYPE string ASSERT $value != "";"#,
            "DEFINE FIELD nested ON TABLE wrappers TYPE option<array<int>>;",
        ]))
    );
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Counted {
    counts: HashMap<String, i64>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Maps {
    id: Ref<Maps>,
    plain: HashMap<String, i64>,
    maybe: Option<BTreeMap<String, String>>,
    inside: Counted,
    many: Vec<HashMap<String, bool>>,
}

/// A map is an `object`, and a field holding one anywhere is `FLEXIBLE`:
/// without it, a schemafull table refuses the map's keys, since nothing
/// defines them (below, loaded into SurrealDB). `FLEXIBLE` leaves an object literal
/// around the map as strict as before.
#[gtest]
fn a_field_holding_a_map_is_flexible() {
    let storage = StorageSpec::new()
        .with_table(TableSpec::<Maps>::new().build())
        .build();
    expect_that!(
        block(&storage, "maps"),
        eq(&lines(&[
            "-- maps",
            "DEFINE TABLE maps SCHEMAFULL;",
            "DEFINE FIELD plain ON TABLE maps TYPE object FLEXIBLE;",
            "DEFINE FIELD maybe ON TABLE maps TYPE option<object> FLEXIBLE;",
            "DEFINE FIELD inside ON TABLE maps TYPE {counts: object} FLEXIBLE;",
            "DEFINE FIELD many ON TABLE maps TYPE array<object> FLEXIBLE;",
        ]))
    );
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Inner {
    #[facet(rename = "label")]
    title: String,
    count: u8,
    source: Option<Ref<Source>>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Outer {
    id: Ref<Outer>,
    inner: Inner,
    many: Vec<Inner>,
}

/// An object literal, its keys as stored, in the struct's order. What is
/// inside gets no `ASSERT` and no `REFERENCE`, which SurrealDB refuses on
/// an object (decision AF).
#[gtest]
fn a_struct_is_an_object_literal() {
    let storage = StorageSpec::new()
        .with_table(TableSpec::<Outer>::new().build())
        .with_table(TableSpec::<Source>::new().build())
        .with_table(TableSpec::<Course>::new().build())
        .with_table(TableSpec::<Department>::new().build())
        .build();
    expect_that!(
        field(&storage, "outer", "inner"),
        eq(
            "DEFINE FIELD inner ON TABLE outer TYPE {label: string, count: int, source: \
            option<record<source>>};"
        )
    );
    expect_that!(
        field(&storage, "outer", "many"),
        eq(
            "DEFINE FIELD many ON TABLE outer TYPE array<{label: string, count: int, source: \
            option<record<source>>}>;"
        )
    );
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Comment {
    text: String,
    replies: Vec<Comment>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Thread {
    id: Ref<Thread>,
    root: Comment,
}

/// A type holding itself has no literal type: inside itself it is an
/// `object`, whose keys nothing defines, so the field is `FLEXIBLE`.
#[gtest]
fn a_struct_holding_itself_is_an_object_inside_itself() {
    let storage = StorageSpec::new()
        .with_table(TableSpec::<Thread>::new().build())
        .build();
    expect_that!(
        field(&storage, "thread", "root"),
        eq(
            "DEFINE FIELD root ON TABLE thread TYPE {text: string, replies: array<object>} \
            FLEXIBLE;"
        )
    );
}

#[derive(Facet, Clone, Debug, PartialEq)]
#[repr(u8)]
enum Size {
    Small,
    #[facet(rename = "XL")]
    Large,
}

#[derive(Facet, Clone, Debug, PartialEq)]
#[repr(u8)]
enum Figure {
    Dot,
    Circle(f64),
    Rect { w: f64, h: f64 },
}

#[derive(Facet, Clone, Debug, PartialEq)]
#[facet(tag = "t", content = "c")]
#[repr(u8)]
enum Step {
    Stop,
    Go(u32),
}

#[derive(Facet, Clone, Debug, PartialEq)]
#[facet(tag = "kind")]
#[repr(u8)]
enum Policy {
    Never,
    Late { percent: f64 },
}

#[derive(Facet, Clone, Debug, PartialEq)]
#[repr(u8)]
enum Owner {
    Course(Ref<Course>),
    Source(Ref<Source>),
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Enums {
    id: Ref<Enums>,
    size: Size,
    figure: Figure,
    step: Step,
    policy: Policy,
    owner: Owner,
    maybe_owner: Option<Owner>,
}

fn enums() -> Storage {
    StorageSpec::new()
        .with_table(TableSpec::<Enums>::new().build())
        .with_table(TableSpec::<Source>::new().build())
        .with_table(TableSpec::<Course>::new().build())
        .with_table(TableSpec::<Department>::new().build())
        .build()
}

/// Each variant's stored name, as a literal.
#[gtest]
fn a_unit_only_enum_is_a_union_of_its_names() {
    expect_that!(
        field(&enums(), "enums", "size"),
        eq("DEFINE FIELD size ON TABLE enums TYPE 'Small' | 'XL';")
    );
}

/// The oracle's type for an enum with data was wrong, so apcsp declared
/// `object FLEXIBLE`; Ithell gives each variant its object literal, a unit
/// variant's payload the empty object the walk writes.
#[gtest]
fn an_enum_with_data_is_a_union_of_object_literals() {
    let storage = enums();
    expect_that!(
        field(&storage, "enums", "figure"),
        eq(
            "DEFINE FIELD figure ON TABLE enums TYPE {Dot: {}} | {Circle: float} | {Rect: {w: \
            float, h: float}};"
        )
    );
    expect_that!(
        field(&storage, "enums", "step"),
        eq("DEFINE FIELD step ON TABLE enums TYPE {t: 'Stop', c: {}} | {t: 'Go', c: int};")
    );
    expect_that!(
        field(&storage, "enums", "policy"),
        eq(
            "DEFINE FIELD policy ON TABLE enums TYPE {kind: 'Never'} | {kind: 'Late', percent: \
            float};"
        )
    );
}

#[gtest]
fn an_enum_of_refs_is_a_union_of_records() {
    let storage = enums();
    expect_that!(
        field(&storage, "enums", "owner"),
        eq("DEFINE FIELD owner ON TABLE enums TYPE record<course> | record<source> REFERENCE;")
    );
    expect_that!(
        field(&storage, "enums", "maybe_owner"),
        eq(
            "DEFINE FIELD maybe_owner ON TABLE enums TYPE option<record<course> | \
            record<source>> REFERENCE;"
        )
    );
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Refs {
    id: Ref<Refs>,
    one: Ref<Course>,
    maybe: Option<Ref<Course>>,
    many: Vec<Ref<Course>>,
    fixed: [Ref<Course>; 2],
}

/// A `REFERENCE` wherever SurrealDB takes one: on a type holding only
/// records (decision R).
#[gtest]
fn a_field_holding_only_refs_is_a_reference() {
    let storage = StorageSpec::new()
        .with_table(TableSpec::<Refs>::new().build())
        .with_table(TableSpec::<Course>::new().with_name("class").build())
        .with_table(TableSpec::<Department>::new().build())
        .build();
    expect_that!(
        block(&storage, "refs"),
        eq(&lines(&[
            "-- refs",
            "DEFINE TABLE refs SCHEMAFULL;",
            "DEFINE FIELD one ON TABLE refs TYPE record<class> REFERENCE;",
            "DEFINE FIELD maybe ON TABLE refs TYPE option<record<class>> REFERENCE;",
            "DEFINE FIELD many ON TABLE refs TYPE array<record<class>> REFERENCE;",
            "DEFINE FIELD fixed ON TABLE refs TYPE array<record<class>, 2> REFERENCE;",
        ]))
    );
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Pair(i32, i32);

#[derive(Facet, Clone, Debug, PartialEq)]
struct Point {
    x: i32,
    y: i32,
}

fn pair_to_point(pair: &Pair) -> Point {
    Point {
        x: pair.0,
        y: pair.1,
    }
}

#[expect(
    clippy::unnecessary_wraps,
    clippy::needless_pass_by_value,
    reason = "a conversion's read is given the stored value, and returns a `Result`"
)]
fn pair_from_point(point: Point) -> Result<Pair, String> {
    Ok(Pair(point.x, point.y))
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Converted {
    id: Ref<Converted>,
    at: Pair,
    maybe: Option<Pair>,
}

/// A converted type's type is its conversion's (decision AD).
#[gtest]
fn a_converted_type_is_its_conversions_type() {
    let storage = StorageSpec::new()
        .with_table(TableSpec::<Converted>::new().build())
        .with_conversion::<Pair, Point>(pair_to_point, pair_from_point)
        .build();
    expect_that!(
        block(&storage, "converted"),
        eq(&lines(&[
            "-- converted",
            "DEFINE TABLE converted SCHEMAFULL;",
            "DEFINE FIELD at ON TABLE converted TYPE {x: int, y: int};",
            "DEFINE FIELD maybe ON TABLE converted TYPE option<{x: int, y: int}>;",
        ]))
    );
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Named {
    id: Ref<Named>,
    r#type: String,
    #[facet(rename = "first name")]
    first: String,
}

/// A name is escaped as SurrealQL escapes an identifier; a keyword is not.
#[gtest]
fn a_name_is_escaped_where_surrealql_needs_it() {
    let storage = StorageSpec::new()
        .with_table(TableSpec::<Named>::new().with_index("first name").build())
        .build();
    expect_that!(
        block(&storage, "named"),
        eq(&lines(&[
            "-- named",
            "DEFINE TABLE named SCHEMAFULL;",
            r#"DEFINE FIELD type ON TABLE named TYPE string ASSERT $value != "";"#,
            r#"DEFINE FIELD `first name` ON TABLE named TYPE string ASSERT $value != "";"#,
            "DEFINE INDEX `idx_named_first name` ON TABLE named COLUMNS `first name`;",
        ]))
    );
}

// ----- What the declaration says --------------------------------------------

#[derive(Facet, Clone, Debug, PartialEq)]
#[facet(cet_storage::unique_together(a, b))]
struct Declared {
    id: Ref<Declared>,
    a: String,
    #[facet(rename = "bee")]
    b: String,
    #[facet(cet_storage::unique)]
    code: String,
    indexed: i64,
    data: Figure,
    loose: String,
}

fn declared() -> Storage {
    StorageSpec::new()
        .with_table(
            TableSpec::<Declared>::new()
                .with_index("indexed")
                .with_type("data", "object")
                .with_flexible("data")
                .with_type("loose", "any")
                .build(),
        )
        .build()
}

/// `with_type` replaces the type, and only the type: the `ASSERT`s still
/// come from the Rust type, which is what the walk writes.
#[gtest]
fn with_type_replaces_the_type() {
    let storage = declared();
    expect_that!(
        field(&storage, "declared", "data"),
        eq("DEFINE FIELD data ON TABLE declared TYPE object FLEXIBLE;")
    );
    expect_that!(
        field(&storage, "declared", "loose"),
        eq(r#"DEFINE FIELD loose ON TABLE declared TYPE any ASSERT $value != "";"#)
    );
}

/// `unique_together` first, in the order written, then each field's own
/// index in the struct's order; every name as stored (decision AE).
#[gtest]
fn indexes_come_in_the_oracles_order() {
    expect_that!(
        indexes(&declared(), "declared"),
        elements_are![
            eq("DEFINE INDEX uq_declared_a_bee ON TABLE declared COLUMNS a, bee UNIQUE;"),
            eq("DEFINE INDEX uq_declared_code ON TABLE declared COLUMNS code UNIQUE;"),
            eq("DEFINE INDEX idx_declared_indexed ON TABLE declared COLUMNS indexed;"),
        ]
    );
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Links {
    id: Ref<Links>,
    a: Ref<Course>,
    b: Option<Ref<Course>>,
    c: Vec<Ref<Course>>,
    d: Ref<Course>,
    e: Option<Ref<Course>>,
}

#[gtest]
fn on_delete_follows_reference() {
    let storage = StorageSpec::new()
        .with_table(
            TableSpec::<Links>::new()
                .with_on_delete("a", OnDelete::Reject)
                .with_on_delete("b", OnDelete::Unset)
                .with_on_delete("c", OnDelete::Cascade)
                .with_on_delete("d", OnDelete::Ignore)
                .with_on_delete(
                    "e",
                    OnDelete::Then("{ UPDATE $this SET b = NONE }".to_string()),
                )
                .build(),
        )
        .with_table(TableSpec::<Course>::new().build())
        .with_table(TableSpec::<Department>::new().build())
        .build();
    expect_that!(
        block(&storage, "links"),
        eq(&lines(&[
            "-- links",
            "DEFINE TABLE links SCHEMAFULL;",
            "DEFINE FIELD a ON TABLE links TYPE record<course> REFERENCE ON DELETE REJECT;",
            "DEFINE FIELD b ON TABLE links TYPE option<record<course>> REFERENCE ON DELETE UNSET;",
            "DEFINE FIELD c ON TABLE links TYPE array<record<course>> REFERENCE ON DELETE \
             CASCADE;",
            "DEFINE FIELD d ON TABLE links TYPE record<course> REFERENCE ON DELETE IGNORE;",
            "DEFINE FIELD e ON TABLE links TYPE option<record<course>> REFERENCE ON DELETE THEN \
             { UPDATE $this SET b = NONE };",
        ]))
    );
}

// ----- `ASSERT` (decision AE) ------------------------------------------------

#[derive(Facet, Clone, Debug, PartialEq)]
struct Bounded {
    id: Ref<Bounded>,
    #[facet(cet::min = -40, cet::max = 60)]
    temperature: i32,
    #[facet(cet::min = 1)]
    seats: u8,
    #[facet(cet::max = 10)]
    small: u64,
    #[facet(cet::min = 1)]
    maybe: Option<u32>,
    #[facet(cet::min = 1.5)]
    ratio: f64,
    #[facet(cet::max = 9)]
    capped: i64,
}

/// A `cet::min` replaces the integer type's lowest value, and a `cet::max`
/// its highest, since a bound is a value of the type. The bound is written
/// by the walk and printed as SurrealQL.
#[gtest]
fn min_and_max_are_asserted() {
    let storage = StorageSpec::new()
        .with_table(TableSpec::<Bounded>::new().build())
        .build();
    expect_that!(
        block(&storage, "bounded"),
        eq(&lines(&[
            "-- bounded",
            "DEFINE TABLE bounded SCHEMAFULL;",
            "DEFINE FIELD temperature ON TABLE bounded TYPE int ASSERT $value >= -40 AND $value \
             <= 60;",
            "DEFINE FIELD seats ON TABLE bounded TYPE int ASSERT $value >= 1 AND $value <= 255;",
            "DEFINE FIELD small ON TABLE bounded TYPE int ASSERT $value >= 0 AND $value <= 10;",
            "DEFINE FIELD maybe ON TABLE bounded TYPE option<int> ASSERT $value IS NONE OR \
             ($value >= 1 AND $value <= 4294967295);",
            "DEFINE FIELD ratio ON TABLE bounded TYPE float ASSERT $value >= 1.5f;",
            "DEFINE FIELD capped ON TABLE bounded TYPE int ASSERT $value <= 9;",
        ]))
    );
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Measured {
    id: Ref<Measured>,
    #[facet(cet::min_length = 3, cet::max_length = 30, cet::pattern = "[a-z]+")]
    slug: String,
    #[facet(cet::max_length = 30)]
    nickname: Option<String>,
    note: Option<String>,
    #[facet(cet::min_items = 1, cet::max_items = 5)]
    tags: Vec<String>,
    #[facet(cet::max_items = 2)]
    maybe_tags: Option<BTreeSet<String>>,
    contact: Option<Email>,
}

/// Text is not empty, then its lengths, in characters as cet counts them
/// (the tests that load the schema show `string::len` agrees); `pattern` is the app's
/// (decision F). An `Option`'s parts hold only when it is not `NONE`.
#[gtest]
fn text_and_collections_are_asserted() {
    let storage = StorageSpec::new()
        .with_table(TableSpec::<Measured>::new().build())
        .build();
    expect_that!(
        block(&storage, "measured"),
        eq(&lines(&[
            "-- measured",
            "DEFINE TABLE measured SCHEMAFULL;",
            r#"DEFINE FIELD slug ON TABLE measured TYPE string ASSERT $value != "" AND string::len($value) >= 3 AND string::len($value) <= 30;"#,
            r#"DEFINE FIELD nickname ON TABLE measured TYPE option<string> ASSERT $value IS NONE OR ($value != "" AND string::len($value) <= 30);"#,
            r#"DEFINE FIELD note ON TABLE measured TYPE option<string> ASSERT $value IS NONE OR $value != "";"#,
            "DEFINE FIELD tags ON TABLE measured TYPE array<string> ASSERT array::len($value) >= \
             1 AND array::len($value) <= 5;",
            "DEFINE FIELD maybe_tags ON TABLE measured TYPE option<array<string>> ASSERT $value \
             IS NONE OR array::len($value) <= 2;",
            "DEFINE FIELD contact ON TABLE measured TYPE option<string> ASSERT $value IS NONE OR \
             string::is_email($value);",
        ]))
    );
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Window {
    id: Ref<Window>,
    opens: Option<DateTime<Utc>>,
    closes: Option<DateTime<Utc>>,
    title: String,
    nickname: Option<String>,
}

/// The declaration's `with_assert` comes last, as written when it is
/// alone, in parentheses after Ithell's own; it is never wrapped in the
/// `Option`'s `$value IS NONE OR`.
#[gtest]
fn with_assert_comes_last() {
    let storage = StorageSpec::new()
        .with_table(
            TableSpec::<Window>::new()
                .with_assert(
                    "closes",
                    "$value IS NONE OR $this.opens IS NONE OR $value > $this.opens",
                )
                .with_assert("title", "string::len($value) < 80")
                .with_assert("nickname", "$value != 'admin'")
                .build(),
        )
        .build();
    expect_that!(
        block(&storage, "window"),
        eq(&lines(&[
            "-- window",
            "DEFINE TABLE window SCHEMAFULL;",
            "DEFINE FIELD opens ON TABLE window TYPE option<datetime>;",
            "DEFINE FIELD closes ON TABLE window TYPE option<datetime> ASSERT $value IS NONE OR \
             $this.opens IS NONE OR $value > $this.opens;",
            r#"DEFINE FIELD title ON TABLE window TYPE string ASSERT $value != "" AND (string::len($value) < 80);"#,
            r#"DEFINE FIELD nickname ON TABLE window TYPE option<string> ASSERT ($value IS NONE OR $value != "") AND ($value != 'admin');"#,
        ]))
    );
}

// ----- Loaded into SurrealDB (decision AH) -----------------------------------

/// The embedded engine's stack, in a debug build, outgrows the 2 MiB a test
/// thread has.
const STACK: usize = 64 * 1024 * 1024;

/// A statement for [`run`], with `$value` bound if `value` is given.
struct Statement {
    sql: String,
    value: Option<Value>,
}

fn query(sql: &str) -> Statement {
    Statement {
        sql: sql.to_string(),
        value: None,
    }
}

/// `CREATE table CONTENT value`.
fn create_value(table: &str, value: Value) -> Statement {
    Statement {
        sql: format!("CREATE {table} CONTENT $value"),
        value: Some(value),
    }
}

/// `model`, written by the walk, created in `table`.
fn create<T: Facet<'static>>(storage: &Storage, table: &str, model: &T) -> Statement {
    create_value(table, storage.to_value(model).expect("the walk writes it"))
}

/// Load `schema` into a new in-memory database, panicking if SurrealDB
/// refuses any of it; then run `statements` in order, giving what each returned,
/// or SurrealDB's message if it was refused.
fn run(schema: &str, statements: Vec<Statement>) -> Vec<std::result::Result<Value, String>> {
    let schema = schema.to_string();
    let thread = std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("a runtime");
            runtime.block_on(async move {
                let db = Surreal::new::<Mem>(())
                    .await
                    .expect("an in-memory database");
                db.use_ns("test").use_db("test").await.expect("a database");
                let mut response = db.query(&schema).await.expect("the schema parses");
                for index in 0..response.num_statements() {
                    if let Err(error) = response.take::<Value>(index) {
                        panic!("SurrealDB refused statement {index} of:\n{schema}\n{error}");
                    }
                }
                let mut outcomes = Vec::new();
                for step in statements {
                    let mut query = db.query(step.sql);
                    if let Some(value) = step.value {
                        query = query.bind(("value", value));
                    }
                    outcomes.push(match query.await {
                        Ok(mut response) => response.take::<Value>(0).map_err(|e| e.to_string()),
                        Err(error) => Err(error.to_string()),
                    });
                }
                outcomes
            })
        })
        .expect("a thread");
    thread
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

/// The one record a `CREATE` gives back.
fn only(value: Value) -> Value {
    match value {
        Value::Array(records) => records.into_inner().into_iter().next().expect("a record"),
        other => other,
    }
}

/// `model`, stored in `table` by the walk, as SurrealDB gives it back and
/// the walk reads it; or SurrealDB's message.
fn stored<T: Facet<'static>>(
    storage: &Storage,
    table: &str,
    model: &T,
) -> std::result::Result<T, String> {
    let created = run(&storage.schema(), vec![create(storage, table, model)]).remove(0)?;
    storage
        .from_value::<T>(only(created))
        .map_err(|error| error.to_string())
}

/// What SurrealDB says when `value` is created in `table`, or what it
/// stored if it took it.
fn create_raw(storage: &Storage, table: &str, value: Value) -> std::result::Result<Value, String> {
    run(&storage.schema(), vec![create_value(table, value)]).remove(0)
}

/// `value`, an object, with `key` set to `to`.
fn with(value: Value, key: &str, to: Value) -> Value {
    let Value::Object(mut object) = value else {
        panic!("not an object: {value:?}");
    };
    object.insert(key, to);
    Value::Object(object)
}

fn one() -> Ref<Course> {
    Ref::new("c1")
}

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).expect("a date")
}

fn time(h: u32, m: u32, s: u32) -> NaiveTime {
    NaiveTime::from_hms_opt(h, m, s).expect("a time")
}

fn links_storage() -> Storage {
    StorageSpec::new()
        .with_table(
            TableSpec::<Links>::new()
                .with_on_delete("a", OnDelete::Reject)
                .with_on_delete("b", OnDelete::Unset)
                .with_on_delete("c", OnDelete::Cascade)
                .with_on_delete("d", OnDelete::Ignore)
                .with_on_delete(
                    "e",
                    OnDelete::Then("{ UPDATE $this SET b = NONE }".to_string()),
                )
                .build(),
        )
        .with_table(TableSpec::<Course>::new().build())
        .with_table(TableSpec::<Department>::new().build())
        .build()
}

fn alone<M: Facet<'static>>() -> Storage {
    StorageSpec::new()
        .with_table(TableSpec::<M>::new().build())
        .build()
}

/// Every schema in this file, apcsp's included.
#[gtest]
fn surrealdb_accepts_every_schema_here() {
    let window = StorageSpec::new()
        .with_table(
            TableSpec::<Window>::new()
                .with_assert(
                    "closes",
                    "$value IS NONE OR $this.opens IS NONE OR $value > $this.opens",
                )
                .with_assert("title", "string::len($value) < 80")
                .with_assert("nickname", "$value != 'admin'")
                .build(),
        )
        .build();
    let named = StorageSpec::new()
        .with_table(TableSpec::<Named>::new().with_index("first name").build())
        .build();
    let converted = StorageSpec::new()
        .with_table(TableSpec::<Converted>::new().build())
        .with_conversion::<Pair, Point>(pair_to_point, pair_from_point)
        .build();
    for storage in [
        apcsp(),
        points_storage(),
        enums(),
        declared(),
        links_storage(),
        window,
        named,
        converted,
        alone::<Ints>(),
        alone::<Leaves>(),
        alone::<Wrappers>(),
        alone::<Maps>(),
        alone::<Thread>(),
        alone::<Bounded>(),
        alone::<Measured>(),
    ] {
        expect_that!(run(&storage.schema(), Vec::new()), is_empty());
    }
}

fn ints() -> Ints {
    Ints {
        id: Ref::new("one"),
        a: i8::MIN,
        b: i16::MAX,
        c: i32::MIN,
        d: i64::MIN,
        e: u8::MAX,
        f: u16::MAX,
        g: u32::MAX,
        h: u64::try_from(i64::MAX).expect("fits"),
        i: 0,
    }
}

/// What the walk writes passes, and the walk reads back what SurrealDB
/// gives: each type at the edges of its range, and each kind of leaf.
#[gtest]
fn what_the_walk_writes_is_stored_and_read_back() {
    let ints = ints();
    expect_that!(stored(&alone::<Ints>(), "ints", &ints), ok(eq(&ints)));
    let leaves = Leaves {
        id: Ref::new("one"),
        flag: true,
        single: 1.5,
        double: -2.25,
        text: Cow::Borrowed("text"),
        at: DateTime::from_timestamp(1_700_000_000, 0).expect("a datetime"),
        day: date(2026, 12, 7),
        clock: time(9, 30, 0),
        stamp: date(2026, 12, 7).and_time(time(9, 30, 0)),
    };
    expect_that!(
        stored(&alone::<Leaves>(), "leaves", &leaves),
        ok(eq(&leaves))
    );
    let wrappers = Wrappers {
        id: Ref::new("one"),
        maybe: None,
        list: vec![true, false],
        hashed: HashSet::from([1, 2]),
        sorted: BTreeSet::from(["a".to_string(), "b".to_string()]),
        triple: [1, 2, 3],
        boxed: Box::new(true),
        shared: Arc::new("shared".to_string()),
        newtype: Markdown("*md*".to_string()),
        nested: Some(vec![1]),
    };
    expect_that!(
        stored(&alone::<Wrappers>(), "wrappers", &wrappers),
        ok(eq(&wrappers))
    );
}

/// A map keeps its keys, because the field is `FLEXIBLE`; so does a type
/// holding itself, past its first level.
#[gtest]
fn a_map_keeps_its_keys() {
    let maps = Maps {
        id: Ref::new("one"),
        plain: HashMap::from([("a".to_string(), 1)]),
        maybe: Some(BTreeMap::from([("b".to_string(), "c".to_string())])),
        inside: Counted {
            counts: HashMap::from([("d".to_string(), 2)]),
        },
        many: vec![HashMap::from([("e".to_string(), true)])],
    };
    expect_that!(stored(&alone::<Maps>(), "maps", &maps), ok(eq(&maps)));
    let thread = Thread {
        id: Ref::new("one"),
        root: Comment {
            text: "first".to_string(),
            replies: vec![Comment {
                text: "second".to_string(),
                replies: vec![Comment {
                    text: "third".to_string(),
                    replies: Vec::new(),
                }],
            }],
        },
    };
    expect_that!(
        stored(&alone::<Thread>(), "thread", &thread),
        ok(eq(&thread))
    );
}

#[gtest]
fn every_enum_form_is_stored_and_read_back() {
    let storage = enums();
    for (size, figure, step, policy) in [
        (Size::Small, Figure::Dot, Step::Stop, Policy::Never),
        (
            Size::Large,
            Figure::Circle(1.5),
            Step::Go(3),
            Policy::Late { percent: 10.0 },
        ),
        (
            Size::Large,
            Figure::Rect { w: 1.0, h: 2.0 },
            Step::Go(0),
            Policy::Never,
        ),
    ] {
        let model = Enums {
            id: Ref::new("one"),
            size,
            figure,
            step,
            policy,
            owner: Owner::Course(one()),
            maybe_owner: Some(Owner::Source(Ref::new("s1"))),
        };
        expect_that!(stored(&storage, "enums", &model), ok(eq(&model)));
    }
}

#[gtest]
fn apcsps_models_are_stored_and_read_back() {
    let storage = apcsp();
    let student = Student {
        id: Ref::new("one"),
        jcps_id: "123".to_string(),
        graduation_year: 2030,
        language: Language::Unknown("haw".to_string()),
        date_of_birth: date(2012, 3, 4),
        magnet: Magnet::Ypas,
    };
    expect_that!(stored(&storage, "student", &student), ok(eq(&student)));
    let question = Question {
        id: Ref::new("one"),
        name: "Q1".to_string(),
        source: Ref::new("s1"),
        data: QuestionData::TrueFalse {
            text: "True?".to_string(),
            answer: true,
        },
    };
    expect_that!(stored(&storage, "question", &question), ok(eq(&question)));
    let converted = StorageSpec::new()
        .with_table(TableSpec::<Converted>::new().build())
        .with_conversion::<Pair, Point>(pair_to_point, pair_from_point)
        .build();
    let model = Converted {
        id: Ref::new("one"),
        at: Pair(1, -2),
        maybe: None,
    };
    expect_that!(stored(&converted, "converted", &model), ok(eq(&model)));
}

/// The walk writes a `u64` past `i64::MAX` as a decimal, as the oracle
/// does, and `TYPE int` refuses it: such a value cannot be stored. Listed
/// in "Not converted or enforced yet".
#[gtest]
fn a_u64_past_i64_max_is_refused() {
    let ints = Ints {
        h: u64::MAX,
        ..ints()
    };
    expect_that!(
        stored(&alone::<Ints>(), "ints", &ints),
        err(contains_substring("Expected `int`"))
    );
}

#[gtest]
fn an_integer_outside_its_types_range_is_refused() {
    let storage = alone::<Ints>();
    let value = with(storage.to_value(&ints()).unwrap(), "e", Value::from_t(256));
    expect_that!(
        create_raw(&storage, "ints", value),
        err(contains_substring(
            "but field must conform to: $value >= 0 AND $value <= 255"
        ))
    );
}

fn measured() -> Measured {
    Measured {
        id: Ref::new("one"),
        slug: "slug".to_string(),
        nickname: None,
        note: None,
        tags: vec!["a".to_string()],
        maybe_tags: None,
        contact: None,
    }
}

#[gtest]
fn empty_text_is_refused() {
    let storage = alone::<Measured>();
    expect_that!(stored(&storage, "measured", &measured()), ok(anything()));
    let empty = Measured {
        note: Some(String::new()),
        ..measured()
    };
    expect_that!(
        stored(&storage, "measured", &empty),
        err(contains_substring("for field `note`"))
    );
}

#[gtest]
fn cets_constraints_are_enforced() {
    let storage = alone::<Measured>();
    let short = Measured {
        slug: "ab".to_string(),
        ..measured()
    };
    expect_that!(
        stored(&storage, "measured", &short),
        err(contains_substring("for field `slug`"))
    );
    let untagged = Measured {
        tags: Vec::new(),
        ..measured()
    };
    expect_that!(
        stored(&storage, "measured", &untagged),
        err(contains_substring("for field `tags`"))
    );
    let bounded = alone::<Bounded>();
    let model = Bounded {
        id: Ref::new("one"),
        temperature: 20,
        seats: 1,
        small: 10,
        maybe: None,
        ratio: 1.5,
        capped: 9,
    };
    expect_that!(stored(&bounded, "bounded", &model), ok(eq(&model)));
    for (bad, field) in [
        (
            Bounded {
                seats: 0,
                ..model.clone()
            },
            "seats",
        ),
        (
            Bounded {
                maybe: Some(0),
                ..model.clone()
            },
            "maybe",
        ),
        (
            Bounded {
                ratio: 1.0,
                ..model.clone()
            },
            "ratio",
        ),
        (
            Bounded {
                temperature: 61,
                ..model.clone()
            },
            "temperature",
        ),
    ] {
        expect_that!(
            stored(&bounded, "bounded", &bad),
            err(contains_substring(format!("for field `{field}`")))
        );
    }
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Word {
    id: Ref<Word>,
    #[facet(cet::max_length = 5)]
    word: String,
}

/// cet counts a length in `char`s, and so does `string::len`, combining
/// marks and modifiers each one.
#[gtest]
fn string_len_counts_as_cet_does() {
    let storage = alone::<Word>();
    for word in ["héllo", "héllo!", "👍🏽👍🏽", "👍🏽👍🏽👍🏽", "e\u{301}e\u{301}e"]
    {
        let model = Word {
            id: Ref::new("one"),
            word: word.to_string(),
        };
        let fits = word.chars().count() <= 5;
        expect_that!(
            stored(&storage, "word", &model).is_ok(),
            eq(fits),
            "{word:?}, {} chars",
            word.chars().count()
        );
    }
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Contact {
    id: Ref<Contact>,
    email: Email,
}

/// The addresses people have, cet takes and so does `string::is_email`.
#[gtest]
fn surrealdb_takes_the_emails_cet_takes() {
    let storage = alone::<Contact>();
    for address in [
        "a@b",
        "ada@example.org",
        "first.last+tag@sub.example.co.uk",
        "!#$%&'*+/=?^_`{|}~-@example.org",
        "a@1b.c",
        "a@b-c.d",
        "UPPER@EXAMPLE.ORG",
        "a@xn--bcher-kva.example",
    ] {
        let contact = Contact {
            id: Ref::new("one"),
            email: Email::new(address).expect("cet takes it"),
        };
        expect_that!(
            stored(&storage, "contact", &contact),
            ok(eq(&contact)),
            "{address}"
        );
    }
}

/// But not all: HTML's rule, which cet's is, takes a last label that is
/// all digits, and a local part with a dot at either end or two together,
/// and `string::is_email` refuses them. Such an address passes a form and
/// is refused when saved. Kept so (`ITHELL_DECISIONS`, "What building box 6
/// found" 9): SurrealDB's rule is the closer to the RFCs.
#[gtest]
fn surrealdb_refuses_some_emails_cet_takes() {
    let storage = alone::<Contact>();
    for address in ["a@1", "a@b.1", "x@1.2.3.4", ".a@b.c", "a.@b.c", "a..b@c.d"] {
        let contact = Contact {
            id: Ref::new("one"),
            email: Email::new(address).expect("cet takes it"),
        };
        expect_that!(
            stored(&storage, "contact", &contact),
            err(contains_substring("string::is_email($value)")),
            "{address}"
        );
    }
}

/// SurrealDB takes some addresses cet does not, so one written by other
/// means than the walk is refused when read.
#[gtest]
fn surrealdb_takes_some_emails_cet_does_not() {
    let storage = alone::<Contact>();
    for address in [r#""a b"@c.d"#, "a@[1.2.3.4]", "a@b.c."] {
        expect_that!(Email::new(address).is_err(), eq(true), "{address}");
        let value = Value::Object(surrealdb_types::object! {
            id: RecordId::new("contact", "one"),
            email: address.to_string(),
        });
        let created = create_raw(&storage, "contact", value);
        expect_that!(created, ok(anything()), "{address}");
        expect_that!(
            storage.from_value::<Contact>(only(created.unwrap())),
            err(displays_as(ends_with("is not an email address"))),
            "{address}"
        );
    }
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Handle {
    id: Ref<Handle>,
    #[facet(cet_storage::unique)]
    handle: Option<String>,
}

/// So a unique `Option` may be `None` on any number of records.
#[gtest]
fn a_unique_index_takes_two_nones() {
    let storage = alone::<Handle>();
    let handle = |key: &str, handle: Option<&str>| {
        create(
            &storage,
            "handle",
            &Handle {
                id: Ref::new(key),
                handle: handle.map(str::to_string),
            },
        )
    };
    let outcomes = run(
        &storage.schema(),
        vec![
            handle("a", None),
            handle("b", None),
            handle("c", Some("x")),
            handle("d", Some("x")),
        ],
    );
    expect_that!(
        outcomes,
        elements_are![
            ok(anything()),
            ok(anything()),
            ok(anything()),
            err(contains_substring("already contains 'x'"))
        ]
    );
}

#[gtest]
fn on_delete_reject_refuses_the_delete() {
    let storage = apcsp();
    let outcomes = run(
        &storage.schema(),
        vec![
            create(
                &storage,
                "department",
                &Department {
                    id: Ref::new("d1"),
                    name: "Math".to_string(),
                },
            ),
            create(
                &storage,
                "course",
                &Course {
                    id: Ref::new("c1"),
                    name: "CSP".to_string(),
                    master_number: "1".to_string(),
                    department: Ref::new("d1"),
                },
            ),
            create(
                &storage,
                "source",
                &Source {
                    id: Ref::new("s1"),
                    name: "Unknown".to_string(),
                    parent: SourceParent::Course(Ref::new("c1")),
                },
            ),
            query("DELETE course:c1"),
        ],
    );
    expect_that!(outcomes[3], err(anything()));
}

/// An object literal and a literal union are as strict as the walk's
/// reading: a key or a name the type does not have is refused.
#[gtest]
fn literal_types_are_strict() {
    let storage = enums();
    let model = Enums {
        id: Ref::new("one"),
        size: Size::Small,
        figure: Figure::Dot,
        step: Step::Stop,
        policy: Policy::Never,
        owner: Owner::Course(one()),
        maybe_owner: None,
    };
    let value = storage.to_value(&model).unwrap();
    expect_that!(
        create_raw(
            &storage,
            "enums",
            with(value.clone(), "size", Value::from_t("Medium".to_string()))
        ),
        err(contains_substring("for field `size`"))
    );
    let rect = Value::Object(surrealdb_types::object! {
        Rect: surrealdb_types::object! { w: 1.0, h: 2.0, d: 3.0 },
    });
    expect_that!(
        create_raw(&storage, "enums", with(value, "figure", rect)),
        err(contains_substring("for field `figure`"))
    );
}

#[gtest]
fn with_assert_is_enforced() {
    let storage = StorageSpec::new()
        .with_table(
            TableSpec::<Window>::new()
                .with_assert(
                    "closes",
                    "$value IS NONE OR $this.opens IS NONE OR $value > $this.opens",
                )
                .build(),
        )
        .build();
    let at = |seconds| Some(DateTime::from_timestamp(seconds, 0).expect("a datetime"));
    let window = Window {
        id: Ref::new("one"),
        opens: at(2_000),
        closes: at(3_000),
        title: "Exam".to_string(),
        nickname: None,
    };
    expect_that!(stored(&storage, "window", &window), ok(eq(&window)));
    let backwards = Window {
        closes: at(1_000),
        ..window
    };
    expect_that!(
        stored(&storage, "window", &backwards),
        err(contains_substring("for field `closes`"))
    );
}

// ----- Edges, loaded into SurrealDB (decisions AV and AW) --------------------
//
// What the probe of 2026-12-09 found (ITHELL_DECISIONS "Box 8"), pinned, so a
// SurrealDB upgrade that changes it fails here.

#[derive(Facet, Clone, Debug, PartialEq)]
struct Node {
    id: Ref<Node>,
    open: bool,
}

#[derive(Facet, Clone, Debug, PartialEq)]
struct Leaf {
    id: Ref<Leaf>,
}

#[derive(Facet, Clone, Debug, PartialEq)]
#[repr(u8)]
enum Target {
    Node(Ref<Node>),
    Leaf(Ref<Leaf>),
}

/// An edge from an open `Node` to a `Node` or a `Leaf`.
#[derive(Facet, Clone, Debug, PartialEq)]
struct Points {
    id: Ref<Points>,
    weight: u8,
    #[facet(rename = "in")]
    from: Ref<Node>,
    #[facet(rename = "out")]
    to: Target,
}

fn points_storage() -> Storage {
    StorageSpec::new()
        .with_table(TableSpec::<Node>::new().build())
        .with_table(TableSpec::<Leaf>::new().build())
        .with_table(
            TableSpec::<Points>::new()
                .relation()
                .enforced()
                .with_assert("in", "$value.open = true")
                .build(),
        )
        .build()
}

fn ends() -> Vec<Statement> {
    vec![
        query("CREATE node:open SET open = true"),
        query("CREATE node:shut SET open = false"),
        query("CREATE leaf:z"),
    ]
}

/// What the walk writes for an edge is what `INSERT RELATION` takes, a union
/// end included, and the walk reads back what SurrealDB gives. (`CREATE` is
/// refused on a relation table, so box 9's queries cannot use it.)
#[gtest]
fn an_edge_is_stored_and_read_back() {
    let storage = points_storage();
    let edge = Points {
        id: Ref::new("p1"),
        weight: 3,
        from: Ref::new("open"),
        to: Target::Leaf(Ref::new("z")),
    };
    let value = storage.to_value(&edge).expect("the walk writes it");
    let mut statements = ends();
    statements.push(Statement {
        sql: "INSERT RELATION INTO points $value".to_string(),
        value: Some(value),
    });
    let created = run(&storage.schema(), statements).remove(3);
    let read = created.map(|value| {
        storage
            .from_value::<Points>(only(value))
            .map_err(|error| error.to_string())
    });
    expect_that!(read, ok(ok(eq(&edge))));
}

#[gtest]
fn relate_makes_an_edge_to_either_table_of_a_union() {
    let mut statements = ends();
    statements.push(query("RELATE node:open->points->leaf:z SET weight = 1"));
    statements.push(query("RELATE node:open->points->node:shut SET weight = 1"));
    let outcomes = run(&points_storage().schema(), statements);
    expect_that!(outcomes[3], ok(anything()));
    expect_that!(outcomes[4], ok(anything()));
}

#[gtest]
fn an_enforced_edge_needs_both_ends() {
    let mut statements = ends();
    statements.push(query(
        "RELATE node:open->points->leaf:missing SET weight = 1",
    ));
    let outcomes = run(&points_storage().schema(), statements);
    expect_that!(
        outcomes[3],
        err(contains_substring("'leaf:missing' does not exist"))
    );
}

/// The end's table is checked by `TYPE RELATION`'s `OUT`, enforced or not.
#[gtest]
fn an_end_in_another_table_is_refused() {
    let mut statements = ends();
    statements.push(query("CREATE plain:x SET note = 'x'"));
    statements.push(query("RELATE node:open->points->plain:x SET weight = 1"));
    let outcomes = run(&points_storage().schema(), statements);
    expect_that!(outcomes[4], err(contains_substring("for field `out`")));
}

/// The `ALTER FIELD` holds.
#[gtest]
fn an_ends_assert_is_enforced() {
    let mut statements = ends();
    statements.push(query("RELATE node:shut->points->leaf:z SET weight = 1"));
    let outcomes = run(&points_storage().schema(), statements);
    expect_that!(outcomes[3], err(contains_substring("$value.open = true")));
}

/// Why `on_delete` is refused on an end (AW).
#[gtest]
fn an_edge_goes_with_either_end() {
    let mut statements = ends();
    statements.push(query("RELATE node:open->points->leaf:z SET weight = 1"));
    statements.push(query("DELETE leaf:z"));
    statements.push(query("SELECT * FROM points"));
    let outcomes = run(&points_storage().schema(), statements);
    expect_that!(
        outcomes[5],
        ok(eq(&Value::Array(surrealdb_types::Array::new())))
    );
}

/// `RELATION_PLAN.md` box 3's trap: `TeacherRoom.primary_for` is computed, holds
/// only records, so rule R makes it a `REFERENCE`, and it is `unique`. The
/// oracle had no `REFERENCE`; the database takes it, computes the value, and
/// the index holds, with any number of `NONE`s.
#[gtest]
fn a_computed_reference_on_an_edge_is_unique() {
    let outcomes = run(
        &apcsp().schema(),
        vec![
            query("CREATE teacher:t"),
            query("CREATE teacher:u"),
            query("CREATE room:a SET name = 'a'"),
            query("CREATE room:b SET name = 'b'"),
            query(
                "RELATE teacher:t->teacher_room->room:a SET is_primary = true RETURN VALUE primary_for",
            ),
            query("RELATE teacher:t->teacher_room->room:b SET is_primary = true"),
            query("RELATE teacher:u->teacher_room->room:a SET is_primary = false"),
            query("RELATE teacher:u->teacher_room->room:b SET is_primary = false"),
        ],
    );
    expect_that!(
        outcomes[4],
        ok(eq(&Value::Array(surrealdb_types::Array::from(vec![
            Value::RecordId(RecordId::new("teacher", "t"))
        ]))))
    );
    expect_that!(outcomes[5], err(contains_substring("already contains")));
    expect_that!(outcomes[6], ok(anything()));
    expect_that!(outcomes[7], ok(anything()));
}

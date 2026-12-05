//! Our message, not syn's generic "expected `struct`".
use surreal_table::SurrealTable;

#[derive(Clone, SurrealTable)]
enum Question {
    MultipleChoice,
}

fn main() {}

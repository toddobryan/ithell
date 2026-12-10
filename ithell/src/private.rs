//! What the code `tables!`, `relations!` and `storage!` generate calls. Not public API: a
//! storage crate reaches these only through the macros, so it need not
//! depend on `inventory`, `facet` or `cet` for them.
//!
//! The `const fn`s are evaluated in free `const _` items, which `cargo
//! check` evaluates, so a mistake they find is a compile error at the key
//! that made it (decision AL). They compare names and declaration ids,
//! never `TypeId`s, which a `const fn` cannot compare.

use facet::{Def, Shape, Type, UserType};

pub use crate::linked::Registration;
pub use cet::Ref;
pub use facet::Facet;
pub use inventory;

/// The shape of the field a projection reaches. The closure is never
/// called: it names the field, so a misspelled one is rustc's error, and it
/// gives the field's type, so the field's shape can be read in a `const`.
pub const fn shape_of<M, F: Facet<'static>>(_: fn(&M) -> &F) -> &'static Shape {
    F::SHAPE
}

/// The facet name of the field of `model` whose Rust name is `rust_name`:
/// its `rename`, or else the name itself. `tables!` names a field as Rust
/// does and the builder by its facet name (decision AK).
///
/// # Panics
///
/// If `model` has no such field, which `tables!`'s borrow of the field has
/// already made a compile error.
pub const fn facet_name(model: &'static Shape, rust_name: &str) -> &'static str {
    match field(model, rust_name) {
        Some(field) => field.effective_name(),
        None => panic!("`tables!` named a field its model does not have"),
    }
}

/// Whether `model` has a field whose facet name is `facet_name`: an edge's
/// end, `in` or `out`, whatever its Rust name.
pub const fn has_facet_field(model: &'static Shape, facet_name: &str) -> bool {
    let fields = fields(model);
    let mut i = 0;
    while i < fields.len() {
        if str_eq(fields[i].effective_name(), facet_name) {
            return true;
        }
        i += 1;
    }
    false
}

/// Whether the field of `model` whose Rust name is `rust_name` is an end of
/// an edge: its facet name is `in` or `out`.
pub const fn is_end(model: &'static Shape, rust_name: &str) -> bool {
    match field(model, rust_name) {
        Some(field) => {
            let name = field.effective_name();
            str_eq(name, "in") || str_eq(name, "out")
        }
        None => false,
    }
}

/// `relations!`'s check, when the table is first built, that the end `end`
/// of `model` refers to exactly the models its key names, `written` as the
/// dev wrote them. Compared by `Shape.id`, which a `const` cannot read, so
/// this is not a compile error (decision AS). An end that is not a `Ref` or
/// an enum of them is left to the builder, which refuses it.
///
/// # Panics
///
/// If the end refers to other models, or to more or fewer.
pub fn check_end(model: &'static Shape, end: &str, models: &[&'static Shape], written: &str) {
    let Some(field) = fields(model)
        .iter()
        .find(|field| field.effective_name() == end)
    else {
        return;
    };
    let Ok(targets) = crate::table::end_targets(field.shape()) else {
        return;
    };
    let same = targets.len() == models.len()
        && targets
            .iter()
            .all(|target| models.iter().any(|model| model.id == target.id));
    if !same {
        let found: Vec<String> = targets.iter().map(|target| format!("`{target}`")).collect();
        panic!(
            "`{model}`'s `{end}` refers to {}, but `relations!` says `{end}: {written}`",
            found.join(" or ")
        );
    }
}

/// Whether `model` has a field whose Rust name is `rust_name`.
pub const fn has_field(model: &'static Shape, rust_name: &str) -> bool {
    field(model, rust_name).is_some()
}

/// Whether the field of `model` whose Rust name is `rust_name` has the
/// `cet_storage` key `key` (`computed`, `unique`).
pub const fn has_storage_key(model: &'static Shape, rust_name: &str, key: &str) -> bool {
    let Some(field) = field(model, rust_name) else {
        return false;
    };
    let mut i = 0;
    while i < field.attributes.len() {
        let attr = &field.attributes[i];
        if let Some(ns) = attr.ns
            && str_eq(ns, "cet_storage")
            && str_eq(attr.key, key)
        {
            return true;
        }
        i += 1;
    }
    false
}

/// The Rust name of the first field of `model` that is `cet_storage::computed`
/// and is not in `declared`, the fields `tables!` gives a `computed` key.
pub const fn computed_without_expression(
    model: &'static Shape,
    declared: &[&str],
) -> Option<&'static str> {
    let fields = fields(model);
    let mut i = 0;
    while i < fields.len() {
        let name = fields[i].name;
        if has_storage_key(model, name, "computed") && !contains(declared, name) {
            return Some(name);
        }
        i += 1;
    }
    None
}

/// Whether a field of type `shape` can take `on_delete`: a `Ref`, or an
/// `Option`, list or set of one. An enum passes here, since a `const fn`
/// cannot look into its variants (their field types are behind a function
/// pointer); the builder checks it when the table is built.
pub const fn takes_on_delete(shape: &'static Shape) -> bool {
    if is_ref(shape) {
        return true;
    }
    match shape.def {
        Def::Option(def) => is_ref(def.t),
        Def::List(def) => is_ref(def.t),
        Def::Set(def) => is_ref(def.t),
        _ => matches!(shape.ty, Type::User(UserType::Enum(_))),
    }
}

/// A message for a `const` panic, which cannot format: pieces appended into
/// a buffer, then read back as one `&str`.
#[derive(Debug)]
pub struct Message {
    buf: [u8; 512],
    len: usize,
}

impl Message {
    pub const fn new() -> Self {
        Self {
            buf: [0; 512],
            len: 0,
        }
    }

    /// `self` with `piece` appended; what does not fit is dropped.
    #[must_use]
    pub const fn push(mut self, piece: &str) -> Self {
        let bytes = piece.as_bytes();
        let mut i = 0;
        while i < bytes.len() && self.len < self.buf.len() {
            self.buf[self.len] = bytes[i];
            self.len += 1;
            i += 1;
        }
        self
    }

    pub const fn as_str(&self) -> &str {
        match core::str::from_utf8(self.buf.split_at(self.len).0) {
            Ok(text) => text,
            Err(_) => "(a message cut inside a character)",
        }
    }
}

impl Default for Message {
    fn default() -> Self {
        Self::new()
    }
}

const fn fields(model: &'static Shape) -> &'static [facet::Field] {
    match model.ty {
        Type::User(UserType::Struct(st)) => st.fields,
        _ => &[],
    }
}

const fn field(model: &'static Shape, rust_name: &str) -> Option<&'static facet::Field> {
    let fields = fields(model);
    let mut i = 0;
    while i < fields.len() {
        if str_eq(fields[i].name, rust_name) {
            return Some(&fields[i]);
        }
        i += 1;
    }
    None
}

/// A `cet::Ref`, known by its declaration as `table::ref_target` knows it.
const fn is_ref(shape: &Shape) -> bool {
    shape.decl_id.0 == <Ref<()> as Facet<'static>>::SHAPE.decl_id.0
}

const fn contains(names: &[&str], name: &str) -> bool {
    let mut i = 0;
    while i < names.len() {
        if str_eq(names[i], name) {
            return true;
        }
        i += 1;
    }
    false
}

const fn str_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

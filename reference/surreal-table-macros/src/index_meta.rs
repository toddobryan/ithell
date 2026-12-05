use darling::{
    self, FromMeta,
    util::{PathList, SpannedValue},
};

#[derive(Debug, FromMeta)]
pub(crate) struct IndexMeta {
    #[darling(default)]
    pub name: Option<String>,
    pub fields: SpannedValue<PathList>,
}

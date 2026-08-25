#[derive(Debug, Copy, Clone)]
pub struct MorphemeInventory {
    pub prefixes: &'static [MorphemeEntry],
    pub roots: &'static [MorphemeEntry],
    pub suffixes: &'static [MorphemeEntry],
    pub endings: &'static [MorphemeEntry],
    pub interfixes: &'static [MorphemeEntry],
    pub postfixes: &'static [MorphemeEntry],
}

pub static ZERO_ENDING: MorphemeEntry = MorphemeEntry::new(
    MorphemeKind::Ending,
    "",
    &["zero_ending"],
    MorphemeProductivity::Productive,
);

include!(concat!(env!("OUT_DIR"), "/embedded_morpheme_seed.rs"));

impl MorphemeInventory {
    pub const fn seed() -> Self {
        Self {
            prefixes: PREFIXES,
            roots: ROOTS,
            suffixes: SUFFIXES,
            endings: ENDINGS,
            interfixes: INTERFIXES,
            postfixes: POSTFIXES,
        }
    }

    pub fn is_known_base_start(&self, value: &str) -> bool {
        self.roots
            .iter()
            .filter(|root| root.form.chars().count() >= 2)
            .any(|root| value.starts_with(root.form))
    }
}

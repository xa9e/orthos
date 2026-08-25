macro_rules! morpheme_inventory {
    ($kind:expr, { $($form:literal => ($productivity:expr, [$($tag:literal),* $(,)?])),* $(,)? }) => {
        &[
            $(MorphemeEntry::new($kind, $form, &[$($tag),*], $productivity),)*
        ]
    };
}

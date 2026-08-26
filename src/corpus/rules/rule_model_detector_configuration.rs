impl Rule {
    fn validate_detector_configuration(&self) -> Result<()> {
        let opposition = match &self.detector {
            Detector::NeOppositionBasic { oppositions, .. } => {
                Some(("ne_opposition_basic", oppositions))
            }
            Detector::NeParticipleOppositionExpanded { oppositions, .. } => {
                Some(("ne_participle_opposition_expanded", oppositions))
            }
            _ => None,
        };
        if let Some((kind, oppositions)) = opposition {
            if oppositions.is_empty() {
                anyhow::bail!("{kind} requires at least one opposition pair");
            }
            let mut seen = HashSet::new();
            for value in oppositions {
                let Some((left, right)) = value.split_once("=>") else {
                    anyhow::bail!("invalid {kind} pair `{value}`; expected `left=>right`");
                };
                let left = left.trim();
                let right = right.trim();
                if left.is_empty() || right.is_empty() || right.contains("=>") {
                    anyhow::bail!(
                        "invalid {kind} pair `{value}`; expected one non-empty `left=>right` pair"
                    );
                }
                let left = crate::text::lower_ru(left);
                let right = crate::text::lower_ru(right);
                if left == right {
                    anyhow::bail!("{kind} pair `{value}` must contain distinct lemmas");
                }
                let normalized = if left <= right {
                    (left, right)
                } else {
                    (right, left)
                };
                if !seen.insert(normalized) {
                    anyhow::bail!("duplicate {kind} pair `{value}` including reverse direction");
                }
            }
        }
        Ok(())
    }
}

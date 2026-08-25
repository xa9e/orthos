impl Rule {
    fn validate_detector_configuration(&self) -> Result<()> {
        if let Detector::NeOppositionBasic { oppositions, .. } = &self.detector {
            if oppositions.is_empty() {
                anyhow::bail!("ne_opposition_basic requires at least one opposition pair");
            }
            let mut seen = HashSet::new();
            for value in oppositions {
                let Some((left, right)) = value.split_once("=>") else {
                    anyhow::bail!("invalid ne_opposition_basic pair `{value}`; expected `left=>right`");
                };
                let left = left.trim();
                let right = right.trim();
                if left.is_empty() || right.is_empty() || right.contains("=>") {
                    anyhow::bail!("invalid ne_opposition_basic pair `{value}`; expected one non-empty `left=>right` pair");
                }
                let left = crate::text::lower_ru(left);
                let right = crate::text::lower_ru(right);
                if left == right {
                    anyhow::bail!("ne_opposition_basic pair `{value}` must contain distinct lemmas");
                }
                let normalized = if left <= right { (left, right) } else { (right, left) };
                if !seen.insert(normalized) {
                    anyhow::bail!("duplicate ne_opposition_basic pair `{value}` including reverse direction");
                }
            }
        }
        Ok(())
    }

}

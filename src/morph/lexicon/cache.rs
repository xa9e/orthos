use std::io::{BufRead, Read, Write};

// Bumped whenever the on-disk key space changes; RLM2 keys are ё-folded.
const CACHE_MAGIC: &[u8; 4] = b"RLM2";
const LEGACY_CACHE_MAGIC: &[u8; 4] = b"RLM1";
const CACHE_INDEX_MAGIC: &[u8; 4] = b"RLI3";
const LEGACY_CACHE_INDEX_MAGIC: &[u8; 4] = b"RLI2";
const CACHE_LEMMA_INDEX_MAGIC: &[u8; 4] = b"RLL1";
const CACHE_IO_BUFFER_BYTES: usize = 8 * 1024 * 1024;
// Selective index lookups seek between small records. Reusing the sequential
// 8 MiB buffer there causes severe read amplification after each seek.
const CACHE_RANDOM_IO_BUFFER_BYTES: usize = 4 * 1024;

impl MorphLexicon {
    pub fn save_cache(&self, path: impl AsRef<Path>) -> anyhow::Result<()> {
        let path = path.as_ref();
        let mut file = std::io::BufWriter::with_capacity(
            CACHE_IO_BUFFER_BYTES,
            fs::File::create(path)
                .map_err(|e| anyhow::anyhow!("create cache {}: {}", path.display(), e))?,
        );
        write_compact_cache(&self.entries, &self.metadata, &mut file, path)?;
        Ok(())
    }

    pub fn compile_sorted_tsv_cache(
        input: impl AsRef<Path>,
        output: impl AsRef<Path>,
    ) -> anyhow::Result<(usize, usize)> {
        let input = input.as_ref();
        let output = output.as_ref();
        let scan_metadata = DictionaryMetadata::curated_project(
            "project.sorted_tsv",
            format!("Sorted morphology TSV {}", input.display()),
        );
        let scan = scan_sorted_project_tsv(input, &scan_metadata.source_id)?;
        let source_id = scan
            .source_ids
            .iter()
            .next()
            .filter(|_| scan.source_ids.len() == 1)
            .cloned()
            .unwrap_or_else(|| scan_metadata.source_id.as_str().to_owned());
        let mut metadata = DictionaryMetadata::curated_project(
            source_id,
            format!("Compiled morphology from {}", input.display()),
        );
        metadata.entry_count = Some(scan.analysis_count);
        metadata.has_stress = scan.has_stress;
        if metadata.source_id.as_str() == "opencorpora" {
            metadata.name = "OpenCorpora morphology dictionary".to_owned();
            metadata.attribution = Some("OpenCorpora, CC BY-SA 3.0".to_owned());
        }

        let temp_path = output.with_file_name(format!(
            ".{}.{}.tmp",
            output
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("morph-cache"),
            std::process::id()
        ));
        let write_result = write_sorted_project_tsv_cache(
            input,
            &temp_path,
            scan.form_group_count,
            &metadata,
        );
        if let Err(error) = write_result {
            let _ = fs::remove_file(&temp_path);
            return Err(error);
        }
        fs::rename(&temp_path, output).map_err(|error| {
            anyhow::anyhow!(
                "replace compiled cache {}: {}",
                output.display(),
                error
            )
        })?;
        let _ = fs::remove_file(cache_index_path(output));
        let _ = fs::remove_file(cache_lemma_index_path(output));
        Ok((scan.form_group_count, scan.analysis_count))
    }

    pub fn load_cache(path: impl AsRef<Path>) -> anyhow::Result<Self> {
        let path = path.as_ref();
        let mut file = std::io::BufReader::with_capacity(
            CACHE_IO_BUFFER_BYTES,
            fs::File::open(path)
                .map_err(|e| anyhow::anyhow!("open cache {}: {}", path.display(), e))?,
        );
        read_compact_cache(&mut file, path)
    }

    /// Builds or refreshes the native form and lemma indexes for an RLM2 cache.
    pub fn ensure_cache_indexes(path: impl AsRef<Path>) -> anyhow::Result<()> {
        ensure_compact_cache_indexes(path.as_ref())
    }

    pub fn load_cache_for_forms(
        path: impl AsRef<Path>,
        forms: &BTreeSet<String>,
    ) -> anyhow::Result<Self> {
        let path = path.as_ref();
        let normalized_forms = forms.iter().map(|form| morph_lookup_key(form)).collect::<BTreeSet<_>>();
        if let Ok(Some(indexed)) = read_compact_cache_indexed(path, &normalized_forms) {
            return Ok(indexed);
        }
        if ensure_compact_cache_indexes(path).is_ok()
            && let Ok(Some(indexed)) = read_compact_cache_indexed(path, &normalized_forms)
        {
            return Ok(indexed);
        }
        let mut file = std::io::BufReader::with_capacity(
            CACHE_IO_BUFFER_BYTES,
            fs::File::open(path)
                .map_err(|e| anyhow::anyhow!("open cache {}: {}", path.display(), e))?,
        );
        read_compact_cache_filtered(&mut file, path, Some(&normalized_forms))
    }
}

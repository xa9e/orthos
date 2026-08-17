fn run_tree_document_jobs<T, F>(
    documents: &[(PathBuf, String)],
    jobs: usize,
    operation: &F,
) -> Result<Vec<T>>
where
    T: Send,
    F: Fn(&std::path::Path, &str) -> Result<T> + Sync,
{
    if documents.len() <= 1 || jobs <= 1 {
        return documents
            .iter()
            .map(|(path, text)| operation(path, text))
            .collect();
    }

    use std::sync::atomic::{AtomicUsize, Ordering};

    let workers = jobs.min(documents.len());
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        let handles = (0..workers)
            .map(|_| {
                scope.spawn(|| {
                    let mut local = Vec::new();
                    loop {
                        let index = next.fetch_add(1, Ordering::Relaxed);
                        let Some((path, text)) = documents.get(index) else {
                            break;
                        };
                        local.push((index, operation(path, text)));
                    }
                    local
                })
            })
            .collect::<Vec<_>>();
        let mut indexed = Vec::with_capacity(documents.len());
        for handle in handles {
            match handle.join() {
                Ok(chunk) => indexed.extend(chunk),
                Err(_) => anyhow::bail!("tree document worker panicked"),
            }
        }
        indexed.sort_unstable_by_key(|(index, _)| *index);
        indexed
            .into_iter()
            .map(|(_, result)| result)
            .collect::<Result<Vec<_>>>()
    })
}

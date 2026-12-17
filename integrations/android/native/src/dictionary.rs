//! The only entry point to device morphology is the complete installed cache.
//! No discovery, fallback, on-device index rebuild or production/demo toggle.
use super::*;
use orthos::{MorphAnalyzer, morph::IndexedMorphAnalyzer};
use std::{
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
    time::{Duration, UNIX_EPOCH},
};

const CACHE_BYTES: u64 = 896_119_138;
const MAX_CACHED_FORMS: usize = 256;

struct Engine {
    path: PathBuf,
    checker: Checker,
}

static INSTANCE: OnceLock<Engine> = OnceLock::new();

pub(super) fn checker() -> Result<&'static Checker, &'static str> {
    INSTANCE
        .get()
        .map(|instance| &instance.checker)
        .ok_or("Сначала установите полный словарь OpenCorpora в Orthos.")
}

fn index_stamp(path: &Path, extension: &str, bytes: u64, magic: &[u8; 4]) -> io::Result<Duration> {
    let mut index = File::open(path.with_extension(extension))?;
    let mut header = [0u8; 24];
    index.read_exact(&mut header)?;
    let length = u64::from_le_bytes(header[4..12].try_into().unwrap());
    let seconds = u64::from_le_bytes(header[12..20].try_into().unwrap());
    let nanos = u32::from_le_bytes(header[20..24].try_into().unwrap());
    if &header[..4] != magic
        || index.metadata()?.len() != bytes
        || length != CACHE_BYTES
        || nanos >= 1_000_000_000
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(Duration::new(seconds, nanos))
}

fn open_analyzer(path: &Path, staging: bool) -> io::Result<IndexedMorphAnalyzer> {
    let file = File::open(path)?;
    let form = index_stamp(path, "bincache.idx", 130_683_053, b"RLI3")?;
    let lemma = index_stamp(path, "bincache.lidx", 31_958_975, b"RLL1")?;
    if file.metadata()?.len() != CACHE_BYTES || form != lemma {
        return Err(io::ErrorKind::InvalidData.into());
    }
    if staging {
        // SHA-256 has already been verified in MorphPack. A ZIP timestamp
        // (or Java's millisecond File API) cannot preserve the index identity.
        // Never adjust the timestamp of an existing installation.
        if !path.ends_with("opencorpora-v2.partial/opencorpora.bincache") {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let modified = UNIX_EPOCH
            .checked_add(form)
            .ok_or(io::ErrorKind::InvalidData)?;
        file.set_modified(modified)?;
        file.sync_all()?;
    }
    let analyzer = IndexedMorphAnalyzer::open(path, true, MAX_CACHED_FORMS)
        .map_err(|_| io::ErrorKind::InvalidData)?;
    if !analyzer.has_large_opencorpora() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(analyzer)
}

pub(super) fn initialize(path: &Path, staging: bool) -> bool {
    let Ok(path) = fs::canonicalize(path) else {
        return false;
    };
    if !staging && let Some(instance) = INSTANCE.get() {
        return instance.path == path;
    }
    let Ok(analyzer) = open_analyzer(&path, staging) else {
        return false;
    };
    if staging {
        return true;
    }
    let Ok(corpus) = Corpus::load_embedded() else {
        return false;
    };
    // A failed attempt must not poison future attempts after the user imports.
    INSTANCE
        .get_or_init(|| Engine {
            path: path.clone(),
            checker: Checker::with_morph_analyzer(corpus, analyzer),
        })
        .path
        == path
}

fn dictionary(mut jni: EnvUnowned<'_>, input: JString<'_>, staging: bool) -> jboolean {
    jni.with_env(|env| -> jni::errors::Result<_> {
        if input.is_null() {
            return Ok(false);
        }
        let path = input.try_to_string(env)?;
        Ok(initialize(Path::new(&path), staging))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_orthos_proofreader_NativeProofreader_prepareDictionary<'local>(
    env: EnvUnowned<'local>,
    _class: JClass<'local>,
    path: JString<'local>,
) -> jboolean {
    dictionary(env, path, true)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_orthos_proofreader_NativeProofreader_openDictionary<'local>(
    env: EnvUnowned<'local>,
    _class: JClass<'local>,
    path: JString<'local>,
) -> jboolean {
    dictionary(env, path, false)
}

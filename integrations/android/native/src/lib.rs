//! Offline JNI adapter. No file discovery, shell, remote services or per-user text cache.
use jni::{
    Env, EnvUnowned,
    errors::ThrowRuntimeExAndDefault,
    jni_sig, jni_str,
    objects::{JCharArray, JClass, JString, Reference},
    sys::jboolean,
};
use orthos::{
    CheckOptions, Checker, Corpus, Profile, apply_verified_issue_replacements,
    retain_postcondition_safe_fix_closure,
};
use serde_json::{Value, json};
use std::sync::OnceLock;

const MAX_UNITS: usize = 16_384;
const MAX_ISSUES: usize = 100;
// Bound the number of fallback rechecks made on a live spell-check callback.
const MAX_LIVE_EDITS: usize = 8;
const CHECK_FAILED: &str = "Не удалось проверить текст. Попробуйте другой фрагмент.";
const LONG_INPUT: &str = "Выберите фрагмент покороче (до 16 384 единиц UTF-16).";
const MANY_ISSUES: &str = "Замечаний больше 100. Исправьте текст по частям.";

#[derive(Clone, Copy)]
enum Operation {
    Check,
    Fragment,
    Fix,
}

// Cache rules and bundled demo + curated morphology, never input or results.
// Neither Android entry point needs the large desktop OpenCorpora cache.
fn checker() -> Result<&'static Checker, &'static str> {
    static INSTANCE: OnceLock<Result<Checker, &'static str>> = OnceLock::new();
    INSTANCE
        .get_or_init(|| {
            Corpus::load_embedded()
                .map(Checker::new)
                .map_err(|_| "Не удалось загрузить встроенные правила Orthos.")
        })
        .as_ref()
        .map_err(|&message| message)
}

// Span boundaries are UTF-8 byte offsets in Orthos, UTF-16 indices in Java.
// Invalid interior byte offsets get no mapping, never a rounded index.
fn utf16_boundaries(text: &str) -> Vec<Option<usize>> {
    let mut map = vec![None; text.len() + 1];
    let mut offset = 0;
    for (index, ch) in text.char_indices() {
        map[index] = Some(offset);
        offset += ch.len_utf16();
    }
    map[text.len()] = Some(offset);
    map
}

fn proofread(text: &str, strict: bool, operation: Operation) -> Result<Value, &'static str> {
    let checker = checker()?;
    let mut options = CheckOptions::default();
    if strict {
        options.rule_filter.profile = Profile::Strict;
    }
    if let Operation::Fragment = operation {
        // An editor may send a single word or an unfinished sentence. Do not
        // infer document boundaries; removing these *before* planning also
        // keeps a capitalization fix from competing with a real misspelling.
        for rule in [
            "ru.orthography.sentence_initial_capital",
            "ru.punctuation.sentence_terminal",
        ] {
            options
                .rule_filter
                .exclude_rule_ids
                .insert(rule.parse().map_err(|_| CHECK_FAILED)?);
        }
    }
    let check = |value: &str| checker.check_with_options(value, &options);
    let checked = check(text).map_err(|_| CHECK_FAILED)?;
    let total = checked.issues().len();
    let truncated = total > MAX_ISSUES;

    if let Operation::Fix = operation {
        if truncated {
            return Err(MANY_ISSUES);
        }
        // Follow the CLI's trust, overlap AND re-check policy. Never replay
        // client-side offsets or replace a word merely because it has a hint.
        let plan = apply_verified_issue_replacements(text, checked.checked_issues());
        let fixed = retain_postcondition_safe_fix_closure(text, &checked, plan, check)
            .map_err(|_| CHECK_FAILED)?;
        if fixed.text().encode_utf16().count() > MAX_UNITS {
            return Err(LONG_INPUT);
        }
        return Ok(json!({
            "ok": true,
            "text": fixed.text(),
            "changed": fixed.text() != text,
            "applied": fixed.applied_count(),
        }));
    }

    let boundaries = utf16_boundaries(text);
    let position = |byte: usize| boundaries.get(byte).copied().flatten().ok_or(CHECK_FAILED);
    // The service can offer a manually selected suggestion only for an exact
    // candidate admitted by the engine. This is not authority for auto-fix.
    let plan =
        (!truncated).then(|| apply_verified_issue_replacements(text, checked.checked_issues()));
    let can_fix = plan.as_ref().is_some_and(|plan| !plan.applied().is_empty());
    // Never expose an intermediate stage as a tappable edit. E.g. a first
    // adjective correction can unlock a second agreement correction.
    let completed = plan
        .filter(|p| (1..=MAX_LIVE_EDITS).contains(&p.applied().len()))
        .and_then(|p| retain_postcondition_safe_fix_closure(text, &checked, p, check).ok());
    let alternatives = match completed.as_ref().map(|fixed| fixed.stages()) {
        Some([single]) => single.applied(),
        _ => &[],
    };
    let mut issues = Vec::with_capacity(total.min(MAX_ISSUES));
    for issue in checked.issues().iter().take(MAX_ISSUES) {
        if issue.span.start > issue.span.end {
            return Err(CHECK_FAILED);
        }
        let verified = alternatives.iter().any(|edit| {
            edit.span == issue.span
                && edit.rule_id == issue.rule_id
                && issue.replacement.as_ref() == Some(&edit.replacement)
        });
        issues.push(json!({
            "rule_id": issue.rule_id,
            "severity": issue.severity,
            "message": issue.message,
            "start": position(issue.span.start)?,
            "end": position(issue.span.end)?,
            "replacement": issue.replacement,
            "verified": verified,
            "suggestion": issue.suggestion,
            "explanation": issue.explanation,
        }));
    }
    Ok(json!({
        "ok": true, "issues": issues, "total": total,
        "truncated": truncated, "can_fix": can_fix,
    }))
}

fn failure(message: &str) -> Value {
    json!({"ok": false, "error": message})
}

// Read UTF-16 explicitly. Java strings may have unpaired surrogates; lossy
// conversion would silently corrupt the selected text when returning a fix.
fn request(
    env: &mut Env<'_>,
    input: &JString<'_>,
    strict: bool,
    operation: Operation,
) -> jni::errors::Result<Value> {
    if input.is_null() {
        return Ok(failure("Нет текста для проверки."));
    }
    let length = env
        .call_method(input, jni_str!("length"), jni_sig!("()I"), &[])?
        .i()? as usize;
    if length > MAX_UNITS {
        return Ok(failure(LONG_INPUT));
    }
    let chars = env
        .call_method(input, jni_str!("toCharArray"), jni_sig!("()[C"), &[])?
        .l()?;
    let chars = env.cast_local::<JCharArray>(chars)?;
    let mut units = vec![0; length];
    chars.get_region(env, 0, &mut units)?;
    let Ok(text) = String::from_utf16(&units) else {
        return Ok(failure(
            "Фрагмент содержит неполный символ. Выберите текст заново.",
        ));
    };
    Ok(
        std::panic::catch_unwind(|| proofread(&text, strict, operation))
            .unwrap_or(Err(CHECK_FAILED))
            .unwrap_or_else(failure),
    )
}

fn invoke<'local>(
    mut jni: EnvUnowned<'local>,
    input: JString<'local>,
    strict: jboolean,
    operation: Operation,
) -> JString<'local> {
    // with_env guards the JNI frame against unwinding; exceptional VM errors
    // (such as allocation failure) are forwarded to the Java caller.
    jni.with_env(|env| -> jni::errors::Result<_> {
        let response = request(env, &input, strict, operation)?;
        JString::from_str(env, response.to_string())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_orthos_proofreader_NativeProofreader_check<'local>(
    env: EnvUnowned<'local>,
    _class: JClass<'local>,
    text: JString<'local>,
    strict: jboolean,
) -> JString<'local> {
    invoke(env, text, strict, Operation::Check)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_orthos_proofreader_NativeProofreader_fix<'local>(
    env: EnvUnowned<'local>,
    _class: JClass<'local>,
    text: JString<'local>,
    strict: jboolean,
) -> JString<'local> {
    invoke(env, text, strict, Operation::Fix)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_orthos_proofreader_NativeProofreader_checkFragment<'local>(
    env: EnvUnowned<'local>,
    _class: JClass<'local>,
    text: JString<'local>,
) -> JString<'local> {
    invoke(env, text, false, Operation::Fragment)
}

#[cfg(test)]
mod tests;

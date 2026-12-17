//! Offline JNI adapter. No file discovery, shell, remote services or per-user text cache.
use jni::{
    Env, EnvUnowned,
    errors::ThrowRuntimeExAndDefault,
    jni_sig, jni_str,
    objects::{JCharArray, JClass, JString, Reference},
    sys::jboolean,
};
use orthos::{
    CheckOptions, Checker, Corpus, Profile, apply_editor_issue_replacements,
    apply_verified_issue_replacements, retain_postcondition_safe_fix_closure,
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
    Fix,
}

mod dictionary;
use dictionary::checker;

// Orthos sorts issues by UTF-8 byte start. Retain only the previous start
// (not the end: diagnostics may overlap). Avoid a Vec<Option<usize>> per byte.
// Checked slices reject offsets inside a code point rather than rounding them.
#[derive(Default)]
struct Utf16Cursor {
    byte: usize,
    units: usize,
}

impl Utf16Cursor {
    fn range(
        &mut self,
        text: &str,
        start: usize,
        end: usize,
    ) -> Result<(usize, usize), &'static str> {
        let prefix = text.get(self.byte..start).ok_or(CHECK_FAILED)?;
        let token = text.get(start..end).ok_or(CHECK_FAILED)?;
        self.byte = start;
        self.units += prefix.encode_utf16().count();
        Ok((self.units, self.units + token.encode_utf16().count()))
    }
}

fn document_profile(strict: bool) -> Profile {
    if strict {
        Profile::Strict
    } else {
        Profile::Default
    }
}

fn proofread(text: &str, profile: Profile, operation: Operation) -> Result<Value, &'static str> {
    let checker = checker()?;
    let mut options = CheckOptions::default();
    // Select rules before checking and keep the same policy for all rechecks.
    // A presentation-only filter could still capitalize text in the preview.
    options.rule_filter.profile = profile;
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

    let mut cursor = Utf16Cursor::default();
    // The service can offer a manually selected suggestion only for an exact
    // candidate admitted by the engine. This is not authority for auto-fix.
    let plan = (total > 0 && !truncated)
        .then(|| apply_verified_issue_replacements(text, checked.checked_issues()));
    let can_fix = plan.as_ref().is_some_and(|plan| !plan.applied().is_empty());
    // A contextual spelling repair can require a user decision even after a
    // successful recheck. Keep it out of can_fix and the Fix branch above.
    let review_only =
        |issue: &orthos::Issue| issue.proof.as_ref().is_some_and(|p| p.is_review_only());
    let plan = if plan.is_some() && checked.issues().iter().any(review_only) {
        Some(apply_editor_issue_replacements(
            text,
            checked.checked_issues(),
        ))
    } else {
        plan
    };
    // Never expose an intermediate stage as a tappable edit. E.g. a first
    // adjective correction can unlock a second agreement correction.
    let completed = plan
        .filter(|p| (1..=MAX_LIVE_EDITS).contains(&p.applied().len()))
        .and_then(|p| retain_postcondition_safe_fix_closure(text, &checked, p, check).ok());
    let alternatives = match completed.as_ref().map(|fixed| fixed.stages()) {
        Some([single]) => single.applied(),
        _ => &[],
    };
    // A mutually exclusive pair is not a fix plan. Recheck both choices on
    // this source and consume the same bounded fallback budget as singles.
    let mut budget = if truncated {
        0
    } else {
        MAX_LIVE_EDITS.saturating_sub(alternatives.len())
    };
    let mut issues = Vec::with_capacity(total.min(MAX_ISSUES));
    for (index, issue) in checked.issues().iter().take(MAX_ISSUES).enumerate() {
        let (start, end) = cursor.range(text, issue.span.start, issue.span.end)?;
        let actionable = alternatives.iter().any(|edit| {
            edit.span == issue.span
                && edit.rule_id == issue.rule_id
                && issue.replacement.as_ref() == Some(&edit.replacement)
        });
        let mut choices = checked.checked_issues().review_alternatives(text, index);
        if choices.len() == 2 && budget >= 2 {
            budget -= 2;
            // Same-length Cyrillic substitutions leave all byte offsets stable.
            // Reject the pair rather than silently promote its surviving member.
            let valid = choices.iter().all(|word| {
                if word.len() != issue.span.end - issue.span.start {
                    return false;
                }
                let mut next = text.to_owned();
                next.replace_range(issue.span.start..issue.span.end, word);
                check(&next).is_ok_and(|result| {
                    result.issues().iter().all(|other| {
                        other.span.end <= issue.span.start || other.span.start >= issue.span.end
                    })
                })
            });
            if !valid {
                choices = &[];
            }
        } else {
            choices = &[];
        }
        let mut item = json!({
            "rule_id": issue.rule_id,
            "severity": issue.severity,
            "message": issue.message,
            "start": start,
            "end": end,
            "replacement": issue.replacement,
            "verified": actionable && !review_only(issue),
            "actionable": actionable,
            "suggestion": issue.suggestion,
            "explanation": issue.explanation,
        });
        if !choices.is_empty() {
            item["alternatives"] = json!(choices);
        }
        issues.push(item);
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
    profile: Profile,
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
        std::panic::catch_unwind(|| proofread(&text, profile, operation))
            .unwrap_or(Err(CHECK_FAILED))
            .unwrap_or_else(failure),
    )
}

fn invoke<'local>(
    mut jni: EnvUnowned<'local>,
    input: JString<'local>,
    profile: Profile,
    operation: Operation,
) -> JString<'local> {
    // with_env guards the JNI frame against unwinding; exceptional VM errors
    // (such as allocation failure) are forwarded to the Java caller.
    jni.with_env(|env| -> jni::errors::Result<_> {
        let response = request(env, &input, profile, operation)?;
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
    invoke(env, text, document_profile(strict), Operation::Check)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_orthos_proofreader_NativeProofreader_fix<'local>(
    env: EnvUnowned<'local>,
    _class: JClass<'local>,
    text: JString<'local>,
    strict: jboolean,
) -> JString<'local> {
    invoke(env, text, document_profile(strict), Operation::Fix)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_orthos_proofreader_NativeProofreader_checkFragment<'local>(
    env: EnvUnowned<'local>,
    _class: JClass<'local>,
    text: JString<'local>,
) -> JString<'local> {
    invoke(env, text, Profile::Chat, Operation::Check)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_orthos_proofreader_NativeProofreader_fixFragment<'local>(
    env: EnvUnowned<'local>,
    _class: JClass<'local>,
    text: JString<'local>,
) -> JString<'local> {
    invoke(env, text, Profile::Chat, Operation::Fix)
}

#[cfg(test)]
mod tests;

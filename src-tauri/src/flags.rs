//! Roblox only honours local fast flags on its own allowlist. Starlite never
//! writes anything else, and never touches the running client to force one.
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;

pub type Flags = BTreeMap<String, String>;

/// Snapshot of Roblox's published list, dated August 2026. Roblox can change it at any time.
pub const ALLOWED: [&str; 18] = [
    "DFIntCSGLevelOfDetailSwitchingDistance",
    "DFIntCSGLevelOfDetailSwitchingDistanceL12",
    "DFIntCSGLevelOfDetailSwitchingDistanceL23",
    "DFIntCSGLevelOfDetailSwitchingDistanceL34",
    "FFlagHandleAltEnterFullscreenManually",
    "DFFlagTextureQualityOverrideEnabled",
    "DFIntTextureQualityOverride",
    "FIntDebugForceMSAASamples",
    "DFFlagDisableDPIScale",
    "FFlagDebugGraphicsPreferD3D11",
    "FFlagDebugSkyGray",
    "DFFlagDebugPauseVoxelizer",
    "DFIntDebugFRMQualityLevelOverride",
    "FIntFRMMaxGrassDistance",
    "FIntFRMMinGrassDistance",
    "FFlagDebugGraphicsPreferVulkan",
    "FFlagDebugGraphicsPreferOpenGL",
    "FIntGrassMovementReducedMotionFactor",
];

#[derive(Serialize, Debug, PartialEq)]
pub struct Rejected {
    pub name: String,
    pub reason: String,
}

#[derive(Serialize, Debug, Default)]
pub struct Checked {
    pub accepted: Flags,
    pub rejected: Vec<Rejected>,
}

/// Returns the value in the form Roblox expects, or why it can't be used.
pub fn normalise(name: &str, value: &str) -> Result<String, String> {
    if !ALLOWED.contains(&name) {
        return Err("Roblox ignores this flag".into());
    }
    let v = value.trim();
    if name.starts_with("FFlag") || name.starts_with("DFFlag") {
        match v.to_ascii_lowercase().as_str() {
            "true" => Ok("True".into()),
            "false" => Ok("False".into()),
            _ => Err("Needs to be True or False".into()),
        }
    } else {
        v.parse::<i32>().map(|n| n.to_string()).map_err(|_| "Needs to be a whole number".into())
    }
}

pub fn check(text: &str) -> Result<Checked, String> {
    let parsed: Value = serde_json::from_str(text)
        .map_err(|e| format!("That isn't valid JSON. Check line {}, column {}.", e.line(), e.column()))?;
    let Value::Object(map) = parsed else {
        return Err("Flags need to be a JSON object, like {\"FlagName\": \"True\"}.".into());
    };
    let mut out = Checked::default();
    for (name, value) in map {
        let raw = match &value {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        };
        match normalise(&name, &raw) {
            Ok(v) => { out.accepted.insert(name, v); }
            Err(reason) => out.rejected.push(Rejected { name, reason }),
        }
    }
    Ok(out)
}

/// Drops anything unusable. `allow_unset` keeps empty values, which a game
/// profile uses to say "leave this one automatic here".
pub fn sanitise(flags: &mut Flags, allow_unset: bool) {
    let old = std::mem::take(flags);
    for (k, v) in old {
        if v.is_empty() {
            if allow_unset && ALLOWED.contains(&k.as_str()) { flags.insert(k, v); }
        } else if let Ok(v) = normalise(&k, &v) {
            flags.insert(k, v);
        }
    }
}

pub fn merge(base: &Flags, over: &Flags) -> Flags {
    let mut out = base.clone();
    for (k, v) in over {
        if v.is_empty() { out.remove(k); } else { out.insert(k.clone(), v.clone()); }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn f(p: &[(&str, &str)]) -> Flags { p.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect() }

    #[test]
    fn sorts_accepted_from_ignored() {
        let c = check(r#"{"FFlagDebugSkyGray": true, "DFIntTaskSchedulerTargetFps": 9999, "FIntDebugForceMSAASamples":"4", "DFIntTextureQualityOverride":"high"}"#).unwrap();
        assert_eq!(c.accepted, f(&[("FFlagDebugSkyGray", "True"), ("FIntDebugForceMSAASamples", "4")]));
        assert_eq!(c.rejected.len(), 2);
    }
    #[test]
    fn explains_bad_json() {
        assert!(check("{nope").unwrap_err().contains("line 1"));
        assert!(check("[1]").is_err());
    }
    #[test]
    fn profile_overrides_and_unsets() {
        let base = f(&[("FFlagDebugGraphicsPreferVulkan", "True"), ("FFlagDebugSkyGray", "True")]);
        let over = f(&[("FFlagDebugGraphicsPreferVulkan", ""), ("FIntDebugForceMSAASamples", "2")]);
        assert_eq!(merge(&base, &over), f(&[("FFlagDebugSkyGray", "True"), ("FIntDebugForceMSAASamples", "2")]));
    }
}

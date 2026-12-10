//! Proportional ANSI coordinate layout engine, independent of theme styling.

use crate::config::{Validate, bounded, identifier, parse, version};
use crate::keyboard::{Key, Modifier};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

pub const FORM_FACTOR_IDS: [&str; 3] = ["compact", "extended", "full"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    Key { key: Key },
    ToggleModifier { modifier: Modifier },
    ToggleFn,
}

impl Validate for Action {
    fn validate(&self) -> Result<(), String> {
        if matches!(self, Self::Key { key } if key.is_modifier()) {
            return Err("Modifiers must use toggle_modifier actions".into());
        }
        Ok(())
    }
}

fn default_one() -> f32 {
    1.0
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FormFactorItem {
    Gap(GapItem),
    Key(Box<KeySlot>),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GapItem {
    pub gap: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeySlot {
    pub id: String,
    pub w: f32,
    #[serde(default = "default_one")]
    pub h: f32,
    pub label: String,
    pub action: Action,
    #[serde(default)]
    pub fn_label: Option<String>,
    #[serde(default)]
    pub fn_action: Option<Action>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormFactorRow {
    #[serde(default)]
    pub y_gap: f32,
    pub items: Vec<FormFactorItem>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormFactor {
    pub version: u32,
    pub id: String,
    pub name: String,
    pub rows: Vec<FormFactorRow>,
}

fn valid_label(value: &str) -> bool {
    !value.is_empty() && value.chars().count() <= 80 && !value.chars().any(char::is_control)
}

impl FormFactor {
    pub fn has_fn_key(&self) -> bool {
        self.rows.iter().any(|row| {
            row.items.iter().any(|item| {
                matches!(
                    item,
                    FormFactorItem::Key(slot) if slot.action == Action::ToggleFn
                )
            })
        })
    }
}

pub fn reset_fn_for_form_factor(form_factor: &FormFactor, fn_active: &mut bool) {
    if !form_factor.has_fn_key() {
        *fn_active = false;
    }
}

impl Validate for FormFactor {
    fn validate(&self) -> Result<(), String> {
        version(self.version)?;
        if !identifier(&self.id)
            || !valid_label(&self.name)
            || self.rows.is_empty()
            || self.rows.len() > 8
        {
            return Err("Invalid form factor identity or rows".into());
        }
        let mut ids = HashSet::new();
        let mut rects: Vec<(f32, f32, f32, f32)> = Vec::new();
        let mut y = 0.0_f32;
        let mut max_x = 0.0_f32;
        let mut max_y = 0.0_f32;
        const EPS: f32 = 1e-4;

        for (row_idx, row) in self.rows.iter().enumerate() {
            if !bounded(row.y_gap as f64, 0.0, 2.0) || row.items.is_empty() || row.items.len() > 32
            {
                return Err("Form factor row has invalid y_gap or item count".into());
            }
            if row_idx > 0 {
                y += 1.0 + row.y_gap;
            } else {
                y += row.y_gap;
            }
            let mut x = 0.0_f32;
            for item in &row.items {
                match item {
                    FormFactorItem::Gap(gap) => {
                        if !bounded(gap.gap as f64, 0.125, 4.0) {
                            return Err("Form factor gap must be 0.125–4.0 units".into());
                        }
                        x += gap.gap;
                    }
                    FormFactorItem::Key(slot) => {
                        if !identifier(&slot.id)
                            || !ids.insert(slot.id.as_str())
                            || !valid_label(&slot.label)
                            || !bounded(slot.w as f64, 0.5, 8.0)
                            || !bounded(slot.h as f64, 1.0, 2.0)
                        {
                            return Err("Invalid or duplicate key slot ID, label, or size".into());
                        }
                        slot.action.validate()?;
                        match (&slot.fn_action, &slot.fn_label) {
                            (Some(action), Some(label)) => {
                                action.validate()?;
                                if !valid_label(label) {
                                    return Err("Invalid fn_label".into());
                                }
                            }
                            (None, None) => {}
                            _ => {
                                return Err(
                                    "fn_action and fn_label must either both be set or both omitted"
                                        .into(),
                                );
                            }
                        }
                        let rect = (x, y, slot.w, slot.h);
                        for &(ox, oy, ow, oh) in &rects {
                            if rect.0 < ox + ow - EPS
                                && ox < rect.0 + rect.2 - EPS
                                && rect.1 < oy + oh - EPS
                                && oy < rect.1 + rect.3 - EPS
                            {
                                return Err(format!(
                                    "Form factor key '{}' overlaps another key",
                                    slot.id
                                ));
                            }
                        }
                        rects.push(rect);
                        x += slot.w;
                        max_x = max_x.max(x);
                        max_y = max_y.max(y + slot.h);
                    }
                }
            }
        }
        if max_x <= 0.0 || max_x > 24.0 || max_y <= 0.0 || max_y > 8.0 {
            return Err("Form factor dimensions exceed 24 × 8 units".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyLabel {
    pub primary: String,
    #[serde(default)]
    pub secondary: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Keymap {
    pub version: u32,
    pub id: String,
    pub name: String,
    pub input_source: String,
    pub keys: BTreeMap<Key, KeyLabel>,
}

impl Validate for Keymap {
    fn validate(&self) -> Result<(), String> {
        version(self.version)?;
        if !identifier(&self.id)
            || !valid_label(&self.name)
            || !valid_label(&self.input_source)
            || self.keys.is_empty()
            || self.keys.len() > 128
        {
            return Err("Invalid keymap identity or key entries".into());
        }
        for (key, label) in &self.keys {
            if key.is_modifier() || !valid_label(&label.primary) {
                return Err("Invalid keymap entry".into());
            }
            if let Some(secondary) = &label.secondary
                && !valid_label(secondary)
            {
                return Err("Invalid keymap secondary label".into());
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedKey {
    pub id: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub primary: String,
    pub secondary: String,
    pub dual: bool,
    pub action: Action,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedBoard {
    pub cols: f32,
    pub rows: f32,
    pub keys: Vec<ResolvedKey>,
}

pub(crate) fn is_case_pair(primary: &str, secondary: &str) -> bool {
    primary != secondary
        && primary.to_uppercase() == secondary
        && secondary.to_lowercase() == primary
}

pub fn resolve_board(
    form_factor: &FormFactor,
    keymap: &Keymap,
    fn_active: bool,
    adapt_label: impl Fn(Action, &str) -> String,
) -> ResolvedBoard {
    let mut keys = Vec::new();
    let mut y = 0.0_f32;
    let mut cols = 0.0_f32;
    let mut rows = 0.0_f32;

    for (row_idx, row) in form_factor.rows.iter().enumerate() {
        if row_idx > 0 {
            y += 1.0 + row.y_gap;
        } else {
            y += row.y_gap;
        }
        let mut x = 0.0_f32;
        for item in &row.items {
            match item {
                FormFactorItem::Gap(gap) => x += gap.gap,
                FormFactorItem::Key(slot) => {
                    let (action, primary, secondary, dual) = if fn_active
                        && let (Some(fn_action), Some(fn_label)) =
                            (slot.fn_action, slot.fn_label.as_deref())
                    {
                        let label = adapt_label(fn_action, fn_label);
                        (fn_action, label.clone(), label, false)
                    } else if let Action::Key { key } = slot.action
                        && let Some(mapped) = keymap.keys.get(&key)
                    {
                        let primary = mapped.primary.clone();
                        let secondary = mapped
                            .secondary
                            .clone()
                            .unwrap_or_else(|| mapped.primary.clone());
                        let dual = secondary != primary && !is_case_pair(&primary, &secondary);
                        (slot.action, primary, secondary, dual)
                    } else {
                        let label = adapt_label(slot.action, &slot.label);
                        (slot.action, label.clone(), label, false)
                    };
                    keys.push(ResolvedKey {
                        id: slot.id.clone(),
                        x,
                        y,
                        w: slot.w,
                        h: slot.h,
                        primary,
                        secondary,
                        dual,
                        action,
                    });
                    x += slot.w;
                    cols = cols.max(x);
                    rows = rows.max(y + slot.h);
                }
            }
        }
    }
    ResolvedBoard { cols, rows, keys }
}

pub fn built_in_form_factors() -> Result<Vec<FormFactor>, String> {
    [
        include_bytes!("../assets/form_factors/compact.json").as_slice(),
        include_bytes!("../assets/form_factors/extended.json"),
        include_bytes!("../assets/form_factors/full.json"),
    ]
    .into_iter()
    .map(parse)
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_form_factors_have_exact_ansi_dimensions_and_no_overlaps() {
        let factors = built_in_form_factors().expect("embedded form factors must validate");
        assert_eq!(factors.len(), 3);
        let empty_keymap = Keymap {
            version: 1,
            id: "english".into(),
            name: "English".into(),
            input_source: "ABC".into(),
            keys: BTreeMap::new(),
        };

        let compact = factors.iter().find(|f| f.id == "compact").unwrap();
        let compact_board = resolve_board(compact, &empty_keymap, false, |_, l| l.to_owned());
        assert_eq!(compact_board.cols, 16.0);
        assert_eq!(compact_board.rows, 5.0);
        assert!(
            compact_board
                .keys
                .iter()
                .any(|k| k.action == Action::ToggleFn)
        );
        assert!(
            compact_board
                .keys
                .iter()
                .any(|k| k.action == Action::Key { key: Key::CapsLock })
        );

        let extended = factors.iter().find(|f| f.id == "extended").unwrap();
        let extended_board = resolve_board(extended, &empty_keymap, false, |_, l| l.to_owned());
        assert_eq!(extended_board.cols, 18.25);
        assert_eq!(extended_board.rows, 6.25);
        assert!(
            !extended_board
                .keys
                .iter()
                .any(|k| k.action == Action::ToggleFn)
        );
        assert!(extended_board.keys.iter().any(|k| {
            k.action
                == Action::Key {
                    key: Key::ContextMenu,
                }
        }));

        let full = factors.iter().find(|f| f.id == "full").unwrap();
        let full_board = resolve_board(full, &empty_keymap, false, |_, l| l.to_owned());
        assert_eq!(full_board.cols, 22.5);
        assert_eq!(full_board.rows, 6.25);
        let num_add = full_board
            .keys
            .iter()
            .find(|k| {
                k.action
                    == Action::Key {
                        key: Key::NumpadAdd,
                    }
            })
            .unwrap();
        assert_eq!(num_add.h, 2.0);
        let num_enter = full_board
            .keys
            .iter()
            .find(|k| {
                k.action
                    == Action::Key {
                        key: Key::NumpadEnter,
                    }
            })
            .unwrap();
        assert_eq!(num_enter.h, 2.0);
        let num0 = full_board
            .keys
            .iter()
            .find(|k| k.action == Action::Key { key: Key::Numpad0 })
            .unwrap();
        assert_eq!(num0.w, 2.0);
    }

    #[test]
    fn overlapping_vertical_key_is_rejected() {
        let json = br#"{
            "version": 1,
            "id": "bad",
            "name": "Bad",
            "rows": [
                { "y_gap": 0.0, "items": [
                    { "id": "tall", "w": 1.0, "h": 2.0, "label": "+", "action": { "type": "key", "key": "numpad_add" } }
                ]},
                { "y_gap": 0.0, "items": [
                    { "id": "collide", "w": 1.0, "label": "a", "action": { "type": "key", "key": "a" } }
                ]}
            ]
        }"#;
        let err = parse::<FormFactor>(json).unwrap_err();
        assert!(err.contains("overlap"), "unexpected error: {err}");
    }

    #[test]
    fn fn_layer_overrides_compact_keys_and_dual_detection_works() {
        let compact = built_in_form_factors()
            .unwrap()
            .into_iter()
            .find(|f| f.id == "compact")
            .unwrap();
        let mut keys = BTreeMap::new();
        keys.insert(
            Key::Digit1,
            KeyLabel {
                primary: "1".into(),
                secondary: Some("!".into()),
            },
        );
        keys.insert(
            Key::Q,
            KeyLabel {
                primary: "q".into(),
                secondary: Some("Q".into()),
            },
        );
        let keymap = Keymap {
            version: 1,
            id: "english".into(),
            name: "English".into(),
            input_source: "ABC".into(),
            keys,
        };

        let normal = resolve_board(&compact, &keymap, false, |_, l| l.to_owned());
        let d1 = normal.keys.iter().find(|k| k.id == "digit1").unwrap();
        assert_eq!(d1.action, Action::Key { key: Key::Digit1 });
        assert_eq!(d1.primary, "1");
        assert_eq!(d1.secondary, "!");
        assert!(d1.dual);

        let q = normal.keys.iter().find(|k| k.id == "q").unwrap();
        assert_eq!(q.primary, "q");
        assert_eq!(q.secondary, "Q");
        assert!(!q.dual);

        let esc = normal.keys.iter().find(|k| k.id == "escape").unwrap();
        assert_eq!(esc.primary, "Esc");
        assert!(!esc.dual);

        let fn_board = resolve_board(&compact, &keymap, true, |_, l| l.to_owned());
        let f1 = fn_board.keys.iter().find(|k| k.id == "digit1").unwrap();
        assert_eq!(f1.action, Action::Key { key: Key::F1 });
        assert_eq!(f1.primary, "F1");
        assert!(!f1.dual);
        let f12 = fn_board.keys.iter().find(|k| k.id == "equal").unwrap();
        assert_eq!(f12.action, Action::Key { key: Key::F12 });
        let del = fn_board.keys.iter().find(|k| k.id == "backspace").unwrap();
        assert_eq!(del.action, Action::Key { key: Key::Delete });
        let home = fn_board.keys.iter().find(|k| k.id == "left").unwrap();
        assert_eq!(home.action, Action::Key { key: Key::Home });
    }

    #[test]
    fn reset_fn_for_form_factor_clears_stale_fn_on_extended_and_full() {
        let factors = built_in_form_factors().unwrap();
        let compact = factors.iter().find(|f| f.id == "compact").unwrap();
        let extended = factors.iter().find(|f| f.id == "extended").unwrap();
        let full = factors.iter().find(|f| f.id == "full").unwrap();

        let mut fn_active = true;
        reset_fn_for_form_factor(compact, &mut fn_active);
        assert!(fn_active);

        reset_fn_for_form_factor(extended, &mut fn_active);
        assert!(!fn_active);

        fn_active = true;
        reset_fn_for_form_factor(full, &mut fn_active);
        assert!(!fn_active);
    }
}

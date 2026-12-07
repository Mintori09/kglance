use lightningcss::selector::{Component, SelectorList};

/// CSS specificity `(id, class_attr_pseudo, tag)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Specificity(pub u16, pub u16, pub u16);

/// A single parsed simple/compound selector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedSelector {
    pub tag: Option<String>,
    pub id: Option<String>,
    pub classes: Vec<String>,
    pub specificity: Specificity,
}

/// Element context for selector matching.
#[derive(Debug, Clone, Default)]
pub struct ElementNode<'a> {
    pub tag: &'a str,
    pub id: Option<&'a str>,
    pub classes: &'a [&'a str],
}

impl ParsedSelector {
    /// Returns true if this selector matches the given element node.
    pub fn matches(&self, node: &ElementNode<'_>) -> bool {
        if let Some(ref tag) = self.tag
            && !tag.eq_ignore_ascii_case(node.tag)
        {
            return false;
        }
        if let Some(ref id) = self.id
            && node.id != Some(id.as_str())
        {
            return false;
        }
        for cls in &self.classes {
            if !node.classes.iter().any(|c| c == cls) {
                return false;
            }
        }
        true
    }
}

/// Convert `lightningcss` `SelectorList` into a list of `ParsedSelector`.
///
/// Selectors containing combinators or unsupported components (attribute selectors,
/// pseudo-classes, pseudo-elements) are skipped so they never degrade into match-all rules.
pub fn parse_selector_list(list: &SelectorList<'_>) -> Vec<ParsedSelector> {
    let mut out = Vec::new();
    for sel in &list.0 {
        let mut tag = None;
        let mut id = None;
        let mut classes = Vec::new();
        let mut spec_id = 0u16;
        let mut spec_cls = 0u16;
        let mut spec_tag = 0u16;
        let mut supported = true;

        for comp in sel.iter_raw_match_order() {
            match comp {
                Component::LocalName(ln) => {
                    if tag.is_some() {
                        supported = false;
                        break;
                    }
                    tag = Some(ln.name.as_ref().to_string());
                    spec_tag = spec_tag.saturating_add(1);
                }
                Component::ID(ident) => {
                    if id.is_some() {
                        supported = false;
                        break;
                    }
                    id = Some(ident.as_ref().to_string());
                    spec_id = spec_id.saturating_add(1);
                }
                Component::Class(ident) => {
                    classes.push(ident.as_ref().to_string());
                    spec_cls = spec_cls.saturating_add(1);
                }
                Component::ExplicitUniversalType | Component::ExplicitAnyNamespace => {}
                _ => {
                    supported = false;
                    break;
                }
            }
        }

        if supported {
            out.push(ParsedSelector {
                tag,
                id,
                classes,
                specificity: Specificity(spec_id, spec_cls, spec_tag),
            });
        }
    }
    out
}

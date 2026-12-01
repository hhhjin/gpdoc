//! Block alignment for selected node types, such as paragraph and heading.
#[cfg(feature = "gpui")]
use gpdoc_plugin::core::TextAlignment;
use gpdoc_plugin::prelude::*;
use gpdoc_plugin::selection::{Located, blocks_in_selection};
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct Set(pub String);
impl Command for Set {
    const NAME: &'static str = "setTextAlign";
}
#[derive(Clone, Debug)]
pub struct Toggle(pub String);
impl Command for Toggle {
    const NAME: &'static str = "toggleTextAlign";
}
unit_command!(pub Unset, "unsetTextAlign");

/// Enable Tiptap's left, center, right and justify commands on the given block types.
pub fn text_align(types: impl IntoIterator<Item = impl Into<String>>) -> Plugin<Shortcuts> {
    text_align_with_options(types, TextAlignOptions::default())
}

#[derive(Clone, Debug)]
pub struct TextAlignOptions {
    pub alignments: Vec<String>,
    pub default_alignment: Option<String>,
}

impl Default for TextAlignOptions {
    fn default() -> Self {
        Self {
            alignments: ["left", "center", "right", "justify"]
                .map(String::from)
                .into(),
            default_alignment: None,
        }
    }
}

gpdoc_plugin::plugin_shortcuts! {
    pub Shortcuts {
        left: Set("left".into()) => ["Mod-Shift-l"],
        center: Set("center".into()) => ["Mod-Shift-e"],
        right: Set("right".into()) => ["Mod-Shift-r"],
        justify: Set("justify".into()) => ["Mod-Shift-j"],
    }
}

pub fn text_align_with_options(
    types: impl IntoIterator<Item = impl Into<String>>,
    options: TextAlignOptions,
) -> Plugin<Shortcuts> {
    let options = Arc::new(options);
    let default = options
        .default_alignment
        .clone()
        .map(Value::String)
        .unwrap_or(Value::Null);
    let types: Arc<[String]> = types.into_iter().map(Into::into).collect();
    #[cfg(feature = "gpui")]
    let view_types = types.clone();
    let plugin = Plugin::new("textAlign", |p| {
        p.attributes(
            AttributeTargets::names(types.iter().cloned()),
            AttrSpecs::from([(
                "textAlign".into(),
                AttrSpec::with_default(AttrType::NullableString, default),
            )]),
        );
        let change = |change| {
            let types = types.clone();
            let options = options.clone();
            move |ctx: CommandContext<'_>, alignment| {
                update(ctx, Some(alignment), &types, &options, change)
            }
        };
        let set = change(Change::Set);
        p.command::<Set>(move |ctx, Set(alignment)| set(ctx, alignment));
        let toggle = change(Change::Toggle);
        p.command::<Toggle>(move |ctx, Toggle(alignment)| toggle(ctx, alignment));
        p.command::<Unset>(move |ctx, _| update(ctx, None, &types, &options, Change::Unset));
    });
    #[cfg(feature = "gpui")]
    let plugin = gpdoc::PluginViewExt::gpui_default_view(plugin, move || {
        text_align_format(view_types.iter().cloned())
    });
    plugin
}

/// Render the alignment attribute on the supplied node types.
#[cfg(feature = "gpui")]
pub fn text_align_format(types: impl IntoIterator<Item = impl Into<String>>) -> gpdoc::ViewPlugin {
    let mut view = gpdoc::ViewPlugin::named("textAlignFormat");
    for kind in types {
        view = view.format_if_installed(kind, |attrs, format| {
            if let Some(Value::String(value)) = attrs.get("textAlign")
                && let Some(alignment) = alignment(value)
            {
                format.alignment = alignment;
            }
        });
    }
    view
}

#[cfg(feature = "gpui")]
fn alignment(value: &str) -> Option<TextAlignment> {
    Some(match value {
        "left" => TextAlignment::Left,
        "right" => TextAlignment::Right,
        "center" => TextAlignment::Center,
        "justify" => TextAlignment::Justify,
        _ => return None,
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Change {
    Set,
    Toggle,
    Unset,
}

fn update(
    ctx: CommandContext<'_>,
    alignment: Option<String>,
    types: &[String],
    options: &TextAlignOptions,
    change: Change,
) -> Result<Option<Transaction>, Error> {
    let default = options
        .default_alignment
        .clone()
        .map(Value::String)
        .unwrap_or(Value::Null);
    let value = if change == Change::Unset {
        default.clone()
    } else {
        let Some(value) = alignment else {
            return Ok(None);
        };
        if !options.alignments.contains(&value) {
            return Ok(None);
        }
        Value::String(value)
    };
    let blocks: Vec<_> = blocks_in_selection(ctx)
        .filter(|block| types.contains(&block.node.kind))
        .collect();
    if blocks.is_empty() {
        return Ok(None);
    }
    let reset = change == Change::Toggle && alignment_covers_selection(ctx, &blocks, &value);
    let mut tx = ctx.transaction();
    for located in blocks {
        let pos = DocPos(located.before);
        let block = located.node;
        let mut attrs = block.attrs.clone();
        attrs.insert(
            "textAlign".into(),
            if reset {
                default.clone()
            } else {
                value.clone()
            },
        );
        tx.push(Edit::SetBlock {
            before: pos,
            kind: block.kind.clone(),
            attrs,
        });
    }
    Ok(Some(tx))
}

fn alignment_covers_selection(
    ctx: CommandContext<'_>,
    blocks: &[Located<'_>],
    value: &Value,
) -> bool {
    let mut active = blocks
        .iter()
        .filter(|b| b.node.attrs.get("textAlign") == Some(value))
        .peekable();
    for range in ctx.selection().ranges(ctx.document()) {
        let mut covered = range.start.0;
        loop {
            let Some(block) = active.peek() else {
                return false;
            };
            if block.end() <= covered {
                active.next();
                continue;
            }
            if block.before > covered || (range.is_empty() && block.before == covered) {
                return false;
            }
            if block.end() >= range.end.0 {
                break;
            }
            covered = block.end();
            active.next();
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn configured_reset_restores_the_default_on_installed_types() {
        let align = text_align_with_options(
            ["paragraph", "heading"],
            TextAlignOptions {
                alignments: vec!["right".into(), "center".into()],
                default_alignment: Some("center".into()),
            },
        );
        let mut editor = gpdoc_plugin::core::Editor::from_document(
            &gpdoc_plugin::core::EditorConfig::builder()
                .plugin(align)
                .plugin(gpdoc_plugin_paragraph::paragraph())
                .build()
                .unwrap(),
            vec![Node::textblock("paragraph", "text")],
        )
        .unwrap();
        for (value, expected) in [("left", "center"), ("right", "right"), ("right", "center")] {
            let outcome = editor.run(Toggle(value.into())).unwrap();
            assert_eq!(
                matches!(outcome, CommandOutcome::Applied(_)),
                value == "right"
            );
            assert_eq!(
                editor.document().blocks()[0].attrs["textAlign"],
                Value::String(expected.into())
            );
        }
    }
}

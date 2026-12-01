use crate::selection::{blocks_in_selection, children_at};
use gpdoc_core::model::NodeType;
use gpdoc_core::{
    Attrs, CommandContext, ContentRef, DocPos, Edit, Error, InputRuleContext, Node, Selection,
    TextRun, Transaction,
};
use regex::{Captures, Regex};

pub fn set_node(
    kind: &str,
    defaults: Attrs,
) -> impl Fn(CommandContext<'_>, Attrs) -> Result<Option<Transaction>, Error> {
    move |editor, args| {
        let selected: Vec<_> = blocks_in_selection(editor)
            .filter(|b| b.node.inline_content())
            .collect();
        if selected.is_empty() {
            return Ok(None);
        }
        let schema = editor.schema();
        let Some(target) = schema.node_type(kind) else {
            return Ok(None);
        };
        let mut tx = editor.transaction();
        let mut changed = false;
        for block in selected.into_iter().rev() {
            let pos = editor.document().root().resolve(block.before)?;
            let index = pos.index(pos.depth());
            if !pos
                .parent()
                .can_replace_with(schema, index, index + 1, kind, &[])
            {
                continue;
            }
            let ContentRef::Inline(runs) = block.node.content() else {
                continue;
            };
            let mut attrs = defaults.clone();
            attrs.extend(
                block
                    .node
                    .attrs
                    .iter()
                    .filter(|(key, _)| target.spec.attrs.contains_key(*key))
                    .map(|(key, value)| (key.clone(), value.clone())),
            );
            attrs.extend(args.clone());

            let linebreak = schema.linebreak_replacement().map(|ty| ty.name.as_str());
            let Some(edits) = inline_edits_for_type(runs, block.before + 1, target, linebreak)
            else {
                return Ok(None);
            };
            // Each edit refers to a run in the original block.
            for edit in edits.into_iter().rev() {
                tx.push(edit);
            }
            tx.push(Edit::SetBlock {
                before: DocPos(block.before),
                kind: kind.into(),
                attrs,
            });
            if schema.is_code(block.node.kind())
                && !target.spec.code
                && let Some(linebreak) = linebreak
                && target.content_match.match_type(linebreak).is_some()
            {
                for run in children_at(runs, block.before + 1) {
                    let ContentRef::Text(text) = run.node.content() else {
                        continue;
                    };
                    let mut offset = run.before;
                    for ch in text.text.chars() {
                        if ch == '\n' {
                            tx.push(Edit::ReplaceInline {
                                range: DocPos(offset)..DocPos(offset + 1),
                                nodes: vec![Node::leaf(linebreak, Attrs::new())],
                            });
                        }
                        offset += ch.len_utf16();
                    }
                }
            }
            changed = true;
        }
        if !changed {
            return Ok(None);
        }
        Ok(Some(tx))
    }
}

fn inline_edits_for_type(
    runs: &[Node],
    start: usize,
    target: &NodeType,
    linebreak: Option<&str>,
) -> Option<Vec<Edit>> {
    let mut edits = Vec::new();
    let mut content = target.content_match.clone();
    for run in children_at(runs, start) {
        let range = DocPos(run.before)..DocPos(run.end());
        let node = run.node;
        if target.spec.code {
            if let Some(next) = content.match_type(node.kind()) {
                content = next;
            } else {
                if node.is_text() {
                    return None;
                }
                let nodes = if Some(node.kind()) == linebreak {
                    content = content.match_type("text")?;
                    vec![
                        TextRun {
                            text: "\n".into(),
                            marks: vec![],
                        }
                        .into(),
                    ]
                } else {
                    Vec::new()
                };
                edits.push(Edit::ReplaceInline { range, nodes });
                continue;
            }
        }
        for mark in node.marks().iter().filter(|m| !target.allows_mark(&m.kind)) {
            edits.push(Edit::RemoveMark {
                range: range.clone(),
                kind: mark.kind.clone(),
            });
        }
    }
    (!target.spec.code || content.valid_end()).then_some(edits)
}

/// Switch the selected blocks back to the default text block if all already match.
pub fn toggle_node(
    kind: &str,
) -> impl Fn(CommandContext<'_>, Attrs) -> Result<Option<Transaction>, Error> {
    move |ctx, attrs| {
        let blocks: Vec<_> = blocks_in_selection(ctx)
            .filter(|b| b.node.inline_content())
            .collect();
        if blocks.is_empty() {
            return Ok(None);
        }
        let active = blocks.iter().all(|block| {
            block.node.kind == kind
                && attrs
                    .iter()
                    .all(|(key, val)| block.node.attrs.get(key) == Some(val))
        });
        if active {
            set_node(ctx.config().default_text_block(), Attrs::new())(ctx, Attrs::new())
        } else {
            set_node(kind, Attrs::new())(ctx, attrs)
        }
    }
}

/// Match a whole text-block prefix at the caret. Captures provide the new node's attributes.
/// Returning None leaves the typed text in place and lets subsequent rules try.
pub fn textblock_type_input_rule(
    find: Regex,
    source: &'static str,
    target: &'static str,
    get_attributes: impl Fn(&Captures<'_>) -> Option<Attrs>,
) -> impl Fn(InputRuleContext<'_>) -> Result<Option<Vec<Edit>>, Error> {
    move |ctx| {
        let Selection::Text { anchor, head } = ctx.selection else {
            return Ok(None);
        };
        if anchor != head || head != ctx.inserted.end || ctx.inserted.is_empty() {
            return Ok(None);
        }
        let pos = ctx
            .document
            .root()
            .resolve(head.0)
            .map_err(|_| Error::InvalidPosition(head))?;
        if pos.parent().kind != source || pos.depth() == 0 {
            return Ok(None);
        }
        let schema = ctx.schema;
        let prefix = pos
            .parent()
            .text_between(0, pos.parent_offset, "", "\u{fffc}")
            .map_err(|err| Error::InvalidEdit(err.to_string()))?;
        let Some(captures) = find.captures(&prefix) else {
            return Ok(None);
        };
        if captures.get(0).unwrap().range() != (0..prefix.len()) {
            return Ok(None);
        }
        let Some(attrs) = get_attributes(&captures) else {
            return Ok(None);
        };
        let parent_depth = pos.depth() - 1;
        let index = pos.index(parent_depth);
        if !pos
            .node(parent_depth)
            .can_replace_with(schema, index, index + 1, target, &[])
        {
            return Ok(None);
        }
        let content = &pos.parent().content;
        let suffix = content
            .cut(pos.parent_offset, content.size())
            .map_err(|err| Error::InvalidEdit(err.to_string()))?;
        if !schema.valid_content(target, &suffix) {
            return Ok(None);
        }
        let start = pos.start(pos.depth());
        Ok(Some(vec![
            Edit::ReplaceText {
                range: DocPos(start)..head,
                text: String::new(),
            },
            Edit::SetBlock {
                before: DocPos(start - 1),
                kind: target.into(),
                attrs,
            },
        ]))
    }
}

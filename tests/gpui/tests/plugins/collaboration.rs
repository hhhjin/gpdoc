use super::open_editor;
use gpdoc::{DecorationFrame, DocumentSource, PaintLayer, PluginViewExt, ViewBehavior, ViewPlugin};
use gpdoc_core::{DocPos, Node, Selection};
use gpdoc_plugin_collaboration::{Collaboration, CollaborationView, StateVector};
use gpdoc_plugin_collaboration_caret::{
    CollaborationCaret, User, collaboration_carets, paint_remote_caret,
};
use gpdoc_plugin_paragraph::paragraph;
use gpui::{Bounds, EntityInputHandler, Focusable, Pixels, TestAppContext, div, prelude::*, px};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

#[derive(Clone, Default)]
struct PeerGeometry {
    selection: Rc<Cell<Option<Selection>>>,
    measured: Rc<Cell<Option<(Bounds<Pixels>, Bounds<Pixels>)>>>,
}

impl ViewBehavior for PeerGeometry {
    fn paint(
        &self,
        layer: PaintLayer,
        frame: &DecorationFrame<'_>,
        _: &mut gpui::Window,
        _: &mut gpui::App,
    ) {
        if layer != PaintLayer::Background {
            return;
        }
        if let Some(Selection::Text { anchor, head }) = self.selection.get()
            && let Some(caret) = frame.bounds_for_range(head..head)
            && let Some(span) = frame
                .rects_for_range(anchor.min(head)..anchor.max(head))
                .next()
        {
            self.measured.set(Some((caret, span)));
        }
    }
}

#[test]
fn edits_and_carets_follow_the_shared_session() {
    let geometry = PeerGeometry::default();
    let awareness = Rc::new(RefCell::new(None::<CollaborationCaret>));
    let config = gpdoc::EditorConfig::builder()
        .plugin(paragraph())
        .plugin(gpdoc_plugin_blockquote::blockquote().with_view(|| {
            ViewPlugin::named("indentedQuote").wrap_node("blockquote", |_, content, _, _| {
                div()
                    .debug_selector(|| "peer-quote".into())
                    .pl(px(48.))
                    .pt(px(20.))
                    .child(content)
            })
        }))
        .plugin(
            collaboration_carets({
                let selection = geometry.selection.clone();
                let awareness = awareness.clone();
                move |session| {
                    let peers = awareness.borrow().as_ref().unwrap().peers(session);
                    selection.set(peers.first().and_then(|peer| peer.selection));
                    peers
                }
            })
            .with_view(paint_remote_caret),
        )
        .plugin(ViewPlugin::new("peerGeometryProbe", {
            let geometry = geometry.clone();
            move || geometry.clone()
        }))
        .build()
        .unwrap();
    let mut app = TestAppContext::single();
    let (view, cx) = open_editor(
        &mut app,
        &config,
        DocumentSource::Blocks(vec![Node::container(
            "blockquote",
            vec![Node::textblock("paragraph", "abc")],
        )]),
    );
    let sent = Rc::new(RefCell::new(vec![]));
    let mut peer = cx.update(|window, cx| {
        view.update(cx, |v, cx| {
            let local = Collaboration::new(v.editor().fork(), "default").unwrap();
            let mut peer = Collaboration::from_update(
                local.editor().config(),
                "default",
                &local.update_since(&StateVector::default()).unwrap(),
            )
            .unwrap();
            peer.select(Selection::Text {
                anchor: DocPos(3),
                head: DocPos(5),
            })
            .unwrap();
            let mut other = CollaborationCaret::new(&peer);
            let user = User::from_iter([
                ("name".into(), "Bob".into()),
                ("color".into(), "#468acf".into()),
            ]);
            let mut provider = CollaborationCaret::new(&local);
            provider
                .receive(&other.publish(&peer, user, true).unwrap())
                .unwrap();
            *awareness.borrow_mut() = Some(provider);
            let outbound = sent.clone();
            v.bind_collaboration(
                local,
                move |update| outbound.borrow_mut().push(update),
                window,
                cx,
            )
            .unwrap();
            window.focus(&v.focus_handle(cx), cx);
            window.refresh();
            peer
        })
    });
    cx.run_until_parked();
    let (caret, span) = geometry
        .measured
        .get()
        .expect("resolved peer geometry during paint");
    let wrapper = cx.debug_bounds("peer-quote").unwrap();
    assert!(span.left() >= wrapper.left() + px(48.) && span.top() >= wrapper.top() + px(20.));
    cx.update(|window, cx| {
        view.update(cx, |view, cx| {
            let native_caret = view
                .bounds_for_range(3..3, Bounds::default(), window, cx)
                .unwrap();
            let native_span = view
                .bounds_for_range(1..3, Bounds::default(), window, cx)
                .unwrap();
            assert_eq!(caret, native_caret);
            assert_eq!(span, native_span);
        });
    });
    cx.simulate_input("X");
    for update in sent.borrow_mut().drain(..) {
        peer.apply_update(&update).unwrap();
    }
    assert_eq!(peer.editor().document().root().text_content(), "Xabc");
    peer.select(Selection::caret(DocPos(6))).unwrap();
    let (_, remote) = peer.edit(|ed| ed.insert_text("!")).unwrap();
    cx.update(|window, cx| {
        view.update(cx, |v, cx| {
            v.receive_collaboration_update(remote, window, cx).unwrap()
        })
    });
    cx.simulate_keystrokes("secondary-z");
    cx.update(|_, cx| {
        assert_eq!(
            view.read(cx).editor().document().root().text_content(),
            "abc!"
        )
    });
    for update in sent.borrow_mut().drain(..) {
        peer.apply_update(&update).unwrap();
    }
    assert_eq!(peer.editor().document().root().text_content(), "abc!");
    cx.simulate_keystrokes("secondary-shift-z");
    for update in sent.borrow_mut().drain(..) {
        peer.apply_update(&update).unwrap();
    }
    assert_eq!(peer.editor().document().root().text_content(), "Xabc!");
    cx.simulate_keystrokes("secondary-z");
    for update in sent.borrow_mut().drain(..) {
        peer.apply_update(&update).unwrap();
    }
    assert_eq!(peer.editor().document().root().text_content(), "abc!");
    peer.select(Selection::caret(DocPos(6))).unwrap();
    let (_, concurrent) = peer.edit(|ed| ed.insert_text("?")).unwrap();
    cx.update(|window, cx| {
        view.update(cx, |v, cx| {
            v.replace_and_mark_text_in_range(Some(0..0), "한", Some(1..1), window, cx);
            v.receive_collaboration_update(concurrent, window, cx)
                .unwrap();
            assert_eq!(v.editor().document().root().text_content(), "abc!");
            assert!(sent.borrow().is_empty());
            v.unmark_text(window, cx);
            assert_eq!(v.editor().document().root().text_content(), "한abc!?");
        })
    });
    for update in sent.borrow_mut().drain(..) {
        peer.apply_update(&update).unwrap();
    }
    assert_eq!(peer.editor().document().root().text_content(), "한abc!?");

    cx.update(|window, cx| {
        view.update(cx, |v, cx| {
            v.replace_and_mark_text_in_range(Some(0..0), "ㅎ", Some(1..1), window, cx);
            let other_config = gpdoc_core::EditorConfig::builder()
                .plugin(gpdoc_plugin_paragraph::paragraph())
                .plugin(gpdoc_plugin_bold::bold())
                .build()
                .unwrap();
            let other = gpdoc::Editor::from_document(
                &other_config,
                vec![Node::textblock("paragraph", "other")],
            )
            .unwrap();
            assert!(
                v.bind_collaboration(
                    Collaboration::new(other, "default").unwrap(),
                    |_| {},
                    window,
                    cx,
                )
                .is_err()
            );
            assert!(v.is_composing());
            assert_eq!(
                v.collaboration()
                    .unwrap()
                    .editor()
                    .document()
                    .root()
                    .text_content(),
                "한abc!?"
            );

            let next = gpdoc::Editor::from_document(
                v.editor().config(),
                vec![Node::textblock("paragraph", "next")],
            )
            .unwrap();
            v.bind_collaboration(
                Collaboration::new(next, "default").unwrap(),
                |_| {},
                window,
                cx,
            )
            .unwrap();
            assert!(!v.is_composing());
            v.unmark_text(window, cx);
            assert_eq!(v.editor().document().root().text_content(), "next");
            assert!(
                sent.borrow().is_empty(),
                "the old IME preview was never sent"
            );
        })
    });
}

#[test]
fn session_rejection_reloads_the_view_and_reaches_the_host() {
    use gpdoc::{EditSession, Editor, Error, SessionSyncFailed, SessionUpdate, StoredCommand};
    struct Reject(Editor);
    impl EditSession for Reject {
        fn editor(&self) -> &Editor {
            &self.0
        }
        fn synchronize(&mut self, _: &Editor) -> Result<SessionUpdate, Error> {
            Err(Error::InvalidEdit("session declined the edit".into()))
        }
        fn undo(&mut self) -> Result<(), Error> {
            Err(Error::NoHistory)
        }
        fn redo(&mut self) -> Result<(), Error> {
            Err(Error::NoHistory)
        }
    }

    let config = gpdoc::EditorConfig::builder()
        .plugin(paragraph())
        .plugin(gpdoc_plugin_blockquote::blockquote())
        .build()
        .unwrap();
    let mut app = TestAppContext::single();
    let (view, cx) = open_editor(&mut app, &config, DocumentSource::Empty);
    let events = Rc::new(RefCell::new(Vec::new()));
    cx.update(|window, cx| {
        view.update(cx, |v, cx| {
            let captured = events.clone();
            cx.subscribe(&view, move |_, _, event: &SessionSyncFailed, _| {
                captured.borrow_mut().push(event.0.clone());
            }).detach();
            v.bind_session(Reject(v.editor().fork()), window, cx).unwrap();
            let stored = StoredCommand::new(gpdoc_plugin_blockquote::Set);
            for result in [v.run(gpdoc_plugin_blockquote::Set, window, cx), v.run_stored(&stored, window, cx)] {
                assert!(matches!(result, Err(Error::InvalidEdit(msg)) if msg == "session declined the edit"));
            }
            v.replace_text_in_range(None, "hi", window, cx);
            assert_eq!(v.editor().document().blocks(), &[Node::textblock("paragraph", "")]);
        })
    });
    cx.run_until_parked();
    assert_eq!(
        *events.borrow(),
        vec![Error::InvalidEdit("session declined the edit".into()); 3]
    );
}

#[test]
fn queued_remote_failure_preserves_the_accepted_local_command() {
    use gpdoc::{CommandOutcome, SessionSyncFailed};
    use gpdoc_plugin::prelude::{Edit, Plugin, unit_command};
    unit_command!(InsertX, "insertX");
    let insert = Plugin::<()>::new("insertX", |p| {
        p.command::<InsertX>(|ctx, _| {
            Ok(Some(ctx.one_step(Edit::ReplaceText {
                range: ctx.selection().primary_range(ctx.document()),
                text: "X".into(),
            })))
        })
    });
    let config = gpdoc::EditorConfig::builder()
        .plugin(paragraph())
        .plugin(insert)
        .build()
        .unwrap();
    let mut app = TestAppContext::single();
    let (view, cx) = open_editor(&mut app, &config, DocumentSource::Empty);
    let sent = Rc::new(RefCell::new(Vec::new()));
    let failures = Rc::new(Cell::new(0));
    cx.update(|window, cx| {
        view.update(cx, |v, cx| {
            let events = failures.clone();
            cx.subscribe(&view, move |_, _, _: &SessionSyncFailed, _| {
                events.set(events.get() + 1)
            })
            .detach();
            let local = Collaboration::new(v.editor().fork(), "default").unwrap();
            let mut peer = Collaboration::from_update(
                local.editor().config(),
                "default",
                &local.update_since(&StateVector::default()).unwrap(),
            )
            .unwrap();
            let updates = sent.clone();
            v.bind_collaboration(
                local,
                move |bytes| updates.borrow_mut().push(bytes),
                window,
                cx,
            )
            .unwrap();
            v.replace_and_mark_text_in_range(None, "a", Some(1..1), window, cx);
            v.receive_collaboration_update(vec![255], window, cx)
                .unwrap();
            assert!(matches!(
                v.run(InsertX, window, cx),
                Ok(CommandOutcome::Applied(_))
            ));
            assert_eq!(v.editor().document().root().text_content(), "aX");
            assert_eq!(sent.borrow().len(), 1);
            peer.apply_update(&sent.borrow()[0]).unwrap();
            assert_eq!(peer.editor().document().root().text_content(), "aX");
            // An explicit receive reports its own error to the caller as well.
            assert!(
                v.receive_collaboration_update(vec![255], window, cx)
                    .is_err()
            );
        })
    });
    cx.run_until_parked();
    assert_eq!(failures.get(), 2);
}

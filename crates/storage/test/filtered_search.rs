use super::{begin_turn, draft, write_png};
use magenta_core::{ConversationStore, HistoryFilter, MessageRole, MessageStatus, Timestamp};
use magenta_storage::{SqliteConversationStore, TursoAppStore};

#[test]
fn filtered_history_matches_one_message_before_limiting_on_both_stores() {
    smol::block_on(async {
        for turso in [false, true] {
            let directory = tempfile::tempdir().unwrap();
            let path = directory.path().join("history.db");
            let store: Box<dyn ConversationStore> = if turso {
                Box::new(TursoAppStore::new(path))
            } else {
                Box::new(SqliteConversationStore::new(path))
            };
            store.initialize().await.unwrap();
            let source = write_png(directory.path(), "input.png");
            let mut turn = begin_turn(vec![draft(source)]);
            turn.title = "Éclair project".into();
            turn.prompt = "Question with 95%_confidence".into();
            let saved = store.begin_turn(turn).await.unwrap();
            let id = saved.conversation.id;
            let user = saved.user_message.id;
            let answer = saved.assistant_message.id;
            let mut reply = saved.assistant_message;
            reply.content = format!("{}\n~~~rust\nÉCLAIR\n~~~", "文".repeat(310));
            reply.status = MessageStatus::Complete;
            store.finalize(reply).await.unwrap();

            let created = store.load(id).await.unwrap().page.messages[0].created_at;
            let mut next = begin_turn(vec![]);
            next.conversation_id = Some(id);
            let last = store.begin_turn(next).await.unwrap();
            let mut reply = last.assistant_message;
            reply.content = "No code in this reply".into();
            reply.status = MessageStatus::Complete;
            store.finalize(reply).await.unwrap();
            check_matching_messages(store.as_ref(), id, answer, created).await;
            let other = store.begin_turn(begin_turn(vec![])).await.unwrap();
            let mut reply = other.assistant_message;
            reply.content = "Éclair without a fence".into();
            reply.status = MessageStatus::Complete;
            store.finalize(reply).await.unwrap();

            check_images_and_dates(store.as_ref(), created, user, saved.user_sequence).await;
            let code = HistoryFilter {
                role: Some(MessageRole::Assistant),
                has_code: true,
                ..HistoryFilter::default()
            };
            let hits = store
                .search_filtered("éclair".into(), code.clone(), 1)
                .await
                .unwrap();
            assert_eq!(hits.len(), 1);
            assert_eq!(hits[0].message_id, Some(answer));
            assert_eq!(
                &hits[0].snippet[hits[0].snippet_highlights[0].clone()],
                "ÉCLAIR"
            );
            assert_eq!(
                store
                    .search_filtered(String::new(), code.clone(), 0)
                    .await
                    .unwrap(),
                Vec::new()
            );
            store.set_archived(id, true).await.unwrap();
            assert_eq!(
                store
                    .search_filtered(String::new(), code, 10)
                    .await
                    .unwrap(),
                Vec::new()
            );
            let archive = HistoryFilter {
                archived: true,
                ..HistoryFilter::default()
            };
            let hits = store
                .search_filtered("éclair".into(), archive.clone(), 10)
                .await
                .unwrap();
            assert_eq!(hits.len(), 1);
            assert_eq!(hits[0].message_id, Some(answer));
            let hits = store
                .search_filtered("project".into(), archive.clone(), 1)
                .await
                .unwrap();
            assert_eq!(hits[0].message_id, None);
            assert_eq!(hits[0].conversation_id, id);
            let hits = store
                .search_filtered(String::new(), archive, 10)
                .await
                .unwrap();
            assert_eq!(hits.len(), 1);
            assert_eq!(hits[0].message_sequence, Some(last.assistant_sequence));
            assert_eq!(store.archived_summaries().await.unwrap().len(), 1);
        }
    });
}

async fn check_matching_messages(
    store: &dyn ConversationStore,
    id: magenta_core::ConversationId,
    answer: magenta_core::MessageId,
    created: Timestamp,
) {
    let matching = store
        .find_filtered_messages(
            id,
            "éclair".into(),
            HistoryFilter {
                role: Some(MessageRole::Assistant),
                has_code: true,
                ..HistoryFilter::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(
        matching
            .iter()
            .map(|hit| hit.message_id)
            .collect::<Vec<_>>(),
        [answer]
    );
    for filter in [
        HistoryFilter {
            before: Some(created),
            ..HistoryFilter::default()
        },
        HistoryFilter {
            role: Some(MessageRole::Assistant),
            ..HistoryFilter::default()
        },
    ] {
        assert_eq!(
            store
                .find_filtered_messages(id, "95%_confidence".into(), filter)
                .await
                .unwrap(),
            []
        );
    }
}

async fn check_images_and_dates(
    store: &dyn ConversationStore,
    created: Timestamp,
    user: magenta_core::MessageId,
    sequence: magenta_core::MessageSequence,
) {
    let image = HistoryFilter {
        role: Some(MessageRole::User),
        since: Some(created),
        before: Some(Timestamp(created.0 + 1)),
        has_image: true,
        ..HistoryFilter::default()
    };
    let hits = store
        .search_filtered("95%_".into(), image.clone(), 1)
        .await
        .unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].message_id, Some(user));
    assert_eq!(hits[0].message_sequence, Some(sequence));
    for filter in [
        HistoryFilter {
            role: Some(MessageRole::Assistant),
            ..image.clone()
        },
        HistoryFilter {
            before: Some(created),
            ..image.clone()
        },
        HistoryFilter {
            since: Some(Timestamp(created.0 + 1)),
            before: None,
            ..image.clone()
        },
        HistoryFilter {
            has_code: true,
            ..image.clone()
        },
    ] {
        assert_eq!(
            store
                .search_filtered(String::new(), filter, 10)
                .await
                .unwrap(),
            Vec::new()
        );
    }
    assert_eq!(
        store
            .search_filtered("éclair".into(), image, 10)
            .await
            .unwrap(),
        Vec::new()
    );
}

#[test]
fn project_scope_uses_exact_saved_roots_before_limiting_on_both_stores() {
    smol::block_on(async {
        for turso in [false, true] {
            let directory = tempfile::tempdir().unwrap();
            let path = directory.path().join("history.db");
            let store: Box<dyn ConversationStore> = if turso {
                Box::new(TursoAppStore::new(path))
            } else {
                Box::new(SqliteConversationStore::new(path))
            };
            store.initialize().await.unwrap();
            let root = directory.path().join("folder A/app");
            let mut matches = Vec::new();
            // Same basename and identical text must not cross project boundaries.
            for folder in [
                Some(root.clone()),
                Some(directory.path().join("folder B/app")),
                Some(root.join("nested")),
                None,
            ] {
                let mut turn = begin_turn(vec![]);
                turn.title = "Release checklist".into();
                turn.workspace_root = folder;
                let saved = store.begin_turn(turn).await.unwrap();
                let mut reply = saved.assistant_message;
                reply.content = "review this\n~~~rust\nlet x = 1;\n~~~".into();
                reply.status = MessageStatus::Complete;
                matches.push((saved.conversation.id, reply.id));
                store.finalize(reply).await.unwrap();
            }
            let (chat, answer) = matches[0];
            let mut scope = HistoryFilter {
                workspace_root: Some(root),
                ..HistoryFilter::default()
            };
            let hits = store
                .search_filtered(String::new(), scope.clone(), 10)
                .await
                .unwrap();
            assert_eq!(hits.len(), 1);
            assert_eq!(hits[0].conversation_id, chat);
            let hits = store
                .search_filtered("release".into(), scope.clone(), 1)
                .await
                .unwrap();
            assert_eq!(hits[0].conversation_id, chat);
            assert_eq!(hits[0].message_id, None);
            scope.role = Some(MessageRole::Assistant);
            scope.has_code = true;
            assert_eq!(
                store
                    .search_filtered("release".into(), scope.clone(), 1)
                    .await
                    .unwrap(),
                []
            );
            let hits = store
                .search_filtered("review".into(), scope.clone(), 1)
                .await
                .unwrap();
            assert_eq!(hits[0].message_id, Some(answer));
            for (id, _) in matches {
                store.set_archived(id, true).await.unwrap();
            }
            assert_eq!(
                store
                    .search_filtered("review".into(), scope.clone(), 10)
                    .await
                    .unwrap(),
                []
            );
            scope.archived = true;
            let hits = store
                .search_filtered("review".into(), scope, 10)
                .await
                .unwrap();
            assert_eq!(hits.len(), 1);
            assert_eq!(hits[0].message_id, Some(answer));
        }
    });
}

use super::*;

#[test]
fn first_question_opens_an_unsent_draft_without_creating_history() {
    smol::block_on(async {
        for use_turso in [false, true] {
            let directory = tempfile::tempdir().unwrap();
            let path = directory.path().join("history.db");
            let store = reopened_store(&path, use_turso);
            store.initialize().await.unwrap();

            let file = write_png(directory.path(), "sample.png");
            let mut input = begin_turn(vec![draft(file.clone())]);
            input.prompt = " \n  Edit this question.\n".into();
            input.command_id = Some(CommandId::new("review"));
            let turn = store.begin_turn(input).await.unwrap();
            let id = turn.conversation.id;
            let (page, draft_text) = store.edit_branch(id, turn.user_message.id).await.unwrap();
            assert_eq!(page, None);
            assert_eq!(draft_text, turn.user_message.content);
            assert_eq!(store.summaries().await.unwrap().len(), 1);
            assert_eq!(
                fs::read_dir(attachments_directory(&path)).unwrap().count(),
                1
            );
            assert_eq!(
                store
                    .edit_branch(id, turn.assistant_message.id)
                    .await
                    .unwrap_err()
                    .kind,
                StorageErrorKind::InvalidData
            );

            let mut image_input = begin_turn(vec![draft(file)]);
            image_input.prompt.clear();
            let image_only = store.begin_turn(image_input).await.unwrap();
            assert_eq!(
                store
                    .edit_branch(image_only.conversation.id, image_only.user_message.id)
                    .await
                    .unwrap_err()
                    .kind,
                StorageErrorKind::InvalidData
            );
            assert_eq!(
                store
                    .edit_branch(id, image_only.user_message.id)
                    .await
                    .unwrap_err()
                    .kind,
                StorageErrorKind::NotFound
            );
            assert_eq!(store.summaries().await.unwrap().len(), 2);
        }
    });
}

#[test]
fn editing_an_older_question_copies_only_its_detached_prefix() {
    smol::block_on(async {
        for use_turso in [false, true] {
            let directory = tempfile::tempdir().unwrap();
            let path = directory.path().join("history.db");
            let store = reopened_store(&path, use_turso);
            store.initialize().await.unwrap();

            let original = write_png(directory.path(), "earlier.png");
            let mut input = begin_turn(vec![draft(original)]);
            input.mode = ConversationMode::Agent;
            input.workspace_root = Some(directory.path().to_path_buf());
            input.command_id = Some(CommandId::new("review"));
            let first = store.begin_turn(input).await.unwrap();
            finish(store.as_ref(), &first, "Earlier saved answer").await;
            let id = first.conversation.id;
            store
                .set_bookmarked(id, first.user_message.id, true)
                .await
                .unwrap();

            let selected_image = write_png(directory.path(), "selected.png");
            let mut selected = begin_turn(vec![draft(selected_image)]);
            selected.conversation_id = Some(id);
            selected.prompt = "  Improve the second question.\n".into();
            selected.command_id = Some(CommandId::new("explain"));
            let selected = store.begin_turn(selected).await.unwrap();
            finish(
                store.as_ref(),
                &selected,
                "Keep the original answer in its chat",
            )
            .await;
            for _ in 0..27 {
                let mut next = begin_turn(Vec::new());
                next.conversation_id = Some(id);
                let turn = store.begin_turn(next).await.unwrap();
                finish(store.as_ref(), &turn, "Later saved answer").await;
            }
            let latest = store.load(id).await.unwrap();
            assert!(latest.page.older_cursor.unwrap() > selected.user_sequence);
            let original = store.transcript(id).await.unwrap();

            let (page, draft_text) = store
                .edit_branch(id, selected.user_message.id)
                .await
                .unwrap();
            let page = page.unwrap();
            assert_eq!(draft_text, selected.user_message.content);
            assert_eq!(store.transcript(id).await.unwrap(), original);
            assert_eq!(page.conversation.mode, ConversationMode::Chat);
            assert_eq!(page.conversation.workspace_root, None);
            let branch_id = page.conversation.id;
            let origin = store.branch_origin(branch_id).await.unwrap().unwrap();
            assert_eq!(origin.conversation_id, id);
            assert_eq!(origin.message_id, selected.user_message.id);
            assert_eq!(origin.message_sequence, selected.user_sequence);
            assert_eq!(store.bookmarked_messages(branch_id).await.unwrap(), []);
            let [earlier_question, earlier_answer] = page.page.messages.as_slice() else {
                panic!("expected only the first question and answer");
            };
            assert_eq!(earlier_answer.message.content, "Earlier saved answer");
            assert_eq!(earlier_question.message.command_id, None);
            assert_eq!(
                store
                    .command_for_response(branch_id, earlier_answer.message.id)
                    .await
                    .unwrap(),
                None
            );
            let copied = &earlier_question.message.attachments[0].path;
            assert_ne!(copied, &first.user_message.attachments[0].path);
            assert_eq!(
                fs::read_dir(attachments_directory(&path)).unwrap().count(),
                3
            );
            drop(store);

            let reopened = reopened_store(&path, use_turso);
            reopened.initialize().await.unwrap();
            reopened.delete(id).await.unwrap();
            assert_eq!(reopened.load(branch_id).await.unwrap(), page);
            assert_eq!(
                reopened.branch_origin(branch_id).await.unwrap(),
                Some(origin)
            );
            assert_eq!(fs::read(copied).unwrap(), PNG);
        }
    });
}

#[test]
fn edit_branch_rejects_a_streaming_response_in_the_copied_prefix() {
    smol::block_on(async {
        for use_turso in [false, true] {
            let directory = tempfile::tempdir().unwrap();
            let store = reopened_store(&directory.path().join("history.db"), use_turso);
            store.initialize().await.unwrap();
            let first = store.begin_turn(begin_turn(Vec::new())).await.unwrap();
            finish(store.as_ref(), &first, "Earlier answer").await;
            let id = first.conversation.id;
            let mut next = begin_turn(Vec::new());
            next.conversation_id = Some(id);
            let next = store.begin_turn(next).await.unwrap();
            finish(store.as_ref(), &next, "Selected question's answer").await;
            store
                .begin_regeneration(id, first.assistant_message.id, 0)
                .await
                .unwrap();
            assert_eq!(
                store
                    .edit_branch(id, next.user_message.id)
                    .await
                    .unwrap_err()
                    .kind,
                StorageErrorKind::Conflict
            );
            assert_eq!(store.summaries().await.unwrap().len(), 1);
        }
    });
}

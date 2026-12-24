use super::*;
use magenta_core::{
    AssistantTraceEntry, AssistantTraceKind, AssistantTraceStatus, activity::ToolFilter,
};
use magenta_storage::TursoAppStore;

#[test]
fn saved_activity_projects_original_turns_and_tool_metadata_in_both_stores() {
    smol::block_on(async {
        let dir = tempfile::tempdir().unwrap();
        verify(
            &SqliteConversationStore::new(dir.path().join("legacy.sqlite")),
            dir.path(),
        )
        .await;
        verify(
            &TursoAppStore::new(dir.path().join("current.db")),
            dir.path(),
        )
        .await;
    });
}

async fn verify(store: &dyn ConversationStore, root: &Path) {
    store.initialize().await.unwrap();
    let mut turn = input(None);
    turn.mode = ConversationMode::Agent;
    turn.workspace_root = Some(root.to_owned());
    let first = store.begin_turn(turn).await.unwrap();
    assert!(
        store
            .reply_activity(Timestamp(0))
            .await
            .unwrap()
            .entries
            .is_empty()
    );
    let id = first.conversation.id;
    let mut reply = first.assistant_message;
    let message = reply.id;
    reply.status = MessageStatus::Complete;
    reply.content = "Saved".into();
    let usage = TokenUsage {
        input_tokens: 20,
        output_tokens: 9,
    };
    reply.generation_outcome = Some(GenerationOutcome::new(FinishReason::Stop, Some(usage)));
    for (sequence, tool, status) in [
        (0, "read_file", AssistantTraceStatus::Completed),
        (1, "edit_file", AssistantTraceStatus::Rejected),
        (2, "reason", AssistantTraceStatus::Completed),
    ] {
        reply.assistant_trace.entries.push(AssistantTraceEntry {
            key: tool.to_owned(),
            sequence,
            title: format!("Trace {sequence}"),
            kind: if tool == "reason" {
                AssistantTraceKind::ReasoningSummary
            } else {
                AssistantTraceKind::Tool
            },
            status,
            tool_name: Some(tool.into()),
            input: "hidden input".into(),
            output: "hidden result".into(),
            started_at: None,
            finished_at: None,
        });
    }
    store.finalize(reply).await.unwrap();
    let branch = store.branch(id, message).await.unwrap();
    store.set_archived(id, true).await.unwrap();
    let mut another = store
        .begin_turn(input(Some(branch.conversation.id)))
        .await
        .unwrap()
        .assistant_message;
    another.status = MessageStatus::Failed;
    store.finalize(another).await.unwrap();
    let activity = store.reply_activity(Timestamp(0)).await.unwrap();
    assert_eq!(activity.entries.len(), 2, "{activity:?}");
    let project = &activity.entries[1];
    assert_eq!(project.workspace_root.as_deref(), Some(root));
    assert_eq!(project.usage, Some(usage));
    assert_eq!(project.model.0, "test-model");
    assert_eq!(activity.entries[0].usage, None);
    assert_eq!(activity.entries[0].workspace_root, None);
    assert!(
        store
            .reply_activity(Timestamp(i64::MAX))
            .await
            .unwrap()
            .entries
            .is_empty()
    );

    let all = store.tool_activity(ToolFilter::default()).await.unwrap();
    assert_eq!(all.entries.len(), 2);
    assert!(!all.has_more);
    let query = |q: &str, problems_only| ToolFilter {
        query: q.into(),
        problems_only,
    };
    let matches = store
        .tool_activity(query("FILE", true))
        .await
        .unwrap()
        .entries;
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].conversation_id, id);
    assert_eq!(matches[0].message_id, message);
    assert_eq!(matches[0].sequence, MessageSequence(1));
    assert_eq!(matches[0].tool, "edit_file");
    for q in ["hidden", "reason", "%", "f_le"] {
        let result = store.tool_activity(query(q, false)).await.unwrap();
        assert!(result.entries.is_empty(), "{q}: {result:?}");
    }
    assert_eq!(
        store
            .tool_activity(query("completed", false))
            .await
            .unwrap()
            .entries
            .len(),
        1
    );
}

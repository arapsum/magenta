use futures_util::{FutureExt as _, StreamExt as _};

use super::*;

fn ask(arguments: &str) -> AgentToolCall {
    AgentToolCall {
        id: "provider-call".into(),
        name: ASK_OWNER.into(),
        arguments: arguments.to_owned(),
    }
}

#[test]
fn owner_question_waits_for_the_matching_reply_and_consumes_it_once() {
    smol::block_on(async {
        let questions = OwnerQuestions::default();
        let call = ask(r#"{"question":" Keep the compatibility flag? "}"#);
        let mut stream = questions.clone().execute(vec![call.clone()], 5, 8);
        assert_eq!(
            stream.next().await.unwrap().unwrap(),
            AgentRunEvent::OwnerQuestion(AgentOwnerQuestion {
                id: 5,
                tool_call_id: call.id.clone(),
                prompt: "Keep the compatibility flag?".into(),
                remaining_rounds: 59,
                remaining_tool_calls: 248,
            }),
        );
        assert!(stream.next().now_or_never().is_none());
        assert!(!questions.reply(4, "An earlier question"));
        assert!(!questions.reply(5, "   "));
        assert!(!questions.reply(
            5,
            &"x".repeat(magenta_core::MAX_AGENT_OWNER_REPLY_BYTES + 1)
        ));
        assert!(stream.next().now_or_never().is_none());
        assert!(questions.reply(5, " Keep the flag. "));
        assert!(!questions.reply(5, "Do not keep the flag."));
        assert_eq!(
            stream.next().await.unwrap().unwrap(),
            AgentRunEvent::ToolResult(AgentToolOutput {
                call_id: call.id.clone(),
                output: " Keep the flag. ".into(),
                is_error: false,
            }),
        );
        assert!(stream.next().await.is_none());

        let mut second = questions.clone().execute(vec![call], 6, 9);
        assert!(matches!(
            second.next().await,
            Some(Ok(AgentRunEvent::OwnerQuestion(_)))
        ));
        assert!(!questions.reply(5, "Do not send a stale reply to a new question."));
        assert!(second.next().now_or_never().is_none());
        drop(second);
        assert!(!questions.reply(6, "The run has stopped."));
    });
}

#[test]
fn owner_question_rejects_invalid_prompts_and_mixed_tool_batches() {
    smol::block_on(async {
        let questions = OwnerQuestions::default();
        let other = AgentToolCall {
            id: "operation".into(),
            name: "create_file".into(),
            arguments: "{}".into(),
        };
        for calls in [
            vec![ask(r#"{"question":"  "}"#)],
            vec![ask(r#"{"question":"OK?","recipient":"someone else"}"#)],
            vec![ask(
                &serde_json::json!({"question": "x".repeat(MAX_QUESTION_BYTES + 1)}).to_string(),
            )],
            vec![ask(r#"{"question":"Which approach?"}"#), other],
        ] {
            let expected = calls.len();
            let results = questions
                .clone()
                .execute(calls, 1, expected)
                .collect::<Vec<_>>()
                .await;
            assert_eq!(results.len(), expected);
            assert!(results.iter().all(|result| {
                matches!(result, Ok(AgentRunEvent::ToolResult(output)) if output.is_error)
            }));
            assert!(!questions.reply(1, "Nothing should be waiting for this."));
        }
    });
}

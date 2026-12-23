//! Inspect the same passage in the side channel and the saved conversation.
use super::*;
use crate::components::prompt_input::PromptComposer;

const PASSAGE: &str = "The **rendering pipeline** turns a 3D scene into a 2D image. Think of it as an assembly line.\n\n### From vertices to pixels\n\n1. Transform the vertices.\n2. Rasterize each triangle.\n3. Shade the visible fragments.\n\n```rust\nlet color = shade(fragment);\nframe.write(x, y, color);\n```\n\nThe final image lives in a *framebuffer*.";

#[test]
#[ignore = "Exports quoted messages and side chat previews"]
fn export_quote_previews() {
    for (appearance, name, viewport) in [
        (AppearanceMode::Dark, "dark-side-quote", (1360., 890.)),
        (AppearanceMode::Light, "compact-side-quote", (420., 580.)),
        (AppearanceMode::Dark, "dark-sent-quote", (1160., 770.)),
        (AppearanceMode::Light, "light-full-quote", (900., 810.)),
    ] {
        let (mut cx, handle, view) = preview(appearance, viewport, false);
        let prompt = format!(
            "{}Which steps run in parallel?",
            PromptComposer::quoted_text(PASSAGE)
        );
        let side = name.ends_with("side-quote");
        let turns = if side {
            [
                (MessageRole::User, "What is a rendering pipeline?"),
                (MessageRole::Assistant, PASSAGE),
            ]
        } else {
            [
                (MessageRole::User, prompt.as_str()),
                (
                    MessageRole::Assistant,
                    "The GPU can shade many fragments at once.",
                ),
            ]
        };
        load_turns(&mut cx, &view, &turns);
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            if side {
                window.click(("ask-side", 2_u64), cx);
            } else if name == "light-full-quote" {
                window.click("toggle-quote", cx);
            }
        })
        .unwrap();
        save(&mut cx, handle, name);
    }
}

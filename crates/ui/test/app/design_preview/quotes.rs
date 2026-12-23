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
        (AppearanceMode::Dark, "dark-draft-quote", (1140., 840.)),
        (AppearanceMode::Light, "light-edit-quote", (980., 800.)),
        (AppearanceMode::Light, "compact-draft-quote", (368., 530.)),
    ] {
        let (mut cx, handle, view) = preview(appearance, viewport, false);
        let prompt = format!(
            "{}Which steps run in parallel?",
            PromptComposer::quoted_text(PASSAGE)
        );
        let side = name.ends_with("side-quote");
        let draft = name.ends_with("draft-quote") || name == "light-edit-quote";
        let turns = if side || draft {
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
            } else if draft {
                window.click(("quote-reply", 2_u64), cx);
            } else if name == "light-full-quote" {
                window.click("toggle-quote", cx);
            }
        })
        .unwrap();
        if draft {
            cx.run_until_parked();
            cx.update_window(handle.into(), |_, window, cx| {
                window.render_frame(cx);
                if name == "light-edit-quote" {
                    window.click("quote-edit", cx);
                } else {
                    view.update(cx, |main, cx| {
                        main.tab.composer.update(cx, |composer, cx| {
                            if name == "compact-draft-quote" {
                                composer.append_quote("What is a **fragment**?", window, cx);
                            }
                            composer.insert_prompt("Which steps run in parallel?", window, cx);
                        });
                    });
                }
            })
            .unwrap();
        }
        save(&mut cx, handle, name);
    }
}

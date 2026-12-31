# Magenta · A workspace for reviewing agent work

This earlier layout comparison shares a patch with the
[new design language specimen](../design-language/index.html).
Use the [design standard](../design-language/README.md) for new work.

**Start in split view on a wide screen.** A developer returning to task #12
can read the patch beside the three check results and Maya’s open finding.
Give the code the full width on demand. Keep the file, review and decision
together through the switch.

This is a proposal for [owner review](README.md#review-record). The
[interactive study](direction.html) runs locally with sample data. The
bottom strip switches examples and themes. Reloading clears the draft.
No agent, repository or teammate is connected.

## One review, two layouts

[Split view](direction.html#review) keeps the decision beside the code.
The blue line marker connects Maya’s request to the error response.
The owner can jump there from either changed file.

![Dark split review of app.js with the target branch, passing checks, one open finding and the owner’s actions on the right.](review-dark.png)

[Full page](direction.html?theme=light#full) trades some vertical space for
longer lines. The strip below the diff keeps the target, checks, finding,
sharing scope and decision together. Below 920 px the sections stack.
Below 720 px long lines wrap and the gutter shows one line number.

![Light full-page review of the same patch with the decision below the code.](review-light.png)

## What carries across the workspace

- **[Project chat](direction.html#chat)** uses a centered reading column
  up to 714 px wide. The private draft stays with the chat when the owner
  opens the approved brief or checks the agent’s progress.
- **[Failed check](direction.html#correction)** puts the runner’s expected
  400 and observed 200 together. The agent’s report stays in the session.
  A labelled amber status explains the one allowed correction. A second
  failure requires an owner decision.
- **[Review](direction.html#review)** uses neutral surfaces, fine dividers
  and a 52 px desktop header. Use 14 px for navigation, 15 px for prose
  and 13.5 px monospace for code. Inverted text and surface colours mark
  the primary action. Text, icons and diff signs work in both themes.

## Test the recommendation

Keep the theme constant with the bottom switch. Try the same sequence
in **Split view** and **Full page**. Reverse the order for the next person.

1. Inspect `app.test.js`. What should a zero limit return? Can you see what
   Maya is asking for without leaving the tests?
2. Follow `src/app.js:17`. Press **Esc** to return to the comment.
   Expand the check report and switch layouts. What did you lose?
3. Choose **Approve and apply**. Before confirming, name the affected
   files, the target branch and who can apply the change. Afterward,
   what still needs a commit? What happened to the finding?

Prefer the layout where the owner can answer correctly without searching
the conversation. If both work, compare how often reading the code forces
a layout change. Record the first wrong turn in the [review record](README.md#review-record).
The [reference board](references.html#review) explains the original tradeoff.

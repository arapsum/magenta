# Measuring project response time

**Status · Native baseline pending.** Use this protocol to test
[NFR-01 through NFR-11](non-functional-requirements.md#1-sending-a-prompt).
Record measurements against a named build. Automated timing and a
controlled desktop fixture are still needed.

## First investigation

Reproduce the owner's complaint first. Open an empty folder without Git,
keep the file pane visible, type **Create a Hono CRUD backend in this
directory** and press Enter. Hold project preparation for five seconds
in a test build. Capture the input event and the first frame where the
prompt is visibly pending. Repeat on the medium project, then without a
project. Check whether the wait occurs before the input handler, during
submission, while painting the window or after the receipt.

| Existing boundary | What to capture |
| --- | --- |
| [Composer](../crates/ui/src/components/prompt_input/state/submission.rs) and [submit handler](../crates/ui/src/app/history/mod.rs) | Input arrival, handler entry, request validation, pending state requested. If handler entry is late, inspect the event queue and work on the window thread first. |
| [Preparation control](../crates/ui/src/components/prompt_input/render/workspace.rs) | First visible receipt in the presented window. Check both the normal and narrow layouts. A state update alone gives no presentation timestamp. |
| [Project workflow](../crates/application/src/agent/run.rs) and [indexer](../crates/workspace/src/indexing.rs) | Time excerpt validation, review availability, index refresh, retrieval, turn save and review setup separately. The current workflow awaits index refresh before starting the stream. The indexer reads and hashes eligible files before checking for changes. |
| [Agent stream](../crates/application/src/agent/stream.rs) and [UI events](../crates/ui/src/app/runs/stream/events.rs) | Separate answer dispatch, provider events, tool waits, first text received, paint and final save. Exclude parallel title generation from the answer timestamps. |

The Alpha requests a **Preparing project…** label before background work.
The [delayed-send test](../crates/ui/test/app/workspace_review/submission.rs)
checks the label, repeat submission and draft recovery. The
[project startup tests](../crates/application/test/project_startup.rs)
cover empty folders and model loading. Neither measures input-to-frame
latency. Indexing is a candidate explanation for a late dispatch. It
cannot establish the cause of a late receipt.

## Clocks and evidence

Use one monotonic time base on the test machine. Start at the native
event timestamp for the Enter press or Send activation, before the
window event queue. Record handler entry too. For visible milestones use
presentation feedback tied to the frame containing the change, or a
synchronised recording of input and display. State frame rate and timing
uncertainty. If the uncertainty crosses a limit, repeat with finer timing.
Exclude IME composition and Shift+Enter from sends. Test them as edits.

| Mark | Observable event |
| --- | --- |
| Input | Enter or Send with the intended project, destination and valid draft already selected. |
| Receipt | The person can see which prompt was accepted, its pending state and Stop. In rejection trials capture the specific actionable explanation instead. |
| Dispatch | The answer request reaches the scripted provider boundary with its full payload after local checks and persistence. In a live trace also mark outbound transport and separate authentication, retries and network time. |
| Arrival | First displayable answer text, concrete tool action or owner question received by the app. Ignore empty chunks, keepalives and generic start events. |
| Visible | First frame containing that event. Also record first visible answer text if a tool came first. Match later chunks to the first frame including their text, even when batched. |
| End | Final answer visible or failure, cancellation or interruption shown. Record final persistence separately. |

Report **input → receipt**, **input → dispatch**, **dispatch → arrival**,
**arrival → visible**, **input → visible**, **input → first answer text**
and **input → end**. Receipt and preparation can overlap. Do not add
percentiles or subtract the receipt time from the dispatch budget. For a
multi-step answer record each provider round, tool, permission wait and
human pause separately. Retain the full wall time.

Use per-trial random identifiers. Keep only durations, phase, outcome,
fixture name, counts and test configuration. Use synthetic data
for screen captures. Apply [NFR-20](non-functional-requirements.md#4-usability-and-operability)
before sharing evidence.

## Reference workloads

Start with a release build on Ubuntu 24.04, four physical CPU cores,
16 GiB RAM, local SSD, 60 Hz display at 1,440 × 900 logical pixels.
Record exact hardware, power mode, graphics driver, package, build flags
and scale. Test Wayland and X11 separately. Keep the app in the foreground.
Use a disposable profile, a valid scripted account, local storage and
fixed generation settings. Never use the owner's project or credentials.

| Fixture | Contents |
| --- | --- |
| Plain | No project. Same prompt, model settings and history as the project trial. |
| Empty | Fresh local folder, no Git, files, instructions or project memories. |
| Small | Git checkout with 1,000 tracked source files. |
| Medium | Git checkout with 10,000 tracked source files. |
| Stress | 100,000 tracked files. Report limits and degradation separately. Ordinary dispatch targets apply through Medium. |

For populated projects use 100 files per directory, each 4 KiB of
deterministic UTF-8 TypeScript with a unique filename and function.
Record the fixture revision. Use a fresh conversation for each sample.
On **first use**, start from an attached folder with no saved project
index. Send as soon as input is available. On **warm** runs, reuse an
up-to-date index in the same app process. Record model-cache state and
any work completed before Enter. Time to open a folder is a separate
observation so preparation cannot simply migrate to Attach.

## Test sequence

1. **Baseline.** Start with no other active work. Use a scripted provider
   that emits its first nonempty answer 250 ms after receiving the request.
   Stream 100 chunks at 50 ms intervals. Repeat with a named read-only
   tool call first. Exercise the full app, storage and paint path. Keep
   a running count of initial dispatches, follow-up calls and title
   requests.
2. **Contention.** Run two other scripted sessions in different projects,
   each streaming 20 chunks per second. Repeat the input, dispatch and
   output measurements. While both run, type in a third draft and switch
   sessions. Verify that their text, project and selection stay separate.
3. **Delay and failure.** In separate trials hold required preparation,
   optional indexing, provider output and a tool for 15 s. Fail a required
   read and a save. Repeat with Stop and a late completion. Check the
   1 s and 10 s feedback, the correct draft and the absence of duplicate
   effects. Receipt and Stop limits still apply. Compare the injected
   wait to the observed interval separately from normal runs. Delaying
   optional indexing must still pass the dispatch budget.
4. **Scale.** Seed 5,000 chats with ten message pairs each. Measure from
   process launch to a usable screen and from the last query edit to the
   first correct visible result. Use a unique match in history and in the
   medium checkout. Record first use separately from repeated lookup.
5. **Endurance.** Warm the medium project and the embedding model. Measure
   idle proportional set size and process CPU over 60 s after background
   work settles. For one hour repeat a five-minute cycle of two concurrent
   streams, a 100 KiB Markdown reply, opening a 2 MiB file and 10,000-line
   diff, and 10 MiB of terminal output. Close the opened views each cycle.
   Sample desktop memory every second. Repeat the idle measurement after
   the last cycle. Exercise Stop during peak activity.
6. **Real service observation.** When a live session is available, record
   provider, model, effort, context size and tool count with the same
   synthetic prompts. Keep live data separate from the scripted results.
   A responsive receipt can coexist with a slow answer.

## Recording a release result

For p95 budgets use at least **50 attempts per condition**. Separate
build, display backend, workload, first/warm use, action, provider script
and background load. Exercise Enter and Send independently. Run delay and
failure cases separately. An unexpected error, missing event or lost
sample fails the trial. Include the count and reason. A crash cannot
improve the score by removing a slow sample.

Sort durations and select rank `ceil(p × n)` starting at one. For 50
submissions the 48th must meet 100 ms and the slowest must meet 250 ms
for NFR-01. Keep the median, p95 and maximum for each interval. Compare
with the last qualified build under matching conditions. Investigate a
repeatable p95 increase over 20% even inside budget.

| Build and condition | Interval | Attempts / failures | Median | p95 | Max | Decision and evidence |
| --- | --- | --- | --- | --- | --- | --- |
| Pending · Empty · first · Enter · two active | Input → receipt | — | — | — | — | Unverified |

The 100 ms target follows the [desktop design language](design-language/README.md#interaction-contract)
and [Nielsen’s response-time guidance](https://www.nngroup.com/articles/response-times-3-important-limits/).
The [Google SRE discussion of percentiles](https://sre.google/sre-book/service-level-objectives/)
explains why the average can hide an inconsistent experience. The
workloads, sample counts and thresholds are Magenta design choices.

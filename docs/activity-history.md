# Activity history

Open **Search chats** and choose the chart icon. In a narrow window, press
**F1** and type one of the four action names below. You can switch between
these views from the same panel.

## Activity insights

Choose **7 days** or **30 days** for a local-calendar view through today.
The chart counts saved replies by day. Hover a bar for its date and failure
count. Scroll to compare models and projects. A project is attributed to
the workspace used for that run. Attaching a folder later leaves earlier
replies in their original group.

The report includes saved failed and stopped attempts and archived chats.
It omits in-progress replies, temporary chats and copies of earlier turns
created by branching. The newest 20,000 replies in the period are considered.
The panel flags a partial report and lists up to 20 groups in each breakdown.

Token totals cover the final request of each reply where the provider
reported usage. A dash means the group has no usage data. Hover a row for
coverage. Requests during intermediate agent steps can consume additional
tokens. Use your provider’s records for billing.

## Tool activity history

Search by tool name, event title, status or chat title across saved chats,
including archived ones. Turn on **Issues** for failed, rejected and stopped
tools. Search examines event labels and leaves arguments and output in the
original reply. A title can still contain a file name or other project detail.

Select a row or press **Enter** in the search field to open the matching
reply. The list shows up to 100 matches, newest first. Narrow the search
to find older events.

## Reference another chat

1. From your destination chat, press **F1** and choose **Reference another chat**.
2. Search by title or message. Choose a different saved chat from up to 40
   results. The current chat is excluded.
3. Review the excerpt. A search match helps you find the chat. The preview
   always takes its latest six nonempty, non-streaming text messages in
   chronological order. It labels authors and stopped or failed attempts.
   Each message is shortened after 960 characters with an ellipsis.
4. Choose **Show source** to inspect the text or **Copy** to use the clipboard.
   **Quote in draft** appends an editable, removable quote to your original
   draft. It leaves images, tools and project permissions behind. Send the
   draft only when you are ready to share that text with the model.

**Escape** returns from a preview to its list. Press it again to close the
panel. If the original chat changes or becomes unavailable, you can still
copy the excerpt. Open the panel again from the intended chat to quote it.

## Open external session

Choose **Open JSONL…** and select a local Claude Code or Codex session log.
Magenta reads one UTF-8 file on a background worker. It never scans agent
folders, starts a CLI, replays recorded calls or switches the project.
The reader recognizes conversation text in supported records. It skips tool
events, images and reasoning blocks. New or mixed log formats may omit text
or fail to open.

Search within the loaded messages, move through 24 results per page and
select a message. Long messages are split into 4,096-character parts.
Search opens the part containing the start of the first match. Use the
arrows to read adjacent parts. **Copy** and **Quote in draft** include
only the displayed part, with its agent, author and message number.

The file limit is 32 MiB with up to 10,000 messages. Malformed records and
lines over 2 MiB are skipped and counted. Magenta rejects protected paths
and mixed-agent logs. Leaving **Session** or closing the panel releases the
loaded log. Only material you deliberately copy or quote carries over.
Session text may contain secrets or instructions from an untrusted source.
Inspect it before copying, sending or acting on it.

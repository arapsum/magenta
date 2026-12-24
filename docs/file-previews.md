# Project file previews and answer charts

Open a supported file from **Code → Files** or **Quick Open**. The file opens
in the read-only source editor. Choose **Preview** for Markdown or **Table**
for CSV and TSV. **Source** returns to the same editor position. The rendered
view keeps its own position while the file tab stays open.

## Preview and annotate a Markdown plan

Markdown previews support UTF-8 `.md` and `.markdown` files up to 256 KiB.
Magenta renders formatting, lists, tables and code locally. Image destinations
are replaced with an image placeholder and links are inactive in the preview.
File content never runs as code.

1. Select a passage and choose **Annotate selection**. You can also use
   **Ctrl+Alt+M** on Linux or **Cmd+Alt+M** on macOS.
2. Write your feedback and choose **Save annotation**. The selected text is
   highlighted and the annotation records the source line range.
3. Repeat for additional passages. Open **Annotations** to review, edit,
   or remove saved feedback.
4. Choose **Add to draft**. Magenta appends the file path, locations, selected
   excerpts and comments to the current project chat draft. You can edit
   the whole request before sending it.

Each file tab holds up to eight annotations, with up to 2 KiB per selected
passage and 1 KiB per comment. Annotations last while the file tab is open.
If the file changes, existing comments keep their quoted passages and identify
their locations as belonging to an earlier file version. Protected paths such
as `.ssh` and `.env.*` cannot be included in a draft through annotation.

## Inspect CSV and TSV files

The table uses the first record as column headings. Quoted cells can contain
the delimiter, doubled quotes, and line breaks. Use the row and column controls
to page through the table. Select a cell to read and copy its value. Values are
plain text, including any text that resembles a spreadsheet formula.

The workbench reads UTF-8 files up to 1 MiB. The table shows up to 1,000 data
rows and 128 columns, with cells capped at 4 KiB. The viewer reports any
truncation and shows the record number if it encounters invalid quoting.
**Source** retains the original text within the workbench file limit.

## Chart tables in answers

A completed reply in a chat offers **View chart** below a compatible Markdown
table. The first column supplies the category labels. Each remaining column
with a heading and only finite decimal or scientific-notation values can be
plotted. The chart supports tables with up to 40 data rows and 12 columns.
Headers and category labels can use up to 128 UTF-8 bytes each, and numeric
cells can use up to 32 bytes. Currency signs, percentages, and unit suffixes
make a column ineligible.

Choose a numeric column to compare its values. Bars use a zero baseline and
show the original values alongside the labels. Longer charts have page
controls. The original table stays visible above the chart, and **Copy table
data** copies it as Markdown. Charting is local and requires no chart service
or code execution.

## Check in a desktop window

Open a disposable Markdown plan and a CSV with multiline quoted data. Switch
between views after moving the source cursor, annotate two passages, and add
the annotations to an existing draft. Check that the draft can be edited and
requires a separate send. In a completed reply with a numeric table, open the
chart, change columns, and copy the data. Repeat with the workspace docked in a
narrow window.

The isolated appearance fixture exports examples with the native GPU renderer.

```bash
cargo test --locked -p magenta-ui export_file_and_chart_previews -- --ignored --test-threads=1
```

use std::mem;

pub(super) const MAX_RECORDS: usize = 1_001;
pub(super) const MAX_COLUMNS: usize = 128;
pub(super) const MAX_CELL_BYTES: usize = 4 * 1024;

#[derive(Default, PartialEq)]
pub(in crate::components::agent_workbench) struct DelimitedTable {
    pub records: Vec<Vec<String>>,
    pub columns: usize,
    pub omitted_records: bool,
    pub omitted_columns: bool,
    pub shortened_cells: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::components::agent_workbench) enum TableError {
    Binary,
    Malformed(usize),
}

#[derive(Clone, Copy, Default, Eq, PartialEq)]
enum Field {
    #[default]
    Start,
    Unquoted,
    Quoted,
    Closed,
}

#[derive(Default)]
struct Records {
    table: DelimitedTable,
    row: Vec<String>,
    cell: String,
    cell_shortened: bool,
}

impl Records {
    fn push_char(&mut self, character: char) {
        if self.row.len() == MAX_COLUMNS {
            return;
        }
        if !self.cell_shortened && self.cell.len() + character.len_utf8() <= MAX_CELL_BYTES {
            self.cell.push(character);
        } else {
            self.cell_shortened = true;
            self.table.shortened_cells = true;
        }
    }

    fn finish_cell(&mut self) {
        if self.row.len() < MAX_COLUMNS {
            self.row.push(mem::take(&mut self.cell));
        } else {
            self.table.omitted_columns = true;
        }
        self.cell_shortened = false;
    }

    fn finish_row(&mut self) {
        self.finish_cell();
        self.table.columns = self.table.columns.max(self.row.len());
        self.table.records.push(mem::take(&mut self.row));
    }

    const fn malformed(&self) -> TableError {
        TableError::Malformed(self.table.records.len() + 1)
    }
}

pub(super) fn parse(source: &str, delimiter: char) -> Result<DelimitedTable, TableError> {
    if source.contains('\0') {
        return Err(TableError::Binary);
    }
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mut chars = source.chars().peekable();
    let mut records = Records::default();
    let mut field = Field::Start;
    while let Some(character) = chars.next() {
        if field == Field::Quoted {
            if character == '"' && chars.next_if_eq(&'"').is_none() {
                field = Field::Closed;
            } else {
                records.push_char(character);
            }
            continue;
        }
        match character {
            value if value == delimiter => {
                records.finish_cell();
                field = Field::Start;
            }
            '\r' | '\n' => {
                if character == '\r' {
                    chars.next_if_eq(&'\n');
                }
                records.finish_row();
                if records.table.records.len() == MAX_RECORDS {
                    records.table.omitted_records = chars.peek().is_some();
                    return Ok(records.table);
                }
                field = Field::Start;
            }
            '"' if field == Field::Start => field = Field::Quoted,
            _ if field == Field::Closed || character == '"' => return Err(records.malformed()),
            _ => {
                records.push_char(character);
                field = Field::Unquoted;
            }
        }
    }
    if field == Field::Quoted {
        return Err(records.malformed());
    }
    if field != Field::Start || !records.row.is_empty() {
        records.finish_row();
    }
    Ok(records.table)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_handles_bom_crlf_escaped_quotes_multiline_and_ragged_cells() {
        let source = "\u{feff}name,text,notes\r\nα,\"a,b\",\"one\r\ntwo\"\r\nβ,\"a\"\"b\"\r\nγ,,";
        let table = parse(source, ',').unwrap();
        assert_eq!(
            table.records,
            [
                vec!["name", "text", "notes"],
                vec!["α", "a,b", "one\r\ntwo"],
                vec!["β", "a\"b"],
                vec!["γ", "", ""],
            ]
        );
        assert_eq!(table.columns, 3);
        assert!(!table.omitted_records);
        assert!(!table.omitted_columns);
        assert!(!table.shortened_cells);
    }

    #[test]
    fn tsv_uses_tab_separator_and_preserves_empty_records() {
        let table = parse("key\tvalue\rhello\t\"one\ttwo\"\n\n\t", '\t').unwrap();
        assert_eq!(
            table.records,
            [
                vec!["key", "value"],
                vec!["hello", "one\ttwo"],
                vec![""],
                vec!["", ""]
            ]
        );
        assert_eq!(
            parse("\u{feff}", '\t').unwrap().records,
            Vec::<Vec<String>>::new()
        );
    }

    #[test]
    fn caps_rows_columns_and_unicode_cells() {
        let source = format!(
            "{}éx{}\n{}",
            "a".repeat(MAX_CELL_BYTES - 1),
            ",tail".repeat(MAX_COLUMNS),
            "record\n".repeat(MAX_RECORDS)
        );
        let table = parse(&source, ',').unwrap();
        assert_eq!(table.records.len(), MAX_RECORDS);
        assert_eq!(table.columns, MAX_COLUMNS);
        assert_eq!(table.records[0][0].len(), MAX_CELL_BYTES - 1);
        assert!(table.omitted_records);
        assert!(table.omitted_columns);
        assert!(table.shortened_cells);
        assert!(
            !parse(&"record\n".repeat(MAX_RECORDS), ',')
                .unwrap()
                .omitted_records
        );
    }

    #[test]
    fn rejects_unclosed_stray_and_binary_fields() {
        for record in ["a,\"wrong", "a,wr\"ong", "a,\"wrong\"tail"] {
            let error = parse(&format!("name,value\n{record}"), ',').err();
            assert_eq!(error, Some(TableError::Malformed(2)));
        }
        assert_eq!(parse("a\0", ',').err(), Some(TableError::Binary));
    }
}

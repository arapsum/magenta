CREATE TABLE conversation_archives (
    conversation_id INTEGER PRIMARY KEY REFERENCES conversations(id) ON DELETE CASCADE
);

CREATE TABLE conversation_branches (
    conversation_id INTEGER PRIMARY KEY REFERENCES conversations(id) ON DELETE CASCADE,
    source_conversation_id INTEGER NOT NULL,
    source_message_id INTEGER NOT NULL,
    source_message_sequence INTEGER NOT NULL,
    source_title TEXT NOT NULL
);
